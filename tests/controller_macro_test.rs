//! Test integrasi untuk WP2: `#[controller]`, atribut route (`#[get]`, `#[post]`, dll.),
//! `resource = "..."`, pembungkusan `return`, metadata doc, dan deteksi rute duplikat.

use axum::http::StatusCode;
use pakem::core::runtime::{mount_routes, Routes};
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde_json::json;

pub struct EmptyController;

#[controller("/empty")]
impl EmptyController {}

pub struct ArticleController;

#[controller("/articles", middleware = ["api"])]
impl ArticleController {
    /// Daftar seluruh artikel.
    #[get("/", name = "articles.index")]
    pub async fn index() -> Reply {
        vec!["Batik", "Tenun"]
    }

    #[get("/{id}", name = "articles.show")]
    pub async fn show(id: i64) -> Reply {
        if id == 9999 {
            return None::<String>;
        }
        // `return` di dalam closure tidak boleh dibungkus sebagai Reply
        #[allow(clippy::needless_return)]
        let doubled: Vec<i64> = vec![id]
            .into_iter()
            .map(|x| {
                return x * 2;
            })
            .collect();
        json!({ "id": id, "doubled": doubled[0] })
    }

    #[public]
    #[post("/", status = 201)]
    pub async fn store() {
        // Tipe kembalian dihilangkan -> otomatis menjadi Reply
        json!({ "created": true })
    }

    #[public]
    #[delete("/{id}", status = 204)]
    pub async fn destroy(id: i64) -> Reply {
        assert!(id > 0);
    }
}

pub struct ResourceItemController;

#[controller(resource = "items")]
impl ResourceItemController {
    pub async fn index() -> Reply {
        vec!["item-1"]
    }

    pub async fn show(item: i64) -> Reply {
        json!({ "item": item })
    }
}

#[tokio::test]
async fn wp2_controller_routes_status_closure_return_and_404() {
    let mut app = TestApp::new().await;
    let router = ArticleController::routes()
        .into_axum_router()
        .unwrap()
        .merge(ResourceItemController::routes().into_axum_router().unwrap())
        .merge(EmptyController::routes().into_axum_router().unwrap())
        .with_state(app.state.clone());
    app.router = router;

    // 1. GET /articles -> 200 & Vec wrapped as { success: true, data: [...] }
    let res = app.get("/articles").await;
    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert_eq!(body["success"], true);
    assert_eq!(body["data"], json!(["Batik", "Tenun"]));

    // 2. GET /articles/21 -> 200 & closure `return` preserved
    let res_show = app.get("/articles/21").await;
    res_show.assert_status(StatusCode::OK);
    let show_json: serde_json::Value = res_show.json();
    assert_eq!(show_json["id"], 21);
    assert_eq!(show_json["doubled"], 42);

    // 3. GET /articles/9999 -> early `return None::<String>` -> 404
    let res_404 = app.get("/articles/9999").await;
    res_404.assert_status(StatusCode::NOT_FOUND);

    // 4. POST /articles -> status = 201 & omitted return type
    let res_post = app.post("/articles", json!({})).await;
    res_post.assert_status(StatusCode::CREATED);
    assert_eq!(res_post.json()["created"], true);

    // 5. DELETE /articles/5 -> status = 204
    let res_del = app.delete("/articles/5").await;
    res_del.assert_status(StatusCode::NO_CONTENT);

    // 6. Resource controller: GET /items dan GET /items/7
    let res_items = app.get("/items").await;
    res_items.assert_status(StatusCode::OK);
    let res_item = app.get("/items/7").await;
    res_item.assert_status(StatusCode::OK);
    assert_eq!(res_item.json()["item"], 7);
}

#[test]
fn wp2_route_meta_doc_and_duplicate_detection() {
    let meta = ArticleController::routes().meta();
    assert_eq!(meta[0].doc.as_deref(), Some("Daftar seluruh artikel."));
    assert_eq!(meta[0].name.as_deref(), Some("articles.index"));
    assert_eq!(meta[0].middleware, vec!["api".to_string()]);

    // Deteksi duplikat lintas controller harus menyebut kedua controller
    let r1 = Routes::new("/dup", "CtrlSatu").get("/", || async { "a" }, "CtrlSatu@a");
    let r2 = Routes::new("/dup", "CtrlDua").get("/", || async { "b" }, "CtrlDua@b");
    let err = mount_routes(vec![r1, r2]).expect_err("harus menolak duplikat");
    assert!(err.contains("CtrlSatu"), "Missing first controller: {err}");
    assert!(err.contains("CtrlDua"), "Missing second controller: {err}");
}
