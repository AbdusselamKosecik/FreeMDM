//! API used by the web panel.
use crate::{
    apk,
    db::OPEN,
    device::AGENT_PACKAGE,
    error::{ApiError, ApiResult},
    state::{App, cancel_jobs, hash_token, normalize_url, now, random_token},
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use futures_util::StreamExt;
use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const SESSION_SECONDS: i64 = 7 * 24 * 3600;
const MAX_APK: u64 = 1024 * 1024 * 1024;

pub fn router(app: App) -> Router<App> {
    Router::new()
        .route("/logout", post(logout))
        .route("/password", post(change_password))
        .route("/settings", get(settings).put(save_settings))
        .route("/apps", get(apps))
        .route("/apps/upload", post(upload))
        .route("/versions/{id}", delete(delete_version))
        .route("/devices", get(devices))
        .route("/devices/{id}", get(device).patch(rename_device).delete(delete_device))
        .route("/deploy", post(deploy))
        .route("/jobs", get(jobs))
        .route("/jobs/{id}/cancel", post(cancel_job))
        .route("/enroll-tokens", get(tokens).post(create_token))
        .route("/enroll-tokens/{id}", get(token).delete(delete_token))
        .route_layer(middleware::from_fn_with_state(app, require_session))
        .route("/login", post(login))
        .layer(middleware::from_fn(require_header))
}

/// Browsers cannot add this header to a cross-site form post, so it stops CSRF.
async fn require_header(req: Request, next: Next) -> ApiResult<Response> {
    if req.method() != Method::GET && !req.headers().contains_key("x-freemdm") {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "csrf", "X-FreeMDM header missing"));
    }
    Ok(next.run(req).await)
}

fn session_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix("freemdm="))
}

async fn require_session(State(app): State<App>, req: Request, next: Next) -> ApiResult<Response> {
    let valid = match session_cookie(req.headers()) {
        Some(t) => app
            .db()
            .query_row(
                "SELECT 1 FROM sessions WHERE token_hash=? AND expires_at>?",
                params![hash_token(t), now()],
                |_| Ok(()),
            )
            .optional()?
            .is_some(),
        None => false,
    };
    if !valid {
        return Err(ApiError::unauthorized());
    }
    Ok(next.run(req).await)
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

async fn verify(app: &App, password: String) -> ApiResult<()> {
    let _gate = app.login_gate.lock().await;
    let a = app.clone();
    if !tokio::task::spawn_blocking(move || a.check_password(&password)).await?? {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return Err(ApiError::new(StatusCode::FORBIDDEN, "wrong_password", "wrong password"));
    }
    Ok(())
}

fn new_session(app: &App, headers: &HeaderMap) -> ApiResult<Response> {
    let token = random_token();
    let db = app.db();
    db.execute("DELETE FROM sessions WHERE expires_at<=?", [now()])?;
    db.execute(
        "INSERT INTO sessions VALUES (?,?)",
        params![hash_token(&token), now() + SESSION_SECONDS],
    )?;
    let secure = headers.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let cookie = format!(
        "freemdm={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION_SECONDS}{}",
        if secure { "; Secure" } else { "" }
    );
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Json(b): Json<Login>,
) -> ApiResult<Response> {
    verify(&app, b.password).await?;
    new_session(&app, &headers)
}

async fn logout(State(app): State<App>, headers: HeaderMap) -> ApiResult<StatusCode> {
    if let Some(t) = session_cookie(&headers) {
        app.db().execute("DELETE FROM sessions WHERE token_hash=?", [hash_token(t)])?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ChangePassword {
    current: String,
    new: String,
}

async fn change_password(
    State(app): State<App>,
    headers: HeaderMap,
    Json(b): Json<ChangePassword>,
) -> ApiResult<Response> {
    if b.new.chars().count() < 8 {
        return Err(ApiError::bad("short_password", "the password needs at least 8 characters"));
    }
    verify(&app, b.current).await?;
    let a = app.clone();
    tokio::task::spawn_blocking(move || a.set_password(&b.new)).await??;
    new_session(&app, &headers)
}

/// The address put into QR codes: configured, else how the browser reached us, except that
/// "localhost" is replaced with the LAN address because it means nothing to a device.
fn public_url(app: &App, headers: &HeaderMap) -> ApiResult<String> {
    if let Some(u) = app.setting("public_url")?.filter(|u| !u.is_empty()) {
        return Ok(u);
    }
    if let Some(u) = &app.config.public_url {
        return Ok(u.clone());
    }
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("localhost");
    let proto = match headers.get("x-forwarded-proto") {
        Some(p) if p == "https" => "https",
        _ => "http",
    };
    let name = host.rsplit_once(':').map_or(host, |(n, _)| n);
    if ["localhost", "127.0.0.1", "[::1]"].contains(&name) {
        // Connecting a UDP socket sends nothing; it only picks the outgoing interface.
        let ip = std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()))
            .map(|a| a.ip().to_string());
        if let Ok(ip) = ip {
            return Ok(format!("http://{ip}:{}", app.config.port));
        }
    }
    normalize_url(&format!("{proto}://{host}"))
        .map_err(|e| ApiError::bad("invalid_url", e.to_string()))
}

async fn settings(State(app): State<App>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let agent: Option<String> = app
        .db()
        .query_row(
            "SELECT v.version_name FROM versions v JOIN apps a ON a.id=v.app_id
             WHERE a.package=? ORDER BY v.version_code DESC LIMIT 1",
            [AGENT_PACKAGE],
            |r| r.get(0),
        )
        .optional()?;
    Ok(Json(json!({
        "publicUrl": app.setting("public_url")?.unwrap_or_default(),
        "effectiveUrl": public_url(&app, &headers)?,
        "agentVersion": agent,
        "version": env!("CARGO_PKG_VERSION"),
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveSettings {
    public_url: String,
}

async fn save_settings(
    State(app): State<App>,
    Json(b): Json<SaveSettings>,
) -> ApiResult<StatusCode> {
    let url = match b.public_url.trim() {
        "" => String::new(),
        u => normalize_url(u).map_err(|e| ApiError::bad("invalid_url", e.to_string()))?,
    };
    app.set_setting("public_url", &url)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Runs a query whose first column is a JSON document.
fn json_rows(app: &App, sql: &str, args: impl rusqlite::Params) -> ApiResult<Vec<Value>> {
    let parse = |r: &Row| {
        let text: String = r.get(0)?;
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    };
    let db = app.db();
    let rows = db.prepare(sql)?.query_map(args, parse)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

async fn apps(State(app): State<App>) -> ApiResult<Json<Value>> {
    let rows = json_rows(
        &app,
        "SELECT json_object('id', a.id, 'package', a.package, 'name', a.name, 'signer', a.signer,
           'versions', json((SELECT json_group_array(json_object('id', v.id, 'versionCode', v.version_code,
              'versionName', v.version_name, 'minSdk', v.min_sdk, 'size', v.size,
              'sha256', v.sha256, 'uploadedAt', v.uploaded_at,
              'installed', (SELECT count(*) FROM device_packages p
                            WHERE p.package=a.package AND p.version_code=v.version_code))
              ORDER BY v.version_code DESC)
            FROM versions v WHERE v.app_id=a.id)))
         FROM apps a ORDER BY a.name COLLATE NOCASE",
        [],
    )?;
    Ok(Json(json!(rows)))
}

/// Receives the raw APK as the request body.
async fn upload(State(app): State<App>, body: Body) -> ApiResult<Json<Value>> {
    let tmp = app.config.data.join("apks").join(format!("{}.part", random_token()));
    let result = receive(&app, body, &tmp).await;
    let _ = tokio::fs::remove_file(&tmp).await;
    result
}

async fn receive(app: &App, body: Body, tmp: &std::path::Path) -> ApiResult<Json<Value>> {
    let mut out = tokio::fs::File::create(tmp).await?;
    let (mut hash, mut size) = (Sha256::new(), 0u64);
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ApiError::bad("upload_failed", e.to_string()))?;
        size += chunk.len() as u64;
        if size > MAX_APK {
            return Err(ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                "the file is larger than 1 GB",
            ));
        }
        hash.update(&chunk);
        out.write_all(&chunk).await?;
    }
    out.sync_all().await?;
    drop(out);
    let sha = hex::encode(hash.finalize());
    let path = tmp.to_path_buf();
    let meta = tokio::task::spawn_blocking(move || apk::read(&path))
        .await?
        .map_err(|(code, message)| ApiError::bad(code, message))?;

    let mut db = app.db();
    let tx = db.transaction()?;
    let existing: Option<(i64, String)> = tx
        .query_row("SELECT id, signer FROM apps WHERE package=?", [&meta.package], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let app_id = match existing {
        Some((_, signer)) if signer != meta.signer => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "signer_mismatch",
                "signed with a different key than the versions already here; Android would refuse the update",
            ));
        }
        Some((id, _)) => {
            tx.execute("UPDATE apps SET name=? WHERE id=?", params![meta.name, id])?;
            id
        }
        None => tx.query_row(
            "INSERT INTO apps (package, name, signer) VALUES (?,?,?) RETURNING id",
            params![meta.package, meta.name, meta.signer],
            |r| r.get(0),
        )?,
    };
    let same: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, sha256 FROM versions WHERE app_id=? AND version_code=?",
            [app_id, meta.version_code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let id = match same {
        Some((id, old)) if old == sha => id,
        Some(_) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "version_exists",
                format!("versionCode {} already exists with different content", meta.version_code),
            ));
        }
        None => tx.query_row(
            "INSERT INTO versions (app_id, version_code, version_name, min_sdk, size, sha256, uploaded_at)
             VALUES (?,?,?,?,?,?,?) RETURNING id",
            params![app_id, meta.version_code, meta.version_name, meta.min_sdk, size as i64, sha, now()],
            |r| r.get(0),
        )?,
    };
    // The file goes in place before the commit: a stray file is harmless, a missing one is not.
    std::fs::rename(tmp, app.apk_path(&sha))?;
    tx.commit()?;
    tracing::info!("uploaded {} {}", meta.package, meta.version_name);
    Ok(Json(json!({
        "id": id, "package": meta.package, "name": meta.name,
        "versionCode": meta.version_code, "versionName": meta.version_name,
    })))
}

async fn delete_version(State(app): State<App>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let mut db = app.db();
    let tx = db.transaction()?;
    let sha: String =
        tx.query_row("SELECT sha256 FROM versions WHERE id=?", [id], |r| r.get(0))?;
    cancel_jobs(&tx, "version_id=?", [id], "version deleted")?;
    tx.execute("DELETE FROM versions WHERE id=?", [id])?;
    tx.execute("DELETE FROM apps WHERE id NOT IN (SELECT app_id FROM versions)", [])?;
    tx.commit()?;
    if let Err(e) = std::fs::remove_file(app.apk_path(&sha)) {
        tracing::warn!("cannot remove APK {sha}: {e}");
    }
    Ok(StatusCode::NO_CONTENT)
}

const DEVICE_JSON: &str = "json_object('id', d.id, 'name', d.name, 'manufacturer', d.manufacturer,
  'model', d.model, 'android', d.android, 'sdk', d.sdk, 'agentVersion', d.agent_version,
  'silent', json(iif(d.silent, 'true', 'false')), 'freeBytes', d.free_bytes, 'battery', d.battery,
  'ip', d.ip, 'enrolledAt', d.enrolled_at, 'lastSeen', d.last_seen,
  'online', json(iif(d.last_seen > unixepoch() - 90, 'true', 'false')),
  'openJobs', (SELECT count(*) FROM jobs j WHERE j.device_id=d.id AND j.status IN
    ('pending','downloading','awaiting_user','installing')))";

const JOB_JSON: &str = "json_object('id', j.id, 'deviceId', j.device_id, 'deviceName', d.name,
  'package', j.package, 'appName', j.app_name, 'versionCode', j.version_code,
  'versionName', j.version_name, 'status', j.status, 'message', j.message,
  'createdAt', j.created_at, 'updatedAt', j.updated_at)";

async fn devices(State(app): State<App>) -> ApiResult<Json<Value>> {
    let sql = format!("SELECT {DEVICE_JSON} FROM devices d ORDER BY d.name COLLATE NOCASE, d.id");
    Ok(Json(json!(json_rows(&app, &sql, [])?)))
}

async fn device(State(app): State<App>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let sql = format!("SELECT {DEVICE_JSON} FROM devices d WHERE d.id=?");
    let mut device = json_rows(&app, &sql, [id])?.pop().ok_or_else(ApiError::not_found)?;
    device["packages"] = json!(json_rows(
        &app,
        "SELECT json_object('package', p.package, 'versionCode', p.version_code,
           'versionName', p.version_name, 'name', a.name)
         FROM device_packages p LEFT JOIN apps a ON a.package=p.package
         WHERE p.device_id=? ORDER BY a.id IS NULL, p.package",
        [id],
    )?);
    let sql = format!(
        "SELECT {JOB_JSON} FROM jobs j JOIN devices d ON d.id=j.device_id
         WHERE j.device_id=? ORDER BY j.id DESC LIMIT 50"
    );
    device["jobs"] = json!(json_rows(&app, &sql, [id])?);
    Ok(Json(device))
}

#[derive(Deserialize)]
struct Rename {
    name: String,
}

async fn rename_device(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(b): Json<Rename>,
) -> ApiResult<StatusCode> {
    let name = b.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ApiError::bad("invalid_name", "the name must have 1 to 100 characters"));
    }
    match app.db().execute("UPDATE devices SET name=? WHERE id=?", params![name, id])? {
        0 => Err(ApiError::not_found()),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}

async fn delete_device(State(app): State<App>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    match app.db().execute("DELETE FROM devices WHERE id=?", [id])? {
        0 => Err(ApiError::not_found()),
        _ => {
            app.waker(id).notify_waiters();
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deploy {
    version_id: i64,
    device_ids: Vec<i64>,
}

/// Creates one job per device. An older open job for the same app is replaced. Devices
/// whose Android is too old are skipped and reported back.
async fn deploy(State(app): State<App>, Json(b): Json<Deploy>) -> ApiResult<Json<Value>> {
    let (mut created, mut skipped) = (vec![], vec![]);
    {
        let mut db = app.db();
        let tx = db.transaction()?;
        let (package, name, code, vname, min_sdk): (String, String, i64, String, i64) = tx
            .query_row(
                "SELECT a.package, a.name, v.version_code, v.version_name, v.min_sdk
                 FROM versions v JOIN apps a ON a.id=v.app_id WHERE v.id=?",
                [b.version_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )?;
        for &d in &b.device_ids {
            let sdk: Option<i64> = tx
                .query_row("SELECT sdk FROM devices WHERE id=?", [d], |r| r.get(0))
                .optional()?;
            let Some(sdk) = sdk else { continue };
            if sdk < min_sdk {
                skipped.push(d);
                continue;
            }
            cancel_jobs(&tx, "device_id=? AND package=?", params![d, package], "replaced")?;
            tx.execute(
                "INSERT INTO jobs (device_id, version_id, package, app_name, version_code,
                   version_name, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                params![d, b.version_id, package, name, code, vname, now()],
            )?;
            created.push(d);
        }
        tx.commit()?;
    }
    for &d in &created {
        app.waker(d).notify_waiters();
    }
    Ok(Json(json!({"created": created, "skipped": skipped})))
}

async fn jobs(State(app): State<App>) -> ApiResult<Json<Value>> {
    let sql = format!(
        "SELECT {JOB_JSON} FROM jobs j JOIN devices d ON d.id=j.device_id
         ORDER BY j.status IN {OPEN} DESC, j.id DESC LIMIT 300"
    );
    Ok(Json(json!(json_rows(&app, &sql, [])?)))
}

async fn cancel_job(State(app): State<App>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let db = app.db();
    if cancel_jobs(&db, "id=?", [id], "")? == 0 {
        return Err(ApiError::new(StatusCode::CONFLICT, "job_closed", "the job is already closed"));
    }
    let device = db.query_row("SELECT device_id FROM jobs WHERE id=?", [id], |r| r.get(0))?;
    app.waker(device).notify_waiters();
    Ok(StatusCode::NO_CONTENT)
}

async fn tokens(State(app): State<App>) -> ApiResult<Json<Value>> {
    let rows = json_rows(
        &app,
        "SELECT json_object('id', id, 'label', label, 'maxUses', max_uses, 'uses', uses,
           'createdAt', created_at, 'expiresAt', expires_at,
           'active', json(iif(expires_at>unixepoch() AND (max_uses=0 OR uses<max_uses), 'true', 'false')))
         FROM enroll_tokens ORDER BY id DESC LIMIT 100",
        [],
    )?;
    Ok(Json(json!(rows)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewToken {
    #[serde(default)]
    label: String,
    /// 0 means unlimited.
    max_uses: i64,
    hours: i64,
}

async fn create_token(
    State(app): State<App>,
    Json(b): Json<NewToken>,
) -> ApiResult<Json<Value>> {
    if !(1..=24 * 365).contains(&b.hours) || !(0..=100_000).contains(&b.max_uses) {
        return Err(ApiError::bad("invalid_token", "invalid duration or number of uses"));
    }
    let id: i64 = app.db().query_row(
        "INSERT INTO enroll_tokens (token, label, max_uses, created_at, expires_at)
         VALUES (?,?,?,?,?) RETURNING id",
        params![random_token(), b.label.trim(), b.max_uses, now(), now() + b.hours * 3600],
        |r| r.get(0),
    )?;
    Ok(Json(json!({"id": id})))
}

fn qr(text: &str) -> ApiResult<String> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::L)
        .map_err(|e| anyhow::anyhow!("QR: {e}"))?;
    let svg = code.render::<qrcode::render::svg::Color>().min_dimensions(320, 320).build();
    Ok(format!("data:image/svg+xml;base64,{}", base64::prelude::BASE64_STANDARD.encode(svg)))
}

async fn token(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let base = public_url(&app, &headers)?;
    let (token, label): (String, String) =
        app.db().query_row("SELECT token, label FROM enroll_tokens WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let url = format!("{base}/enroll?t={token}");
    let agent_sha: Option<String> = app
        .db()
        .query_row(
            "SELECT v.sha256 FROM versions v JOIN apps a ON a.id=v.app_id WHERE a.package=?
             ORDER BY v.version_code DESC LIMIT 1",
            [AGENT_PACKAGE],
            |r| r.get(0),
        )
        .optional()?;
    // Read by the setup wizard of a factory-reset device (Android 7+): it installs the agent
    // as device owner, which allows silent installs.
    let owner = match agent_sha.and_then(|s| hex::decode(s).ok()) {
        Some(sha) => {
            let p = "android.app.extra.PROVISIONING_";
            let text = json!({
                format!("{p}DEVICE_ADMIN_COMPONENT_NAME"): format!("{AGENT_PACKAGE}/.AdminReceiver"),
                format!("{p}DEVICE_ADMIN_PACKAGE_DOWNLOAD_LOCATION"): format!("{base}/agent.apk"),
                format!("{p}DEVICE_ADMIN_PACKAGE_CHECKSUM"): BASE64_URL_SAFE_NO_PAD.encode(sha),
                format!("{p}LEAVE_ALL_SYSTEM_APPS_ENABLED"): true,
                format!("{p}SKIP_ENCRYPTION"): true,
                format!("{p}ADMIN_EXTRAS_BUNDLE"): {"url": url},
            });
            Some(qr(&text.to_string())?)
        }
        None => None,
    };
    Ok(Json(json!({"id": id, "label": label, "url": url, "qr": qr(&url)?, "ownerQr": owner})))
}

async fn delete_token(State(app): State<App>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    match app.db().execute("DELETE FROM enroll_tokens WHERE id=?", [id])? {
        0 => Err(ApiError::not_found()),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}
