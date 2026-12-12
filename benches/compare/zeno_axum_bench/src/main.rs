use axum::{
    extract::Path,
    routing::{get, post},
    Router,
};
use std::sync::Arc;
use zenoengine::new_engine;

#[tokio::main]
async fn main() {
    let engine = Arc::new(new_engine());
    let _keep = engine.clone();

    let app = Router::new()
        .route("/", get(|| async { "" }))
        .route("/user/{id}", get(|Path(id): Path<String>| async move { id }))
        .route("/user", post(|| async { "" }));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("Failed to bind 127.0.0.1:3000");
    println!("zeno-rs-axum listening on http://127.0.0.1:3000");
    axum::serve(listener, app).await.unwrap();
}
