use crate::{
    state::{App, Config},
    web,
};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tower::ServiceExt;

const V1: &[u8] = include_bytes!("../tests/fixtures/demo-v1.apk");
const V2: &[u8] = include_bytes!("../tests/fixtures/demo-v2.apk");
const OTHER_KEY: &[u8] = include_bytes!("../tests/fixtures/demo-v3-other-key.apk");
const UNSIGNED: &[u8] = include_bytes!("../tests/fixtures/demo-v4-unsigned.apk");

struct Server {
    router: Router,
    app: App,
    cookie: String,
    _dir: tempfile::TempDir,
}

impl Server {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let app = App::open(Config {
            port: 8080,
            data: dir.path().into(),
            public_url: Some("http://mdm.test:8080".into()),
        })
        .unwrap();
        app.set_password("correct horse").unwrap();
        let mut s = Self { router: web::routes(app.clone()), app, cookie: String::new(), _dir: dir };
        s.cookie = s.login("correct horse").await.expect("login");
        s
    }

    async fn login(&self, password: &str) -> Option<String> {
        let req = Request::post("/api/admin/login")
            .header("x-freemdm", "1")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "password": password }).to_string()))
            .unwrap();
        let res = self.router.clone().oneshot(req).await.unwrap();
        let cookie = res.headers().get("set-cookie")?.to_str().unwrap();
        Some(cookie.split(';').next().unwrap().to_string())
    }

    async fn raw(&self, req: Request<Body>) -> (StatusCode, Vec<u8>) {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        (status, res.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    async fn json(&self, req: Request<Body>) -> (StatusCode, Value) {
        let (status, body) = self.raw(req).await;
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    async fn admin(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder()
            .method(method)
            .uri(format!("/api/admin{path}"))
            .header("x-freemdm", "1")
            .header("cookie", &self.cookie)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.json(req).await
    }

    async fn upload(&self, apk: &'static [u8]) -> (StatusCode, Value) {
        let req = Request::post("/api/admin/apps/upload")
            .header("x-freemdm", "1")
            .header("cookie", &self.cookie)
            .body(Body::from(apk))
            .unwrap();
        self.json(req).await
    }

    async fn device(&self, token: &str, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder()
            .method(method)
            .uri(format!("/api/device{path}"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.json(req).await
    }

    async fn enroll_token(&self, max_uses: i64) -> String {
        let (_, t) =
            self.admin("POST", "/enroll-tokens", json!({"maxUses": max_uses, "hours": 1})).await;
        let (_, q) = self.admin("GET", &format!("/enroll-tokens/{}", t["id"]), json!(null)).await;
        let url = q["url"].as_str().unwrap();
        url.strip_prefix("http://mdm.test:8080/enroll?t=").expect(url).to_string()
    }

    async fn try_enroll(&self, token: &str, hwid: &str, sdk: i64) -> (StatusCode, Value) {
        self.device("", "POST", "/enroll", json!({
            "token": token, "hwid": hwid,
            "info": {"manufacturer": "Acme", "model": "T1", "android": "6.0.1", "sdk": sdk, "battery": 50}
        }))
        .await
    }

    /// Returns the device id and its token.
    async fn enroll(&self, hwid: &str, sdk: i64) -> (i64, String) {
        let token = self.enroll_token(0).await;
        let (status, d) = self.try_enroll(&token, hwid, sdk).await;
        assert_eq!(status, StatusCode::OK, "{d}");
        (d["deviceId"].as_i64().unwrap(), d["deviceToken"].as_str().unwrap().into())
    }
}

#[tokio::test]
async fn admin_api_needs_a_session_and_the_csrf_header() {
    let s = Server::new().await;
    for path in ["/apps", "/devices", "/jobs", "/settings", "/enroll-tokens"] {
        let req = Request::get(format!("/api/admin{path}")).body(Body::empty()).unwrap();
        assert_eq!(s.json(req).await.0, StatusCode::UNAUTHORIZED, "{path}");
    }
    let req = Request::post("/api/admin/logout")
        .header("cookie", &s.cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(s.json(req).await.0, StatusCode::FORBIDDEN);
    assert!(s.login("wrong password").await.is_none());

    assert_eq!(s.admin("POST", "/logout", json!(null)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(s.admin("GET", "/apps", json!(null)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn changing_the_password_ends_other_sessions() {
    let s = Server::new().await;
    let body = json!({"current": "correct horse", "new": "battery staple"});
    assert_eq!(s.admin("POST", "/password", body).await.0, StatusCode::NO_CONTENT);
    assert_eq!(s.admin("GET", "/apps", json!(null)).await.0, StatusCode::UNAUTHORIZED);
    assert!(s.login("correct horse").await.is_none());
    assert!(s.login("battery staple").await.is_some());
}

#[tokio::test]
async fn upload_reads_the_apk_and_refuses_what_android_would_refuse() {
    let s = Server::new().await;
    let (status, v) = s.upload(V1).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["package"], "com.freemdm.demo");
    assert_eq!(v["name"], "FreeMDM Demo");
    assert_eq!((&v["versionCode"], &v["versionName"]), (&json!(1), &json!("1.1")));
    // The same file again is not an error.
    assert_eq!(s.upload(V1).await.1["id"], v["id"]);
    assert_eq!(s.upload(V2).await.0, StatusCode::OK);

    assert_eq!(s.upload(OTHER_KEY).await.1["error"], "signer_mismatch");
    assert_eq!(s.upload(UNSIGNED).await.1["error"], "unsigned");
    assert_eq!(s.upload(b"not an apk").await.1["error"], "invalid_apk");

    let (status, apps) = s.admin("GET", "/apps", json!(null)).await;
    assert_eq!(status, StatusCode::OK, "{apps}");
    let codes: Vec<_> =
        apps[0]["versions"].as_array().unwrap().iter().map(|v| &v["versionCode"]).collect();
    assert_eq!(codes, [2, 1]);
    assert_eq!(apps[0]["versions"][0]["minSdk"], 19);
    // Only the two accepted files remain.
    assert_eq!(std::fs::read_dir(s.app.config.data.join("apks")).unwrap().count(), 2);

    for v in apps[0]["versions"].as_array().unwrap() {
        let path = format!("/versions/{}", v["id"]);
        assert_eq!(s.admin("DELETE", &path, json!(null)).await.0, StatusCode::NO_CONTENT);
    }
    assert_eq!(s.admin("GET", "/apps", json!(null)).await.1, json!([]));
    assert_eq!(std::fs::read_dir(s.app.config.data.join("apks")).unwrap().count(), 0);
}

#[tokio::test]
async fn enroll_tokens_expire_and_run_out() {
    let s = Server::new().await;
    let token = s.enroll_token(1).await;
    assert_eq!(s.try_enroll(&token, "hardware-1", 23).await.0, StatusCode::OK);
    assert_eq!(s.try_enroll(&token, "hardware-2", 23).await.0, StatusCode::FORBIDDEN);
    assert_eq!(s.try_enroll("made-up", "hardware-3", 23).await.0, StatusCode::FORBIDDEN);

    let token = s.enroll_token(0).await;
    s.app.db().execute("UPDATE enroll_tokens SET expires_at=1", []).unwrap();
    assert_eq!(s.try_enroll(&token, "hardware-4", 23).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn enrolling_again_keeps_the_device_but_replaces_its_token() {
    let s = Server::new().await;
    let (id, old) = s.enroll("hardware-1", 23).await;
    let (again, new) = s.enroll("hardware-1", 23).await;
    assert_eq!(id, again);
    assert_eq!(s.device(&old, "GET", "/jobs", json!(null)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(s.device(&new, "GET", "/jobs", json!(null)).await.0, StatusCode::OK);

    s.admin("DELETE", &format!("/devices/{id}"), json!(null)).await;
    assert_eq!(s.device(&new, "GET", "/jobs", json!(null)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_send_wakes_the_waiting_device_and_is_tracked_to_the_end() {
    let s = Server::new().await;
    let version = s.upload(V1).await.1["id"].as_i64().unwrap();
    let (id, token) = s.enroll("hardware-1", 23).await;
    let (_, stranger) = s.enroll("hardware-2", 23).await;

    let started = Instant::now();
    let (polled, deployed) = tokio::join!(
        s.device(&token, "GET", "/jobs?wait=30", json!(null)),
        async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            s.admin("POST", "/deploy", json!({"versionId": version, "deviceIds": [id]})).await
        }
    );
    assert!(started.elapsed() < Duration::from_secs(5), "the long poll was not woken");
    assert_eq!(deployed.1["created"], json!([id]));
    let job = &polled.1["jobs"][0];
    assert_eq!(job["package"], "com.freemdm.demo");

    let file = format!("/api/device/files/{version}");
    let get = |token: &str, range: Option<&str>| {
        let mut r = Request::get(&file).header("authorization", format!("Bearer {token}"));
        if let Some(v) = range {
            r = r.header("range", v);
        }
        r.body(Body::empty()).unwrap()
    };
    assert_eq!(s.raw(get(&token, None)).await, (StatusCode::OK, V1.to_vec()));
    let (status, rest) = s.raw(get(&token, Some("bytes=100-"))).await;
    assert_eq!((status, &rest[..]), (StatusCode::PARTIAL_CONTENT, &V1[100..]));
    assert_eq!(
        s.raw(get(&token, Some("bytes=99999999-"))).await.0,
        StatusCode::RANGE_NOT_SATISFIABLE
    );
    assert_eq!(s.raw(get(&stranger, None)).await.0, StatusCode::NOT_FOUND);

    let status_path = format!("/jobs/{}/status", job["id"]);
    let post = |token: String, status: &'static str| {
        let (s, path) = (&s, status_path.clone());
        async move { s.device(&token, "POST", &path, json!({ "status": status })).await.0 }
    };
    assert_eq!(post(stranger.clone(), "installed").await, StatusCode::CONFLICT);
    assert_eq!(post(token.clone(), "downloading").await, StatusCode::NO_CONTENT);
    // A started job is only repeated when the device asks to resume.
    assert_eq!(s.device(&token, "GET", "/jobs", json!(null)).await.1["jobs"], json!([]));
    let (_, resumed) = s.device(&token, "GET", "/jobs?resume=1", json!(null)).await;
    assert_eq!(resumed["jobs"][0]["id"], job["id"]);

    assert_eq!(post(token.clone(), "installed").await, StatusCode::NO_CONTENT);
    assert_eq!(post(token.clone(), "failed").await, StatusCode::CONFLICT);
    assert_eq!(s.admin("GET", "/jobs", json!(null)).await.1[0]["status"], "installed");

    let checkin = json!({"info": {"sdk": 23, "silent": true}, "packages":
        [{"package": "com.freemdm.demo", "versionCode": 1, "versionName": "1.1"}]});
    assert_eq!(s.device(&token, "POST", "/checkin", checkin).await.0, StatusCode::NO_CONTENT);
    let (_, d) = s.admin("GET", &format!("/devices/{id}"), json!(null)).await;
    assert_eq!((&d["silent"], &d["online"]), (&json!(true), &json!(true)));
    assert_eq!(d["packages"][0]["name"], "FreeMDM Demo");
    assert_eq!(s.admin("GET", "/apps", json!(null)).await.1[0]["versions"][0]["installed"], 1);
}

#[tokio::test]
async fn a_newer_send_replaces_the_open_one_and_old_androids_are_skipped() {
    let s = Server::new().await;
    let v1 = s.upload(V1).await.1["id"].clone();
    let v2 = s.upload(V2).await.1["id"].clone();
    let (id, token) = s.enroll("hardware-1", 23).await;
    let (ancient, _) = s.enroll("hardware-2", 16).await;
    let (_, r) =
        s.admin("POST", "/deploy", json!({"versionId": v1, "deviceIds": [id, ancient, 999]})).await;
    assert_eq!(r, json!({"created": [id], "skipped": [ancient]}));
    s.admin("POST", "/deploy", json!({"versionId": v2, "deviceIds": [id]})).await;

    let (_, open) = s.device(&token, "GET", "/jobs?resume=1", json!(null)).await;
    assert_eq!(open["jobs"].as_array().unwrap().len(), 1);
    assert_eq!(open["jobs"][0]["versionCode"], 2);

    s.device(&token, "POST", &format!("/jobs/{}/status", open["jobs"][0]["id"]),
        json!({"status": "awaiting_user"})).await;
    let cancel = format!("/jobs/{}/cancel", open["jobs"][0]["id"]);
    let started = Instant::now();
    let (polled, cancelled) = tokio::join!(
        s.device(&token, "GET", "/jobs?wait=30", json!(null)),
        async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            s.admin("POST", &cancel, json!(null)).await.0
        }
    );
    assert_eq!(cancelled, StatusCode::NO_CONTENT);
    assert_eq!(polled.1, json!({"jobs": [], "resync": true}));
    assert!(started.elapsed() < Duration::from_secs(5), "the cancellation did not reach the device");
    assert_eq!(s.admin("POST", &cancel, json!(null)).await.0, StatusCode::CONFLICT);
    let (_, open) = s.device(&token, "GET", "/jobs?resume=1", json!(null)).await;
    assert_eq!(open["jobs"], json!([]));
}

#[tokio::test]
async fn server_address_is_validated() {
    let s = Server::new().await;
    let put = |u: &'static str| s.admin("PUT", "/settings", json!({ "publicUrl": u }));
    assert_eq!(put("ftp://x").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(put("http://x/\"><script>").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(put("https://mdm.example.com/").await.0, StatusCode::NO_CONTENT);
    let (_, v) = s.admin("GET", "/settings", json!(null)).await;
    assert_eq!(v["effectiveUrl"], "https://mdm.example.com");
}

/// The `{placeholders}` of a text, sorted.
fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<_> =
        text.split('{').skip(1).map(|rest| rest.split('}').next().unwrap()).collect();
    found.sort();
    found
}

#[tokio::test]
async fn every_language_is_complete() {
    let s = Server::new().await;
    let parse = |t: &str| serde_json::from_str::<serde_json::Map<String, Value>>(t).unwrap();
    let english = parse(web::LANGUAGES.iter().find(|(c, _)| *c == "en").unwrap().1);
    let menu = include_str!("../web/app.js");
    for (code, texts) in web::LANGUAGES {
        assert!(menu.contains(&format!(" {code}: \"")), "{code} is missing in the menu");
        let req = Request::get(format!("/lang/{code}.json")).body(Body::empty()).unwrap();
        assert_eq!(s.raw(req).await, (StatusCode::OK, texts.as_bytes().to_vec()));

        let texts = parse(texts);
        assert!(texts.keys().eq(english.keys()), "{code} has missing or extra texts");
        for (key, text) in &texts {
            let expected = match &english[key] {
                Value::String(t) => placeholders(t),
                forms => placeholders(forms["other"].as_str().unwrap()),
            };
            match text {
                Value::String(t) => assert_eq!(placeholders(t), expected, "{code} {key}"),
                // Forms such as "one" may leave the number out.
                forms => assert_eq!(
                    placeholders(forms["other"].as_str().unwrap()), expected, "{code} {key}"
                ),
            }
        }
    }
    let req = Request::get("/lang/xx.json").body(Body::empty()).unwrap();
    assert_eq!(s.raw(req).await.0, StatusCode::NOT_FOUND);
}
