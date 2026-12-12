//! Test integrasi untuk WP1: `Ctx`, `FromContext`, `FromRoute`, `IntoReply`, `Reply`,
//! serta konteks ambient (`db()`, `user()`, `view()`, `redirect()`, `back()`, `spawn()`).

use axum::{Router, http::StatusCode, routing::get};
use pakem::prelude::*;
use pakem::testing::{TestApp, with_context};
use serde_json::json;

async fn handler_with_only_ctx(ctx: Ctx) -> impl axum::response::IntoResponse {
    pakem::__private::run(ctx, |ctx| async move {
        let id = i64::from_route("id", ctx.route("id")?, &ctx).await?;
        let active_db = db()?;
        assert!(!format!("{:?}", active_db.kind).is_empty());
        json!({ "id": id, "ok": true }).into_reply()
    })
    .await
}

#[tokio::test]
async fn wp1_ctx_single_extractor_and_from_route() {
    let mut app = TestApp::new().await;
    let router = Router::new()
        .route("/items/{id}", get(handler_with_only_ctx))
        .with_state(app.state.clone());
    app.router = router;

    let res = app.get("/items/42").await;
    res.assert_status(StatusCode::OK);
    let body: serde_json::Value = res.json();
    assert_eq!(body["id"], 42);
    assert_eq!(body["ok"], true);

    let bad = app.get("/items/bukan-angka").await;
    bad.assert_status(StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn wp1_into_reply_conversions() {
    // Unit -> 200 { success: true }
    let r_unit = ().into_reply().unwrap();
    assert_eq!(r_unit.status(), StatusCode::OK);

    // Option::None -> 404 NotFound dengan nama tipe
    let none_str: Option<String> = None;
    let err = none_str.into_reply().unwrap_err();
    assert!(
        err.to_string().contains("String tidak ditemukan"),
        "Unexpected error: {err}"
    );

    // Vec<T> -> 200 { success: true, data: [...] }
    let r_vec = vec!["satu", "dua"].into_reply().unwrap();
    assert_eq!(r_vec.status(), StatusCode::OK);

    // Result<T, AppError>
    let err_res: Result<String, AppError> = Err(AppError::Unauthorized);
    assert!(matches!(
        err_res.into_reply(),
        Err(AppError::Unauthorized)
    ));
}

#[tokio::test]
async fn wp1_ambient_context_outside_scope_and_with_spawn() {
    // Di luar lingkup konteks harus error jelas, bukan panic
    let outside = db().err().expect("seharusnya error di luar konteks");
    assert!(
        outside
            .to_string()
            .contains("fungsi ini hanya bisa dipakai di dalam controller atau service"),
        "Unexpected outside-ctx error: {outside}"
    );

    let app = TestApp::new().await;
    let ctx = Ctx::for_test(app.state.clone());

    with_context(ctx, async {
        // db() dan user() bekerja di dalam lingkup
        assert!(db().is_ok());
        assert!(user().await.unwrap().is_none());

        // pakem::spawn menyalin konteks ke task baru
        let handle = pakem::spawn(async {
            let inside_spawn = db().is_ok();
            let u = user().await.unwrap();
            (inside_spawn, u.is_none())
        });
        let (inside_ok, guest_ok) = handle.await.unwrap();
        assert!(inside_ok);
        assert!(guest_ok);

        // redirect() dan back() menghasilkan respons 303 See Other
        let redir = redirect("/posts").go().await.unwrap();
        assert_eq!(redir.status(), StatusCode::SEE_OTHER);
        let back_redir = back().go().await.unwrap();
        assert_eq!(back_redir.status(), StatusCode::SEE_OTHER);
    })
    .await;
}
