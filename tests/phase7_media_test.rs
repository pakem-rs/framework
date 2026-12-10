use axum::http::StatusCode;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PakemModel)]
#[pakem(table = "pegawai_media", crate = "::pakem_orm")]
struct PegawaiMedia {
    #[primary_key]
    pub id: i64,
    pub kd_pegawai: String,
    pub nama: String,
    #[pakem(lazy)]
    pub foto: Option<Vec<u8>>,
}

async fn preview_avatar_handler(req: Request) -> PakemResult {
    let kode = req.query_val("kode").unwrap_or_default();
    let kode = kode.trim();
    if kode.is_empty() {
        return req.ok(json!({ "found": false, "avatar_data_url": null }));
    }

    let foto: Option<Vec<u8>> = PegawaiMedia::native(req.db())
        .where_col(PegawaiMedia::KD_PEGAWAI.cast("VARCHAR(50)").eq(kode))
        .value(PegawaiMedia::FOTO)
        .await?
        .filter(|b| !b.is_empty());

    req.ok(json!({
        "found": true,
        "avatar_data_url": foto.map(|b| data_url(&b)),
    }))
}

async fn avatar_image_handler(req: Request) -> PakemResult {
    let kode = req.query_val("kode").unwrap_or_default();
    let Some(bytes) = PegawaiMedia::native(req.db())
        .where_col(PegawaiMedia::KD_PEGAWAI.eq(kode.trim()))
        .value(PegawaiMedia::FOTO)
        .await?
        .filter(|b| !b.is_empty())
    else {
        return req.not_found("Foto tidak ditemukan");
    };

    req.image(bytes)
}

#[tokio::test]
async fn wp7_request_image_and_preview_avatar_work_end_to_end() {
    let base_app = TestApp::new().await;
    let pool = base_app.state.db.as_ref().expect("db pool");

    DB::exec(
        pool,
        "CREATE TABLE pegawai_media (id INTEGER PRIMARY KEY AUTOINCREMENT, kd_pegawai TEXT NOT NULL, nama TEXT NOT NULL, foto BLOB)",
        (),
    )
    .await
    .expect("create table");

    // Legacy Delphi/VB OLE-wrapped PNG
    let mut ole_png = vec![0x15, 0x1C, 0x20, 0x00];
    ole_png.extend_from_slice(b"Bitmap Image\0\0\0\0");
    ole_png.extend_from_slice(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR");

    DB::exec(
        pool,
        "INSERT INTO pegawai_media (kd_pegawai, nama, foto) VALUES (?, ?, ?)",
        [
            pakem_orm::NativeBind::Str("PG-007"),
            pakem_orm::NativeBind::Str("Siti"),
            pakem_orm::NativeBind::Bytes(&ole_png),
        ],
    )
    .await
    .expect("insert");

    let session_store = pakem::core::session::store::PakemSessionStore::Memory(
        tower_sessions::MemoryStore::default(),
    );
    let built_router = Application::new()
        .with_web(
            Router::new()
                .get("/preview-avatar", preview_avatar_handler)
                .get("/avatar-image", avatar_image_handler),
        )
        .build_router(base_app.state.clone(), session_store);
    let app = TestApp {
        router: built_router,
        state: base_app.state,
    };

    let res = app.get("/preview-avatar?kode=PG-007").await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.json();
    let data_url_str = body["data"]["avatar_data_url"]
        .as_str()
        .expect("avatar_data_url string");
    assert!(data_url_str.starts_with("data:image/png;base64,"));

    let img_res = app.get("/avatar-image?kode=PG-007").await;
    assert_eq!(img_res.status(), StatusCode::OK);
    assert_eq!(
        img_res
            .response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("image/png")
    );
    assert!(img_res.response.headers().get("etag").is_some());
    assert_eq!(
        img_res
            .response
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok()),
        Some("public, max-age=86400")
    );
    assert_eq!(
        img_res.body_bytes.as_slice(),
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"
    );
}
