//! Middleware propagasi `x-request-id` dengan validasi karakter ketat dan isolasi `task_local!`.

use axum::{
    extract::Request,
    http::HeaderValue,
    middleware::Next,
    response::Response,
};
use std::sync::Arc;
use tracing::Instrument;

pub const REQUEST_ID_HEADER: &str = "x-request-id";
pub const MAX_REQUEST_ID_LEN: usize = 64;

/// Wrapper bertipe untuk `request_id` di `Request::extensions`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestId(pub Arc<str>);

impl RequestId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Terima `x-request-id` hanya bila panjang `1..=64` dan seluruh byte `[A-Za-z0-9._-]`.
pub fn is_valid_request_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= MAX_REQUEST_ID_LEN
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Hasilkan `request_id` baru menggunakan UUID v7.
pub fn generate_request_id() -> Arc<str> {
    Arc::from(uuid::Uuid::now_v7().to_string())
}

/// Middleware terluar untuk memvalidasi/membangkitkan `x-request-id`,
/// memasukkannya ke `extensions`, `pakem_orm::ambient::scope_request_id`,
/// span `tracing`, dan mengembalikannya pada header respons.
pub async fn request_id_middleware(mut req: Request, next: Next) -> Response {
    let incoming = req
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|s| is_valid_request_id(s));

    let id: Arc<str> = match incoming {
        Some(s) => Arc::from(s),
        None => generate_request_id(),
    };

    req.extensions_mut().insert(RequestId(id.clone()));
    let method = req.method().clone();
    let span = tracing::info_span!("http_request", request_id = %id, method = %method);

    let mut resp = pakem_orm::ambient::scope_request_id(id.clone(), next.run(req))
        .instrument(span)
        .await;

    if let Ok(hv) = HeaderValue::from_str(&id) {
        resp.headers_mut().insert(REQUEST_ID_HEADER, hv);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, middleware, routing::get};
    use tower::util::ServiceExt;

    #[test]
    fn request_id_validation_blocks_crlf_and_oversized() {
        assert!(is_valid_request_id("req-abc_123.4"));
        assert!(!is_valid_request_id(""));
        assert!(!is_valid_request_id("bad\r\ninjected"));
        assert!(!is_valid_request_id("has space"));
        assert!(!is_valid_request_id(&"a".repeat(65)));
    }

    #[tokio::test]
    async fn request_id_echoes_valid_replaces_invalid_and_isolates_concurrent() {
        let app = Router::new()
            .route(
                "/echo",
                get(|| async {
                    pakem_orm::ambient::current_request_id()
                        .map(|s| s.to_string())
                        .unwrap_or_default()
                }),
            )
            .layer(middleware::from_fn(request_id_middleware));

        // Valid header echoed
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/echo")
                    .header(REQUEST_ID_HEADER, "req-abc_123.4")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.headers().get(REQUEST_ID_HEADER).unwrap(), "req-abc_123.4");
        let body = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
        assert_eq!(String::from_utf8_lossy(&body), "req-abc_123.4");

        // Oversized replaced with fresh UUID
        let res_bad = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/echo")
                    .header(REQUEST_ID_HEADER, "x".repeat(200))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let got = res_bad
            .headers()
            .get(REQUEST_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(is_valid_request_id(&got));
        assert!(got.len() <= 64);

        // 20 concurrent requests never cross-contaminate
        let mut handles = Vec::new();
        for i in 0..20 {
            let router = app.clone();
            let expected = format!("concurrent-{i}");
            handles.push(tokio::spawn(async move {
                let r = router
                    .oneshot(
                        Request::builder()
                            .uri("/echo")
                            .header(REQUEST_ID_HEADER, &expected)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let hdr = r.headers().get(REQUEST_ID_HEADER).unwrap().to_str().unwrap().to_string();
                let b = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
                assert_eq!(hdr, expected);
                assert_eq!(String::from_utf8_lossy(&b), expected);
            }));
        }
        for h in handles {
            h.await.unwrap();
        }
    }
}
