//! Test integrasi untuk WP7: `#[middleware]` (`Next::continue_()` / `Next::deny(...)`)
//! dan `#[provider]` (`register` & `boot` via `App`).

use axum::{
    Extension,
    http::{Request as HttpRequest, StatusCode},
};
use pakem::core::auth::AuthUser;
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde_json::json;
use tower::util::ServiceExt;

#[middleware]
pub async fn only_admin(ctx: Ctx) -> Next {
    if ctx.has_role("admin") {
        Next::continue_()
    } else {
        Next::deny(403, "Khusus admin")
    }
}

pub struct Wp7AdminController;

#[controller("/wp7/admin")]
impl Wp7AdminController {
    #[get("/")]
    pub async fn index() -> Reply {
        json!({ "ok": true, "panel": "admin" })
    }
}

pub struct AppProvider;

#[provider]
impl AppProvider {
    pub fn register(app: App) {
        app.resource("admin", Wp7AdminController);
    }

    pub fn boot(app: App) {
        app.middleware(only_admin);
    }
}

#[tokio::test]
async fn wp7_middleware_and_provider_register_boot() {
    let test_app = TestApp::new().await;
    let mut app_builder = App::new();
    pakem::__private::run_all_providers(&mut app_builder);
    let router = app_builder
        .into_axum_router(test_app.state.clone())
        .with_state(test_app.state.clone());

    // 1. Non-admin -> 403 "Khusus admin"
    let member = AuthUser {
        sub: "2".to_string(),
        name: "Budi".to_string(),
        email: "budi@pakem.id".to_string(),
        role: "member".to_string(),
        permissions: vec![],
        exp: 9_999_999_999,
        iat: 0,
    };
    let req_member = HttpRequest::builder()
        .uri("/wp7/admin")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_member = router
        .clone()
        .layer(Extension(member))
        .oneshot(req_member)
        .await
        .unwrap();
    assert_eq!(resp_member.status(), StatusCode::FORBIDDEN);
    let body_bytes = axum::body::to_bytes(resp_member.into_body(), 1024 * 16)
        .await
        .unwrap();
    let body_str = String::from_utf8_lossy(&body_bytes);
    assert!(
        body_str.contains("Khusus admin"),
        "Unexpected deny body: {body_str}"
    );

    // 2. Admin -> 200 OK { ok: true, panel: "admin" }
    let admin = AuthUser {
        sub: "1".to_string(),
        name: "Admin".to_string(),
        email: "admin@pakem.id".to_string(),
        role: "admin".to_string(),
        permissions: vec![],
        exp: 9_999_999_999,
        iat: 0,
    };
    let req_admin = HttpRequest::builder()
        .uri("/wp7/admin")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_admin = router
        .layer(Extension(admin))
        .oneshot(req_admin)
        .await
        .unwrap();
    assert_eq!(resp_admin.status(), StatusCode::OK);
}
