//! Endpoint observabilitas standar (`/health/live` dan `/health/ready`).
//!
//! Seluruh respons publik bersifat *coarse-grained* (hanya `"ok"` / `"degraded"` / `"fail"`),
//! **tidak pernah** membocorkan DSN, pesan error SQL, hostname, port, atau versi framework.

use axum::{
    Json, Router,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Map, Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

pub type BoxHealthFuture = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'static>>;

/// Trait untuk pemeriksaan kesiapan (`/health/ready`).
pub trait HealthCheck: Send + Sync {
    fn name(&self) -> &'static str;
    fn required(&self) -> bool {
        true
    }
    fn check(&self) -> BoxHealthFuture;
}

/// Ambil batas timeout health check dari `PAKEM_HEALTH_TIMEOUT_MS` (default `2000 ms`).
pub fn default_health_timeout() -> Duration {
    let ms = std::env::var("PAKEM_HEALTH_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&v| v > 0 && v <= 30_000)
        .unwrap_or(2000);
    Duration::from_millis(ms)
}

/// Handler `GET /health/live` — zero DB/disk/network IO.
pub async fn health_live() -> Response {
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "status": "ok" })),
    )
        .into_response()
}

/// Jalankan seluruh `HealthCheck` dengan batas timeout per-check dan kembalikan respons ter-redaksi.
pub async fn run_readiness(checks: &[Arc<dyn HealthCheck>], timeout: Duration) -> Response {
    let mut overall = "ok";
    let mut status_code = StatusCode::OK;
    let mut map = Map::new();

    for hc in checks {
        let name = hc.name();
        let req_id = pakem_orm::ambient::current_request_id();
        let res = tokio::time::timeout(timeout, hc.check()).await;
        match res {
            Ok(Ok(())) => {
                map.insert(name.to_string(), Value::String("ok".to_string()));
            }
            Ok(Err(err)) => {
                tracing::error!(
                    request_id = req_id.as_deref().unwrap_or(""),
                    check = name,
                    error = %err,
                    "health check failed"
                );
                map.insert(name.to_string(), Value::String("fail".to_string()));
                if hc.required() {
                    overall = "fail";
                    status_code = StatusCode::SERVICE_UNAVAILABLE;
                } else if overall == "ok" {
                    overall = "degraded";
                }
            }
            Err(_) => {
                tracing::error!(
                    request_id = req_id.as_deref().unwrap_or(""),
                    check = name,
                    timeout_ms = timeout.as_millis() as u64,
                    "health check timed out"
                );
                map.insert(name.to_string(), Value::String("fail".to_string()));
                if hc.required() {
                    overall = "fail";
                    status_code = StatusCode::SERVICE_UNAVAILABLE;
                } else if overall == "ok" {
                    overall = "degraded";
                }
            }
        }
    }

    (
        status_code,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "status": overall,
            "checks": Value::Object(map)
        })),
    )
        .into_response()
}

/// Bangun sub-router publik untuk `/health/live` dan `/health/ready`.
pub fn health_router(checks: Vec<Arc<dyn HealthCheck>>, timeout: Duration) -> Router {
    let checks = Arc::new(checks);
    Router::new()
        .route("/health/live", get(health_live))
        .route(
            "/health/ready",
            get({
                let checks = checks.clone();
                move || {
                    let checks = checks.clone();
                    async move { run_readiness(&checks, timeout).await }
                }
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::util::ServiceExt;

    struct StaticCheck {
        name: &'static str,
        required: bool,
        res: Result<(), &'static str>,
        delay_ms: u64,
    }

    impl HealthCheck for StaticCheck {
        fn name(&self) -> &'static str {
            self.name
        }
        fn required(&self) -> bool {
            self.required
        }
        fn check(&self) -> BoxHealthFuture {
            let res = self.res.map_err(str::to_string);
            let delay = self.delay_ms;
            Box::pin(async move {
                if delay > 0 {
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                }
                res
            })
        }
    }

    #[tokio::test]
    async fn health_live_and_ready_redaction_and_timeout() {
        let router = health_router(
            vec![Arc::new(StaticCheck {
                name: "db",
                required: true,
                res: Ok(()),
                delay_ms: 0,
            })],
            Duration::from_millis(50),
        );

        let live = router
            .clone()
            .oneshot(Request::builder().uri("/health/live").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(live.status(), StatusCode::OK);
        assert_eq!(live.headers().get(header::CACHE_CONTROL).unwrap(), "no-store");
        assert!(live.headers().get(header::SET_COOKIE).is_none());

        let ready_ok = router
            .oneshot(Request::builder().uri("/health/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(ready_ok.status(), StatusCode::OK);
        let body_ok = axum::body::to_bytes(ready_ok.into_body(), usize::MAX).await.unwrap();
        let v_ok: Value = serde_json::from_slice(&body_ok).unwrap();
        assert_eq!(v_ok, json!({ "status": "ok", "checks": { "db": "ok" } }));

        // Required failure must redact DSN/secret
        let router_fail = health_router(
            vec![Arc::new(StaticCheck {
                name: "db",
                required: true,
                res: Err("postgres://admin:SECRET@internal:5432 refused"),
                delay_ms: 0,
            })],
            Duration::from_millis(50),
        );
        let fail_resp = router_fail
            .oneshot(Request::builder().uri("/health/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(fail_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let fail_bytes = axum::body::to_bytes(fail_resp.into_body(), usize::MAX).await.unwrap();
        let fail_text = String::from_utf8_lossy(&fail_bytes);
        assert!(!fail_text.contains("SECRET"));
        assert!(!fail_text.contains("postgres://"));
        assert_eq!(
            serde_json::from_slice::<Value>(&fail_bytes).unwrap(),
            json!({ "status": "fail", "checks": { "db": "fail" } })
        );

        // Hanging check times out promptly
        let router_to = health_router(
            vec![Arc::new(StaticCheck {
                name: "db",
                required: true,
                res: Ok(()),
                delay_ms: 250,
            })],
            Duration::from_millis(40),
        );
        let to_resp = router_to
            .oneshot(Request::builder().uri("/health/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(to_resp.status(), StatusCode::SERVICE_UNAVAILABLE);

        // Optional failure -> 200 degraded
        let router_opt = health_router(
            vec![
                Arc::new(StaticCheck {
                    name: "db",
                    required: true,
                    res: Ok(()),
                    delay_ms: 0,
                }),
                Arc::new(StaticCheck {
                    name: "redis",
                    required: false,
                    res: Err("timeout"),
                    delay_ms: 0,
                }),
            ],
            Duration::from_millis(50),
        );
        let opt_resp = router_opt
            .oneshot(Request::builder().uri("/health/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(opt_resp.status(), StatusCode::OK);
        let opt_bytes = axum::body::to_bytes(opt_resp.into_body(), usize::MAX).await.unwrap();
        let opt_v: Value = serde_json::from_slice(&opt_bytes).unwrap();
        assert_eq!(opt_v["status"], json!("degraded"));
    }
}
