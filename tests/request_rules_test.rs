//! Test integrasi untuk WP4: `#[request]`, `#[rules("...")]`, `#[label("...")]`,
//! aturan async (`unique`, `exists`), aturan Indonesia (`nik`, `npwp`, `phone_id`),
//! `#[authorize]` pada struct, mode `api` (422) vs `web` (redirect + flash `_errors`/`_old`).

use axum::{
    Extension,
    http::{Request as HttpRequest, StatusCode, header},
};
use pakem::core::auth::AuthUser;
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde_json::json;
use tower::util::ServiceExt;

#[request]
#[authorize("posts.create")]
pub struct CreatePostForm {
    #[rules("required|min:5|max:100", messages("min" = "Judul terlalu pendek"))]
    #[label("Judul")]
    pub title: String,

    #[rules("required|email|unique:wp4_users,email")]
    pub email: String,

    #[rules("nullable|exists:wp4_categories,id")]
    pub category_id: Option<i64>,

    #[rules("nullable|nik")]
    pub nik: Option<String>,

    #[rules("nullable|npwp")]
    pub npwp: Option<String>,

    #[rules("nullable|phone_id")]
    pub phone: Option<String>,
}

#[request]
pub struct UpdateUserEmailForm {
    pub id: i64,
    #[rules("required|email|unique:wp4_users,email,{self.id}")]
    pub email: String,
}

pub struct Wp4Controller;

#[controller("/wp4/posts")]
impl Wp4Controller {
    #[public]
    #[post("/", status = 201)]
    pub async fn store(form: CreatePostForm) -> Reply {
        json!({ "title": form.title, "email": form.email })
    }

    #[public]
    #[put("/users")]
    pub async fn update_email(form: UpdateUserEmailForm) -> Reply {
        json!({ "ok": true, "email": form.email })
    }
}

pub struct Wp4WebController;

#[controller("/wp4/web", web)]
impl Wp4WebController {
    #[public]
    #[post("/")]
    pub async fn store_web(form: UpdateUserEmailForm) -> Reply {
        json!({ "ok": true, "email": form.email })
    }
}

async fn setup_wp4_db(app: &TestApp) {
    DB::exec(
        app.state.db(),
        "CREATE TABLE wp4_categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL, deleted_at TEXT NULL)",
        (),
    )
    .await
    .unwrap();
    DB::exec(
        app.state.db(),
        "CREATE TABLE wp4_users (id INTEGER PRIMARY KEY, email TEXT NOT NULL, deleted_at TEXT NULL)",
        (),
    )
    .await
    .unwrap();

    DB::exec(
        app.state.db(),
        "INSERT INTO wp4_categories (id, name, deleted_at) VALUES (1, 'Teknologi', NULL)",
        (),
    )
    .await
    .unwrap();
    DB::exec(
        app.state.db(),
        "INSERT INTO wp4_users (id, email, deleted_at) VALUES (1, 'terpakai@pakem.id', NULL)",
        (),
    )
    .await
    .unwrap();
}

fn admin_user() -> AuthUser {
    AuthUser {
        sub: "1".to_string(),
        name: "Admin".to_string(),
        email: "admin@pakem.id".to_string(),
        role: "admin".to_string(),
        permissions: vec![],
        exp: 9_999_999_999,
        iat: 0,
    }
}

#[tokio::test]
async fn wp4_rules_json_and_form_unique_exists_and_authorize() {
    let app = TestApp::new().await;
    setup_wp4_db(&app).await;

    let base_router = Wp4Controller::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    // 1. #[authorize] pada struct: tamu -> 401 tanpa baca body
    let req_unauth = HttpRequest::builder()
        .method("POST")
        .uri("/wp4/posts")
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from("invalid-json-not-read"))
        .unwrap();
    let resp_unauth = base_router.clone().oneshot(req_unauth).await.unwrap();
    assert_eq!(resp_unauth.status(), StatusCode::UNAUTHORIZED);

    let authed_router = base_router.layer(Extension(admin_user()));

    // 2. Gagal validasi: emoji min:5 (4 char), unique email terpakai, exists kategori 999, nik/npwp/phone_id salah
    let bad_payload = json!({
        "title": "🎨abc",
        "email": "terpakai@pakem.id",
        "category_id": 999,
        "nik": "12345",
        "npwp": "123",
        "phone": "021555"
    });
    let req_bad = HttpRequest::builder()
        .method("POST")
        .uri("/wp4/posts")
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(bad_payload.to_string()))
        .unwrap();
    let resp_bad = authed_router.clone().oneshot(req_bad).await.unwrap();
    assert_eq!(resp_bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body_bytes = axum::body::to_bytes(resp_bad.into_body(), 1024 * 64)
        .await
        .unwrap();
    let bad_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(bad_json["success"], false);
    assert_eq!(bad_json["errors"]["title"][0], "Judul terlalu pendek");
    assert!(bad_json["errors"]["email"].is_array());
    assert!(bad_json["errors"]["category_id"].is_array());
    assert!(bad_json["errors"]["nik"].is_array());
    assert!(bad_json["errors"]["npwp"].is_array());
    assert!(bad_json["errors"]["phone"].is_array());

    // 3. Sukses via JSON (5 char termasuk emoji, email baru, category_id 1 ada, nik/npwp/phone_id valid)
    let ok_payload = json!({
        "title": "🎨abcd",
        "email": "baru@pakem.id",
        "category_id": 1,
        "nik": "3326010101900001",
        "npwp": "01.234.567.8-901.000",
        "phone": "+6281234567890"
    });
    let req_ok = HttpRequest::builder()
        .method("POST")
        .uri("/wp4/posts")
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(ok_payload.to_string()))
        .unwrap();
    let resp_ok = authed_router.clone().oneshot(req_ok).await.unwrap();
    assert_eq!(resp_ok.status(), StatusCode::CREATED);

    // 4. Sukses via form-urlencoded & unique:{self.id} mengabaikan id sendiri
    let req_form = HttpRequest::builder()
        .method("PUT")
        .uri("/wp4/posts/users")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(axum::body::Body::from("id=1&email=terpakai%40pakem.id"))
        .unwrap();
    let resp_form = authed_router.oneshot(req_form).await.unwrap();
    assert_eq!(resp_form.status(), StatusCode::OK);
}

#[tokio::test]
async fn wp4_web_mode_redirects_safely_ignoring_external_referer() {
    let app = TestApp::new().await;
    setup_wp4_db(&app).await;

    let web_router = Wp4WebController::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    let req = HttpRequest::builder()
        .method("POST")
        .uri("/wp4/web")
        .header(header::HOST, "pakem.test")
        .header(header::REFERER, "https://evil.example/phish")
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(r#"{"id": 2, "email": "bukan-email"}"#))
        .unwrap();

    let resp = web_router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(resp.headers().get(header::LOCATION).unwrap(), "/");
}
