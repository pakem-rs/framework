//! Test integrasi untuk WP5: `#[filter(model = ...)]`, `Page`, `DateRange`,
//! whitelist `#[sort]` (422 jika ditolak), escape wildcard `%` pada `#[search]`,
//! dan `#[derive(Resource)]`.

use axum::http::StatusCode;
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[table("wp5_posts")]
pub struct Wp5Post {
    pub id: i64,
    pub status: String,
    pub category_id: i64,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub subtitle: Option<String>,
}

#[filter(model = Wp5Post)]
pub struct Wp5PostFilter {
    #[eq]
    pub status: Option<String>,
    #[eq("category_id")]
    pub category: Option<i64>,
    #[search("title", "content")]
    pub q: Option<String>,
    #[between("created_at")]
    pub date: Option<DateRange>,
    #[sort(allow = "created_at,title", default = "-created_at")]
    pub sort: Option<String>,
    #[page]
    pub page: Page,
}

#[derive(Resource)]
#[resource(from = Wp5Post)]
pub struct Wp5PostResource {
    pub id: i64,
    #[resource(rename = "judul")]
    pub title: String,
    #[resource(skip_if_none)]
    pub subtitle: Option<String>,
}

pub struct Wp5Controller;

#[controller("/wp5/posts")]
impl Wp5Controller {
    #[get("/")]
    pub async fn index(filter: Wp5PostFilter) -> Reply {
        let pool = db()?;
        let qb = filter.apply_to(Wp5Post::query(&pool))?;
        let p = filter.page();
        let paginator = qb.paginate(p.page, p.per_page).await?;
        paginator.resource::<Wp5PostResource>()
    }

    #[get("/{post}")]
    pub async fn show(post: Wp5Post) -> Reply {
        Wp5PostResource::from(post)
    }
}

async fn setup_wp5_db(app: &TestApp) {
    DB::exec(
        app.state.db(),
        "CREATE TABLE wp5_posts (id INTEGER PRIMARY KEY, status TEXT NOT NULL, category_id INTEGER NOT NULL, title TEXT NOT NULL, content TEXT NOT NULL, created_at TEXT NOT NULL, subtitle TEXT NULL)",
        (),
    )
    .await
    .unwrap();

    DB::exec(
        app.state.db(),
        "INSERT INTO wp5_posts (id, status, category_id, title, content, created_at, subtitle) VALUES
         (1, 'published', 10, 'Batik 100% Asli', 'Kain Pekalongan', '2026-12-01', 'Edisi Spesial'),
         (2, 'published', 10, 'Tenun Lurik', 'Kain Jawa', '2026-12-05', NULL),
         (3, 'draft', 20, 'Draft Rahasia', 'Belum terbit', '2026-12-10', NULL)",
        (),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn wp5_filter_search_escape_sort_whitelist_page_cap_and_resource() {
    let mut app = TestApp::new().await;
    setup_wp5_db(&app).await;

    app.router = Wp5Controller::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    // 1. Filter eq + default sort (-created_at) + per_page cap (100000 -> 100)
    let res = app
        .get("/wp5/posts?status=published&category=10&per_page=100000")
        .await;
    res.assert_status(StatusCode::OK);
    let body = res.json();
    assert_eq!(body["success"], true);
    assert_eq!(body["meta"]["per_page"], 100);
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
    // Default -created_at: id=2 (2026-12-05) lebih dulu dari id=1 (2026-12-01)
    assert_eq!(body["data"][0]["id"], 2);
    assert_eq!(body["data"][0]["judul"], "Tenun Lurik");
    // skip_if_none: subtitle None tidak muncul di JSON, sedangkan id=1 punya subtitle
    assert!(body["data"][0].get("subtitle").is_none());
    assert_eq!(body["data"][1]["subtitle"], "Edisi Spesial");

    // 2. Search dengan karakter '%' tidak berlaku sebagai wildcard semua baris
    let res_pct = app.get("/wp5/posts?q=%25").await;
    res_pct.assert_status(StatusCode::OK);
    let pct_items = res_pct.json()["data"].as_array().unwrap().len();
    assert_eq!(pct_items, 1);

    // 3. DateRange between (?date_from=2026-12-02&date_to=2026-12-06)
    let res_date = app
        .get("/wp5/posts?date_from=2026-12-02&date_to=2026-12-06")
        .await;
    res_date.assert_status(StatusCode::OK);
    assert_eq!(res_date.json()["data"].as_array().unwrap().len(), 1);
    assert_eq!(res_date.json()["data"][0]["id"], 2);

    // 4. Sort tidak diizinkan (sort=password) -> 422
    let res_bad_sort = app.get("/wp5/posts?sort=password").await;
    res_bad_sort.assert_status(StatusCode::UNPROCESSABLE_ENTITY);

    // 5. Resource tunggal via From<Wp5Post>
    let res_one = app.get("/wp5/posts/1").await;
    res_one.assert_status(StatusCode::OK);
    assert_eq!(res_one.json()["data"]["judul"], "Batik 100% Asli");
}
