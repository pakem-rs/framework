//! Test integrasi untuk WP3: Route-model binding (`FromRoute` pada `PakemModel`),
//! `#[authorize("izin")]` sebelum binding (403 tanpa query DB), `route_key`, soft delete, dan `#[can]`.

use axum::{
    Extension,
    http::{Request as HttpRequest, StatusCode},
    middleware,
};
use pakem::core::auth::AuthUser;
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde::{Deserialize, Serialize};
use tower::util::ServiceExt;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[table("wp3_posts")]
#[soft_deletes]
pub struct Wp3Post {
    pub id: i64,
    pub author_id: i64,
    pub slug: String,
    pub title: String,
    pub deleted_at: Option<String>,
}

impl Policy for Wp3Post {
    fn allows(&self, user: &AuthUser, ability: &str) -> bool {
        match ability {
            "update" => self.author_id == user.id(),
            _ => false,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[pakem(table = "wp3_posts", route_key = "slug")]
#[soft_deletes]
pub struct Wp3SlugPost {
    pub id: i64,
    pub author_id: i64,
    pub slug: String,
    pub title: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[table("wp3_missing_posts_never_queried")]
pub struct Wp3MissingPost {
    pub id: i64,
    pub title: String,
}

pub struct Wp3PostController;

#[controller("/wp3/posts")]
impl Wp3PostController {
    #[get("/{post}")]
    pub async fn show(post: Wp3Post) -> Reply {
        post
    }

    #[put("/{post}")]
    #[can("update", post)]
    pub async fn update(post: Wp3Post) -> Reply {
        post
    }

    #[get("/by-slug/{slug_post}")]
    pub async fn by_slug(slug_post: Wp3SlugPost) -> Reply {
        slug_post
    }
}

pub struct Wp3SecureController;

#[controller("/wp3/secure")]
impl Wp3SecureController {
    #[get("/{post}")]
    #[authorize("posts.view")]
    pub async fn show_protected(post: Wp3MissingPost) -> Reply {
        post
    }
}

async fn setup_wp3_db(app: &TestApp) {
    DB::exec(
        app.state.db(),
        "CREATE TABLE wp3_posts (id INTEGER PRIMARY KEY, author_id INTEGER NOT NULL, slug TEXT NOT NULL, title TEXT NOT NULL, deleted_at TEXT NULL)",
        (),
    )
    .await
    .unwrap();

    DB::exec(
        app.state.db(),
        "INSERT INTO wp3_posts (id, author_id, slug, title, deleted_at) VALUES (1, 10, 'batik-pekalongan', 'Batik Pekalongan', NULL), (2, 10, 'dihapus', 'Sudah Dihapus', '2026-12-01 00:00:00')",
        (),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn wp3_route_model_binding_200_404_soft_delete_and_slug() {
    let mut app = TestApp::new().await;
    setup_wp3_db(&app).await;

    app.router = Wp3PostController::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    // 1. Model ditemukan -> 200 OK { success: true, data: { ... } }
    let res = app.get("/wp3/posts/1").await;
    res.assert_status(StatusCode::OK);
    let body = res.json();
    assert_eq!(body["success"], true);
    assert_eq!(body["data"]["title"], "Batik Pekalongan");

    // 2. ID tidak ada -> 404 "Wp3Post tidak ditemukan"
    let res_404 = app.get("/wp3/posts/9999").await;
    res_404.assert_status(StatusCode::NOT_FOUND);
    assert!(
        res_404.text().contains("Wp3Post tidak ditemukan"),
        "Unexpected 404 body: {}",
        res_404.text()
    );

    // 3. Soft-deleted -> 404
    let res_deleted = app.get("/wp3/posts/2").await;
    res_deleted.assert_status(StatusCode::NOT_FOUND);

    // 4. Custom route_key = "slug"
    let res_slug = app.get("/wp3/posts/by-slug/batik-pekalongan").await;
    res_slug.assert_status(StatusCode::OK);
    assert_eq!(res_slug.json()["data"]["id"], 1);
}

#[tokio::test]
async fn wp3_authorize_runs_before_binding_without_db_query_and_can_policy_after() {
    let app = TestApp::new().await;
    setup_wp3_db(&app).await;

    let guest_router = Wp3SecureController::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    // 1. Tamu -> 401 tanpa query ke tabel wp3_missing_posts_never_queried
    let req_guest = HttpRequest::builder()
        .uri("/wp3/secure/9999")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_guest = guest_router.clone().oneshot(req_guest).await.unwrap();
    assert_eq!(resp_guest.status(), StatusCode::UNAUTHORIZED);

    // 2. Pengguna tanpa izin -> 403 tanpa query ke tabel (jika FromRoute jalan pasti 500 no such table)
    let member = AuthUser {
        sub: "20".to_string(),
        name: "Budi".to_string(),
        email: "budi@pakem.id".to_string(),
        role: "member".to_string(),
        permissions: vec![],
        exp: 9_999_999_999,
        iat: 0,
    };
    let member_router = guest_router.layer(Extension(member.clone()));
    let req_forbidden = HttpRequest::builder()
        .uri("/wp3/secure/9999")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_forbidden = member_router.oneshot(req_forbidden).await.unwrap();
    assert_eq!(resp_forbidden.status(), StatusCode::FORBIDDEN);

    // 3. Policy #[can("update", post)]: non-owner -> 403, owner -> 200
    let policy_router = Wp3PostController::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    let non_owner_router = policy_router.clone().layer(Extension(member));
    let req_non_owner = HttpRequest::builder()
        .method("PUT")
        .uri("/wp3/posts/1")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_non_owner = non_owner_router.oneshot(req_non_owner).await.unwrap();
    assert_eq!(resp_non_owner.status(), StatusCode::FORBIDDEN);

    let owner = AuthUser {
        sub: "10".to_string(),
        name: "Owner".to_string(),
        email: "owner@pakem.id".to_string(),
        role: "member".to_string(),
        permissions: vec![],
        exp: 9_999_999_999,
        iat: 0,
    };
    let owner_router = policy_router.layer(middleware::from_fn(
        move |mut req: HttpRequest<axum::body::Body>, next: middleware::Next| {
            let u = owner.clone();
            async move {
                req.extensions_mut().insert(u);
                next.run(req).await
            }
        },
    ));
    let req_owner = HttpRequest::builder()
        .method("PUT")
        .uri("/wp3/posts/1")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp_owner = owner_router.oneshot(req_owner).await.unwrap();
    assert_eq!(resp_owner.status(), StatusCode::OK);
}
