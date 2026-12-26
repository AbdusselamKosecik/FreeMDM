//! API used by the Android agent.
use crate::{
    db::OPEN,
    error::{ApiError, ApiResult},
    state::{App, hash_token, now, random_token, touch},
    web::ClientIp,
};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

pub const AGENT_PACKAGE: &str = "com.freemdm.agent";

pub fn router() -> Router<App> {
    Router::new()
        .route("/enroll", post(enroll))
        .route("/checkin", post(checkin))
        .route("/jobs", get(jobs))
        .route("/jobs/{id}/status", post(job_status))
        .route("/files/{version_id}", get(file))
        .layer(DefaultBodyLimit::max(1024 * 1024))
}

/// The device that sent the request, identified by its bearer token.
struct Device(i64);

impl FromRequestParts<App> for Device {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> ApiResult<Self> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or_else(ApiError::unauthorized)?;
        let ip = ClientIp::of(parts);
        let db = app.db();
        let id = db
            .query_row("SELECT id FROM devices WHERE token_hash=?", [hash_token(token)], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(ApiError::unauthorized)?;
        touch(&db, id, &ip)?;
        Ok(Self(id))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Info {
    manufacturer: String,
    model: String,
    android: String,
    sdk: i64,
    agent_version: String,
    silent: bool,
    free_bytes: i64,
    battery: i64,
}

fn save_info(c: &rusqlite::Connection, id: i64, i: &Info) -> rusqlite::Result<()> {
    c.execute(
        "UPDATE devices SET manufacturer=?, model=?, android=?, sdk=?, agent_version=?, silent=?,
         free_bytes=?, battery=? WHERE id=?",
        params![
            i.manufacturer, i.model, i.android, i.sdk, i.agent_version, i.silent, i.free_bytes,
            i.battery, id
        ],
    )?;
    Ok(())
}

#[derive(Deserialize)]
struct Enroll {
    token: String,
    hwid: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    info: Info,
}

async fn enroll(
    State(app): State<App>,
    ip: ClientIp,
    Json(b): Json<Enroll>,
) -> ApiResult<Json<Value>> {
    if b.hwid.len() < 8 || b.hwid.len() > 128 {
        return Err(ApiError::bad("invalid_hwid", "invalid hardware id"));
    }
    let mut db = app.db();
    let tx = db.transaction()?;
    let used = tx.execute(
        "UPDATE enroll_tokens SET uses=uses+1
         WHERE token=? AND expires_at>? AND (max_uses=0 OR uses<max_uses)",
        params![b.token, now()],
    )?;
    if used == 0 {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "enroll_token",
            "the QR code is invalid, expired or used up",
        ));
    }
    let token = random_token();
    let default_name = format!("{} {}", b.info.manufacturer, b.info.model);
    let name = [b.name.trim(), default_name.trim(), "Android"]
        .into_iter()
        .find(|n| !n.is_empty())
        .unwrap_or_default()
        .to_string();
    // A device that enrolls again keeps its record, its name and its history.
    let id: i64 = tx.query_row(
        "INSERT INTO devices (hwid, token_hash, name, enrolled_at, last_seen) VALUES (?1,?2,?3,?4,?4)
         ON CONFLICT(hwid) DO UPDATE SET token_hash=excluded.token_hash, last_seen=excluded.last_seen
         RETURNING id",
        params![b.hwid, hash_token(&token), name, now()],
        |r| r.get(0),
    )?;
    save_info(&tx, id, &b.info)?;
    touch(&tx, id, &ip.0)?;
    tx.commit()?;
    tracing::info!("device {id} enrolled: {name}");
    Ok(Json(json!({"deviceId": id, "deviceToken": token})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    package: String,
    version_code: i64,
    #[serde(default)]
    version_name: String,
}

#[derive(Deserialize)]
struct Checkin {
    info: Info,
    packages: Vec<Package>,
}

async fn checkin(
    State(app): State<App>,
    Device(id): Device,
    Json(b): Json<Checkin>,
) -> ApiResult<StatusCode> {
    let mut db = app.db();
    let tx = db.transaction()?;
    save_info(&tx, id, &b.info)?;
    tx.execute("DELETE FROM device_packages WHERE device_id=?", [id])?;
    {
        let mut st = tx.prepare("INSERT OR REPLACE INTO device_packages VALUES (?,?,?,?)")?;
        for p in &b.packages {
            st.execute(params![id, p.package, p.version_code, p.version_name])?;
        }
    }
    tx.commit()?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct JobsQuery {
    /// Seconds to hold the request open while there is nothing to do.
    wait: u64,
    /// Also return jobs the device already started, after a restart or a lost connection.
    resume: u8,
}

async fn jobs(
    State(app): State<App>,
    Device(id): Device,
    Query(q): Query<JobsQuery>,
) -> ApiResult<Json<Value>> {
    let states = if q.resume != 0 { OPEN } else { "('pending')" };
    let sql = format!(
        "SELECT j.id, j.package, j.app_name, j.version_code, j.version_name, v.id, v.size, v.sha256
         FROM jobs j JOIN versions v ON v.id=j.version_id
         WHERE j.device_id=? AND j.status IN {states}
         ORDER BY j.package='{AGENT_PACKAGE}', j.id"
    );
    let load = || -> rusqlite::Result<Vec<Value>> {
        app.db()
            .prepare(&sql)?
            .query_map([id], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?, "package": r.get::<_, String>(1)?,
                    "appName": r.get::<_, String>(2)?, "versionCode": r.get::<_, i64>(3)?,
                    "versionName": r.get::<_, String>(4)?, "versionId": r.get::<_, i64>(5)?,
                    "size": r.get::<_, i64>(6)?, "sha256": r.get::<_, String>(7)?,
                }))
            })?
            .collect()
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(q.wait.min(120));
    let waker = app.waker(id);
    let mut resync = false;
    loop {
        // Listen before looking, so a job created in between is not missed.
        let mut woken = std::pin::pin!(waker.notified());
        woken.as_mut().enable();
        let list = load()?;
        // Woken without a new job: something was cancelled or the device was removed, so the
        // device should ask for the complete list.
        if !list.is_empty() || resync {
            return Ok(Json(json!({"jobs": list, "resync": resync})));
        }
        if tokio::time::timeout_at(deadline, woken).await.is_err() {
            return Ok(Json(json!({"jobs": []})));
        }
        resync = true;
    }
}

#[derive(Deserialize)]
struct JobStatus {
    status: String,
    #[serde(default)]
    message: String,
}

async fn job_status(
    State(app): State<App>,
    Device(device): Device,
    Path(id): Path<i64>,
    Json(b): Json<JobStatus>,
) -> ApiResult<StatusCode> {
    if !["downloading", "awaiting_user", "installing", "installed", "failed"]
        .contains(&b.status.as_str())
    {
        return Err(ApiError::bad("invalid_status", "unknown status"));
    }
    let message: String = b.message.chars().take(500).collect();
    let changed = app.db().execute(
        &format!(
            "UPDATE jobs SET status=?, message=?, updated_at=? WHERE id=? AND device_id=? AND status IN {OPEN}"
        ),
        params![b.status, message, now(), id, device],
    )?;
    if changed == 0 {
        // Cancelled or replaced: the device drops it.
        return Err(ApiError::new(StatusCode::CONFLICT, "job_closed", "the job is closed"));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn file(
    State(app): State<App>,
    Device(device): Device,
    Path(version): Path<i64>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let sha: String = app.db().query_row(
        &format!(
            "SELECT v.sha256 FROM versions v WHERE v.id=? AND EXISTS
             (SELECT 1 FROM jobs j WHERE j.version_id=v.id AND j.device_id=? AND j.status IN {OPEN})"
        ),
        [version, device],
        |r| r.get(0),
    )?;
    send_apk(&app, &sha, &headers).await
}

/// Streams an APK. Supports `Range: bytes=N-`, which is what resuming a download needs.
pub async fn send_apk(app: &App, sha: &str, headers: &HeaderMap) -> ApiResult<Response> {
    let mut f = tokio::fs::File::open(app.apk_path(sha)).await?;
    let size = f.metadata().await?.len();
    let start = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("bytes="))
        .and_then(|v| v.strip_suffix('-'))
        .and_then(|v| v.parse::<u64>().ok());
    if start.is_some_and(|s| s >= size) {
        return Ok((
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{size}"))],
        )
            .into_response());
    }
    let from = start.unwrap_or(0);
    f.seek(std::io::SeekFrom::Start(from)).await?;
    let mut res = Response::builder()
        .header(header::CONTENT_TYPE, "application/vnd.android.package-archive")
        .header(header::CONTENT_LENGTH, size - from)
        .header(header::ACCEPT_RANGES, "bytes");
    if start.is_some() {
        res = res
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {from}-{}/{size}", size - 1));
    }
    let body = Body::from_stream(tokio_util::io::ReaderStream::with_capacity(
        f.take(size - from),
        64 * 1024,
    ));
    Ok(res.body(body).expect("valid response"))
}
