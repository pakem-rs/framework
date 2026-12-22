//! Stateful HTTP `TestClient`, `CookieJar`, dan helper CSRF opt-in (`#[cfg(any(test, feature = "testing"))]`).

use crate::core::testing::TestResponse;
use axum::{
    Router,
    body::Body,
    http::{Method, Request, header},
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tower::util::ServiceExt;

/// Batas maksimum lompatan `follow_redirect` untuk mencegah redirect loop tak terbatas.
pub const MAX_REDIRECT_HOPS: usize = 10;

/// Cookie jar stateful untuk pengujian HTTP berurutan pada `TestClient`.
#[derive(Debug, Default, Clone)]
pub struct CookieJar {
    cookies: BTreeMap<String, String>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse semua header `Set-Cookie` dari respons HTTP tanpa `unwrap()`.
    /// Cookie dengan `Max-Age=0` atau nilai kosong otomatis dihapus.
    pub fn ingest_headers(&mut self, headers: &axum::http::HeaderMap) {
        for raw in headers.get_all(header::SET_COOKIE) {
            if let Ok(s) = raw.to_str() {
                self.ingest_set_cookie(s);
            }
        }
    }

    pub fn ingest_set_cookie(&mut self, header_val: &str) {
        let mut parts = header_val.split(';');
        let Some(name_val) = parts.next() else {
            return;
        };
        let Some((raw_name, raw_val)) = name_val.split_once('=') else {
            return;
        };
        let name = raw_name.trim();
        let val = raw_val.trim();
        if name.is_empty() {
            return;
        }
        let mut expired = val.is_empty();
        for attr in parts {
            let trimmed = attr.trim();
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("max-age") {
                    if let Ok(secs) = v.trim().parse::<i64>() {
                        if secs <= 0 {
                            expired = true;
                        }
                    }
                }
            }
        }
        if expired {
            self.cookies.remove(name);
        } else {
            self.cookies.insert(name.to_string(), val.to_string());
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.cookies.get(name).map(String::as_str)
    }

    pub fn remove(&mut self, name: &str) {
        self.cookies.remove(name);
    }

    pub fn clear(&mut self) {
        self.cookies.clear();
    }

    pub fn to_header_value(&self) -> Option<String> {
        if self.cookies.is_empty() {
            return None;
        }
        let joined = self
            .cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ");
        Some(joined)
    }
}

/// Ekstraksi ringan token CSRF dari HTML (`<input name="_token" value="...">` atau `<meta name="csrf-token" content="...">`).
pub fn extract_csrf_token(html: &str) -> Option<String> {
    if let Some(pos) = html.find("name=\"csrf-token\"") {
        let slice = &html[pos..];
        if let Some(c_pos) = slice.find("content=\"") {
            let rest = &slice[c_pos + "content=\"".len()..];
            if let Some(end) = rest.find('"') {
                return Some(rest[..end].to_string());
            }
        }
    }
    if let Some(pos) = html.find("name=\"_token\"") {
        let slice = &html[pos..];
        if let Some(v_pos) = slice.find("value=\"") {
            let rest = &slice[v_pos + "value=\"".len()..];
            if let Some(end) = rest.find('"') {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

/// Client HTTP pengujian stateful dengan dukungan `CookieJar`, CSRF token, Bearer auth,
/// dan redirect loop guard.
#[derive(Clone)]
pub struct TestClient {
    router: Router,
    jar: Arc<Mutex<CookieJar>>,
    headers: Vec<(String, String)>,
    csrf_token: Option<String>,
}

impl TestClient {
    pub fn new(router: Router) -> Self {
        Self {
            router,
            jar: Arc::new(Mutex::new(CookieJar::new())),
            headers: Vec::new(),
            csrf_token: None,
        }
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }

    pub fn acting_as_bearer(self, token: impl Into<String>) -> Self {
        self.with_header("authorization", format!("Bearer {}", token.into()))
    }

    pub fn with_csrf_token(mut self, token: impl Into<String>) -> Self {
        self.csrf_token = Some(token.into());
        self
    }

    pub fn as_guest(mut self) -> Self {
        self.headers
            .retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
        if let Ok(mut jar) = self.jar.lock() {
            jar.clear();
        }
        self.csrf_token = None;
        self
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        self.jar
            .lock()
            .ok()
            .and_then(|j| j.get(name).map(str::to_string))
    }

    async fn send(&self, method: Method, path: &str, content_type: Option<&str>, body: Vec<u8>) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(ct) = content_type {
            builder = builder.header(header::CONTENT_TYPE, ct);
        }
        if let Some(cookie_hdr) = self.jar.lock().ok().and_then(|j| j.to_header_value()) {
            builder = builder.header(header::COOKIE, cookie_hdr);
        }
        if let Some(tok) = &self.csrf_token {
            builder = builder.header("x-csrf-token", tok.as_str());
        }
        for (k, v) in &self.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        let req = builder
            .body(Body::from(body))
            .expect("TestClient gagal membangun request HTTP");

        let resp = self
            .router
            .clone()
            .oneshot(req)
            .await
            .expect("TestClient oneshot gagal");

        if let Ok(mut jar) = self.jar.lock() {
            jar.ingest_headers(resp.headers());
        }

        let test_resp = TestResponse::new(resp).await;
        if let Some(tok) = extract_csrf_token(&test_resp.text()) {
            let _ = tok;
        }
        test_resp
    }

    pub async fn get(&self, path: &str) -> TestResponse {
        self.send(Method::GET, path, None, Vec::new()).await
    }

    pub async fn delete(&self, path: &str) -> TestResponse {
        self.send(Method::DELETE, path, None, Vec::new()).await
    }

    pub async fn post_form<T: Serialize>(&self, path: &str, form: &T) -> TestResponse {
        let encoded = serde_urlencoded::to_string(form).expect("Gagal encode form urlencoded");
        self.send(
            Method::POST,
            path,
            Some("application/x-www-form-urlencoded"),
            encoded.into_bytes(),
        )
        .await
    }

    pub async fn put_form<T: Serialize>(&self, path: &str, form: &T) -> TestResponse {
        let encoded = serde_urlencoded::to_string(form).expect("Gagal encode form urlencoded");
        self.send(
            Method::PUT,
            path,
            Some("application/x-www-form-urlencoded"),
            encoded.into_bytes(),
        )
        .await
    }

    pub async fn patch_form<T: Serialize>(&self, path: &str, form: &T) -> TestResponse {
        let encoded = serde_urlencoded::to_string(form).expect("Gagal encode form urlencoded");
        self.send(
            Method::PATCH,
            path,
            Some("application/x-www-form-urlencoded"),
            encoded.into_bytes(),
        )
        .await
    }

    pub async fn post_json<T: Serialize>(&self, path: &str, payload: &T) -> TestResponse {
        let encoded = serde_json::to_vec(payload).expect("Gagal serialisasi payload JSON");
        self.send(Method::POST, path, Some("application/json"), encoded)
            .await
    }

    pub async fn put_json<T: Serialize>(&self, path: &str, payload: &T) -> TestResponse {
        let encoded = serde_json::to_vec(payload).expect("Gagal serialisasi payload JSON");
        self.send(Method::PUT, path, Some("application/json"), encoded)
            .await
    }

    pub async fn patch_json<T: Serialize>(&self, path: &str, payload: &T) -> TestResponse {
        let encoded = serde_json::to_vec(payload).expect("Gagal serialisasi payload JSON");
        self.send(Method::PATCH, path, Some("application/json"), encoded)
            .await
    }

    /// Ikuti header `Location` secara berurutan dengan batas `MAX_REDIRECT_HOPS` (10).
    pub async fn follow_redirect(&self, initial: &TestResponse) -> TestResponse {
        let mut hops = 0usize;
        let mut current = match initial.location() {
            Some(loc) => {
                hops += 1;
                self.get(loc).await
            }
            None => panic!("follow_redirect dipanggil pada respons tanpa header Location"),
        };

        while current.status().is_redirection() {
            if hops >= MAX_REDIRECT_HOPS {
                panic!(
                    "Redirect loop terdeteksi: melebihi batas {MAX_REDIRECT_HOPS} hop (status terakhir: {})",
                    current.status()
                );
            }
            let Some(loc) = current.location().map(str::to_string) else {
                break;
            };
            hops += 1;
            current = self.get(&loc).await;
        }
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json,
        http::StatusCode,
        response::{Html, IntoResponse, Redirect},
        routing::{get, post},
    };
    use serde_json::json;

    #[test]
    fn cookie_jar_parses_and_deletes_expired_cookies() {
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie("session=abc123; Path=/; HttpOnly");
        assert_eq!(jar.get("session"), Some("abc123"));
        jar.ingest_set_cookie("session=; Max-Age=0; Path=/");
        assert_eq!(jar.get("session"), None);
    }

    #[test]
    fn extract_csrf_reads_meta_and_input_tokens() {
        assert_eq!(
            extract_csrf_token(r#"<meta name="csrf-token" content="tok-meta">"#),
            Some("tok-meta".to_string())
        );
        assert_eq!(
            extract_csrf_token(r#"<input type="hidden" name="_token" value="tok-input">"#),
            Some("tok-input".to_string())
        );
    }

    #[tokio::test]
    async fn client_handles_json_form_and_redirect_loop_guard() {
        let router = Router::new()
            .route(
                "/form",
                get(|| async { Html(r#"<input type="hidden" name="_token" value="t1">"#) }),
            )
            .route(
                "/items",
                post(|Json(v): Json<serde_json::Value>| async move {
                    (
                        StatusCode::CREATED,
                        [("x-request-id", "req-1")],
                        Json(json!({ "ok": true, "title": v["title"] })),
                    )
                }),
            )
            .route("/loop", get(|| async { Redirect::temporary("/loop") }))
            .route(
                "/validate",
                post(|| async {
                    (
                        StatusCode::UNPROCESSABLE_ENTITY,
                        Json(json!({ "message": "Invalid", "errors": { "title": ["wajib"] } })),
                    )
                        .into_response()
                }),
            );

        let client = TestClient::new(router);
        client
            .post_json("/items", &json!({ "title": "Halo" }))
            .await
            .assert_status(StatusCode::CREATED)
            .assert_json_path("ok", true)
            .assert_header_exists("x-request-id");

        client
            .post_form("/validate", &[("title", "")])
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
            .assert_validation_error("title");

        let loop_res = client.get("/loop").await;
        let panic_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tokio::runtime::Handle::current().block_on(client.follow_redirect(&loop_res))
        }));
        assert!(panic_res.is_err());
    }
}
