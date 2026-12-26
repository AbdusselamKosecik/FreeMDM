//! Routes, static files and the public enrollment page.
use crate::{
    admin, device,
    error::{ApiError, ApiResult},
    state::App,
};
use axum::{
    Router,
    extract::{ConnectInfo, FromRequestParts, Path, State},
    http::{HeaderMap, HeaderValue, header, request::Parts},
    middleware,
    response::{Html, IntoResponse, Response},
    routing::get,
};
use std::{convert::Infallible, net::SocketAddr};

macro_rules! languages {
    ($($code:literal)*) => {
        /// Texts of the web pages. A new language also needs an entry in `LANGUAGES` in app.js.
        pub const LANGUAGES: &[(&str, &str)] =
            &[$(($code, include_str!(concat!("../web/lang/", $code, ".json")))),*];
    };
}
languages!("tr" "en" "de" "fr" "it" "bg" "az" "hy" "ka" "ar" "ur");

/// Address of the peer. Behind a reverse proxy this is the proxy; it is only informational.
pub struct ClientIp(pub String);

impl ClientIp {
    pub fn of(parts: &Parts) -> String {
        parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or(String::new(), |c| c.0.ip().to_string())
    }
}
impl<S: Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self(Self::of(parts)))
    }
}

pub fn routes(app: App) -> Router {
    let asset = |kind: &'static str, body: &'static str| {
        get(move || async move { ([(header::CONTENT_TYPE, kind)], body) })
    };
    Router::new()
        .route("/", asset("text/html; charset=utf-8", include_str!("../web/index.html")))
        .route("/app.js", asset("text/javascript; charset=utf-8", include_str!("../web/app.js")))
        .route("/style.css", asset("text/css; charset=utf-8", include_str!("../web/style.css")))
        .route("/icon.svg", asset("image/svg+xml", include_str!("../web/icon.svg")))
        .route("/lang/{file}", get(language))
        .route("/healthz", get(|| async { "ok" }))
        .route("/enroll", get(|| async { Html(include_str!("../web/enroll.html")) }))
        .route("/enroll.js", asset("text/javascript; charset=utf-8", include_str!("../web/enroll.js")))
        .route("/agent.apk", get(agent_apk))
        .nest("/api/device", device::router())
        .nest("/api/admin", admin::router(app.clone()))
        .layer(middleware::map_response(security_headers))
        .with_state(app)
}

pub fn router(app: App) -> axum::extract::connect_info::IntoMakeServiceWithConnectInfo<Router, SocketAddr> {
    routes(app).into_make_service_with_connect_info::<SocketAddr>()
}

async fn language(Path(file): Path<String>) -> ApiResult<Response> {
    let (_, texts) = LANGUAGES
        .iter()
        .find(|(code, _)| file.strip_suffix(".json") == Some(code))
        .ok_or_else(ApiError::not_found)?;
    Ok(([(header::CONTENT_TYPE, "application/json")], *texts).into_response())
}

async fn security_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    for (name, value) in [
        ("content-security-policy", "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
    ] {
        h.insert(name, HeaderValue::from_static(value));
    }
    h.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-cache"));
    res
}

/// The newest agent, so that a new device can install it from the address in the QR code.
async fn agent_apk(State(app): State<App>, headers: HeaderMap) -> ApiResult<Response> {
    let sha: String = app
        .db()
        .query_row(
            "SELECT v.sha256 FROM versions v JOIN apps a ON a.id=v.app_id WHERE a.package=?
             ORDER BY v.version_code DESC LIMIT 1",
            [device::AGENT_PACKAGE],
            |r| r.get(0),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => ApiError::new(
                axum::http::StatusCode::NOT_FOUND,
                "no_agent",
                "upload the FreeMDM agent APK in the admin panel first",
            ),
            e => e.into(),
        })?;
    let mut res = device::send_apk(&app, &sha, &headers).await?;
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"freemdm.apk\""),
    );
    Ok(res.into_response())
}
