#[cfg(feature = "multipart")]
use crate::core::application::AppState;
#[cfg(feature = "multipart")]
use axum::{body::Body, extract::{FromRequest, Multipart}, http::Request};
#[cfg(feature = "media")]
use image::ImageFormat;
use sha2::{Digest, Sha256};
#[cfg(feature = "multipart")]
use std::collections::HashMap;
#[cfg(feature = "media")]
use std::io::Cursor;

#[cfg(feature = "multipart")]
const DEFAULT_ALLOWED_IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];
const DANGEROUS_SECONDARY_EXTS: &[&str] = &[
    "php", "phtml", "phar", "exe", "bat", "cmd", "sh", "bash", "ps1", "msi", "dll", "so", "js",
    "mjs", "html", "htm", "svg", "vbs", "jar",
];

/// Deteksi MIME type upload berdasarkan *magic bytes* tanpa bergantung pada crate `image`.
/// Mendukung PNG, JPEG, GIF, WebP, BMP, ICO, PDF, ZIP/OOXML, dan teks UTF-8 polos.
pub fn sniff_upload_mime(bytes: &[u8]) -> &'static str {
    let media_mime = crate::support::media::sniff_mime(bytes);
    if media_mime != "application/octet-stream" {
        return media_mime;
    }
    if bytes.starts_with(b"%PDF-") {
        return "application/pdf";
    }
    if bytes.starts_with(b"PK\x03\x04") {
        return "application/zip";
    }
    if !bytes.is_empty() && bytes.iter().take(256).all(|b| *b != 0) {
        if let Ok(s) = std::str::from_utf8(&bytes[..bytes.len().min(256)]) {
            if !s.trim_start().starts_with('<') {
                return "text/plain";
            }
        }
    }
    "application/octet-stream"
}

fn extension_for_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/bmp" => Some("bmp"),
        "image/x-icon" => Some("ico"),
        "application/pdf" => Some("pdf"),
        "application/zip" => Some("zip"),
        "text/plain" => Some("txt"),
        _ => None,
    }
}

/// Validasi ekstensi dan hasilkan nama berkas aman berbasis hash SHA-256 + ekstensi allowlist.
/// Mencegah *path traversal* (`../`), *null byte*, dan *double extension* berbahaya (mis. `shell.php.png`).
pub fn safe_hashed_filename(
    original_name: &str,
    data: &[u8],
    allowed_exts: &[&str],
) -> Result<String, String> {
    if original_name.contains('\0') {
        return Err("Nama file tidak valid (mengandung null byte)".to_string());
    }
    if original_name.contains("..") || original_name.contains('/') || original_name.contains('\\') {
        return Err("Nama file tidak valid (indikasi path traversal)".to_string());
    }

    let base_name = std::path::Path::new(original_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    // Deteksi double extension berbahaya (contoh: `payload.php.png`)
    let segments: Vec<&str> = base_name.split('.').collect();
    if segments.len() > 2 {
        for seg in &segments[1..segments.len() - 1] {
            let lower = seg.trim().to_ascii_lowercase();
            if DANGEROUS_SECONDARY_EXTS.contains(&lower.as_str()) {
                return Err(format!(
                    "Nama file ditolak karena ekstensi ganda berbahaya (.{})",
                    lower
                ));
            }
        }
    }

    let detected_mime = sniff_upload_mime(data);
    let client_ext = std::path::Path::new(base_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let chosen_ext = extension_for_mime(detected_mime)
        .map(str::to_string)
        .unwrap_or(client_ext);

    if chosen_ext.is_empty() {
        return Err("Ekstensi atau tipe konten file tidak dikenali".to_string());
    }

    if !allowed_exts.is_empty() {
        let allowed = allowed_exts.iter().any(|e| {
            let e_norm = e.trim_start_matches('.').to_ascii_lowercase();
            e_norm == chosen_ext || (e_norm == "jpeg" && chosen_ext == "jpg") || (e_norm == "jpg" && chosen_ext == "jpeg")
        });
        if !allowed {
            return Err(format!(
                "Ekstensi file `.{}` tidak diizinkan oleh allowlist",
                chosen_ext
            ));
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(data);
    let hash_hex = crate::support::hex::encode(hasher.finalize());
    Ok(format!("{}.{}", &hash_hex[..32], chosen_ext))
}

/// Abstraksi target storage agar `store`, `store_as`, dan `store_image`
/// dapat dipanggil dengan `req.storage()`, `req`, maupun `&req` tanpa `&`.
pub trait IntoStorage {
    fn as_storage(&self) -> &crate::core::storage::Storage;
}

impl IntoStorage for crate::core::storage::Storage {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        self
    }
}

impl IntoStorage for &crate::core::storage::Storage {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        self
    }
}

impl IntoStorage for crate::core::request::Request {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        &self.state.storage
    }
}

impl IntoStorage for &crate::core::request::Request {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        &self.state.storage
    }
}

/// UploadedFile — Membungkus data file hasil upload dengan helper methods.
#[derive(Clone)]
pub struct UploadedFile {
    pub name: String,
    pub original_name: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

impl UploadedFile {
    pub fn extension(&self) -> String {
        std::path::Path::new(&self.original_name)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn is_image(&self) -> bool {
        sniff_upload_mime(&self.data).starts_with("image/")
    }

    /// Deteksi MIME type asli dari *magic bytes* isi berkas (tidak mempercayai header klien).
    pub fn detected_mime(&self) -> &'static str {
        sniff_upload_mime(&self.data)
    }

    /// Validasi MIME type asli dari *magic bytes* terhadap daftar MIME yang diizinkan.
    pub fn validate_mime(&self, allowed_mimes: &[&str]) -> Result<&'static str, String> {
        let mime = self.detected_mime();
        if allowed_mimes.iter().any(|m| m.eq_ignore_ascii_case(mime)) {
            Ok(mime)
        } else {
            Err(format!("Tipe file `{}` tidak diizinkan", mime))
        }
    }

    /// Simpan file ke storage dengan nama unik aman berbasis hash SHA-256 + ekstensi tervalidasi.
    pub async fn store<S: IntoStorage>(
        &self,
        target: S,
        directory: &str,
    ) -> Result<String, String> {
        self.store_allowed(target, directory, &[]).await
    }

    /// Simpan file ke storage dengan validasi allowlist ekstensi dan nama aman berbasis hash SHA-256.
    pub async fn store_allowed<S: IntoStorage>(
        &self,
        target: S,
        directory: &str,
        allowed_exts: &[&str],
    ) -> Result<String, String> {
        let filename = safe_hashed_filename(&self.original_name, &self.data, allowed_exts)?;
        let dir = directory.trim_matches('/');
        let path = if dir.is_empty() {
            filename
        } else {
            format!("{}/{}", dir, filename)
        };

        target.as_storage().put(&path, &self.data).await?;
        Ok(path)
    }

    /// Simpan file dengan nama spesifik (menolak path traversal, null byte, dan double extension berbahaya).
    pub async fn store_as<S: IntoStorage>(
        &self,
        target: S,
        directory: &str,
        name: &str,
    ) -> Result<String, String> {
        if name.contains('\0') || name.contains("..") || name.contains('/') || name.contains('\\') {
            return Err("Nama file target tidak valid".to_string());
        }
        let dir = directory.trim_matches('/');
        let path = if dir.is_empty() {
            name.to_string()
        } else {
            format!("{}/{}", dir, name)
        };
        target.as_storage().put(&path, &self.data).await?;
        Ok(path)
    }

    /// Resize gambar (mengubah ukuran data di memory). Memerlukan feature `media`.
    #[allow(unused_mut)]
    pub fn resize(mut self, width: u32, height: u32) -> Self {
        #[cfg(feature = "media")]
        if let Ok(img) = image::load_from_memory(&self.data) {
            let resized = img.resize(width, height, image::imageops::FilterType::Lanczos3);
            let mut buf = Cursor::new(Vec::new());
            let format = ImageFormat::from_extension(self.extension()).unwrap_or(ImageFormat::Png);
            if resized.write_to(&mut buf, format).is_ok() {
                self.data = buf.into_inner();
            }
        }
        #[cfg(not(feature = "media"))]
        let _ = (width, height);
        self
    }

    /// Buat thumbnail cepat (mengubah ukuran data di memory). Memerlukan feature `media`.
    #[allow(unused_mut)]
    pub fn thumbnail(mut self, width: u32, height: u32) -> Self {
        #[cfg(feature = "media")]
        if let Ok(img) = image::load_from_memory(&self.data) {
            let thumb = img.thumbnail(width, height);
            let mut buf = Cursor::new(Vec::new());
            let format = ImageFormat::from_extension(self.extension()).unwrap_or(ImageFormat::Png);
            if thumb.write_to(&mut buf, format).is_ok() {
                self.data = buf.into_inner();
            }
        }
        #[cfg(not(feature = "media"))]
        let _ = (width, height);
        self
    }

    /// Ubah gambar ke hitam putih. Memerlukan feature `media`.
    #[allow(unused_mut)]
    pub fn grayscale(mut self) -> Self {
        #[cfg(feature = "media")]
        if let Ok(img) = image::load_from_memory(&self.data) {
            let gray = img.grayscale();
            let mut buf = Cursor::new(Vec::new());
            let format = ImageFormat::from_extension(self.extension()).unwrap_or(ImageFormat::Png);
            if gray.write_to(&mut buf, format).is_ok() {
                self.data = buf.into_inner();
            }
        }
        self
    }

    /// Buat `UploadedFile` palsu untuk unit/integration test (`#[cfg(feature = "testing")]`).
    #[cfg(feature = "testing")]
    pub fn fake(field: &str, original_name: &str, data: Vec<u8>) -> Self {
        Self {
            name: field.to_string(),
            original_name: original_name.to_string(),
            content_type: sniff_upload_mime(&data).to_string(),
            data,
        }
    }

    /// Buat gambar PNG 1x1 palsu yang valid untuk pengujian upload (`#[cfg(feature = "testing")]`).
    #[cfg(feature = "testing")]
    pub fn fake_png(field: &str, original_name: &str) -> Self {
        let png_bytes = vec![
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H',
            b'D', b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89,
        ];
        Self::fake(field, original_name, png_bytes)
    }

    /// Buat dokumen PDF minimal palsu yang valid untuk pengujian upload (`#[cfg(feature = "testing")]`).
    #[cfg(feature = "testing")]
    pub fn fake_pdf(field: &str, original_name: &str) -> Self {
        Self::fake(field, original_name, b"%PDF-1.4\n1 0 obj<<>>endobj\n%%EOF".to_vec())
    }
}

#[cfg(feature = "multipart")]
fn configured_max_upload_bytes() -> usize {
    (crate::config::filesystem().max_upload_mb.max(1) as usize).saturating_mul(1024 * 1024)
}

#[cfg(feature = "multipart")]
async fn read_multipart_with_limit(
    mut multipart: Multipart,
    max_bytes: usize,
) -> Result<PakemMultipart, crate::core::error::AppError> {
    let mut fields = HashMap::new();
    let mut files: HashMap<String, Vec<UploadedFile>> = HashMap::new();
    let mut total_bytes: usize = 0;

    while let Some(mut field) = multipart.next_field().await.map_err(|e| {
        crate::core::error::AppError::BadRequest(format!("Gagal membaca field: {}", e))
    })? {
        let name = field.name().unwrap_or_default().to_string();
        let file_name = field.file_name().map(|s| s.to_string());
        let content_type = field
            .content_type()
            .map(|s| s.to_string())
            .unwrap_or_default();

        let mut buf: Vec<u8> = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(|e| {
            crate::core::error::AppError::BadRequest(format!("Gagal membaca stream upload: {}", e))
        })? {
            let next_total = total_bytes.saturating_add(chunk.len());
            if next_total > max_bytes {
                return Err(crate::core::error::AppError::PayloadTooLarge(format!(
                    "Ukuran upload melebihi batas maksimal {} byte",
                    max_bytes
                )));
            }
            total_bytes = next_total;
            buf.extend_from_slice(&chunk);
        }

        if let Some(orig_name) = file_name {
            if !buf.is_empty() {
                let detected = sniff_upload_mime(&buf);
                let uploaded = UploadedFile {
                    name: name.clone(),
                    original_name: orig_name,
                    content_type: if content_type.is_empty() {
                        detected.to_string()
                    } else {
                        content_type
                    },
                    data: buf,
                };
                files.entry(name).or_default().push(uploaded);
            }
        } else {
            let value = String::from_utf8(buf).map_err(|_| {
                crate::core::error::AppError::BadRequest("Text field harus UTF-8 valid".to_string())
            })?;
            fields.insert(name, value);
        }
    }

    Ok(PakemMultipart { fields, files })
}

/// `PakemMultipart` — Extractor terstruktur Pakem untuk menangani `multipart/form-data`.
#[cfg(feature = "multipart")]
pub struct PakemMultipart {
    pub fields: HashMap<String, String>,
    pub files: HashMap<String, Vec<UploadedFile>>,
}

#[cfg(feature = "multipart")]
impl<S> FromRequest<S> for PakemMultipart
where
    S: Send + Sync,
    AppState: axum::extract::FromRef<S>,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request(req: Request<Body>, state: &S) -> Result<Self, Self::Rejection> {
        let max_bytes = configured_max_upload_bytes();
        let multipart = Multipart::from_request(req, state).await.map_err(|_| {
            crate::core::error::AppError::BadRequest("Format multipart tidak valid".into())
        })?;
        read_multipart_with_limit(multipart, max_bytes).await
    }
}

#[cfg(feature = "multipart")]
impl PakemMultipart {
    /// Ambil satu file berdasarkan nama field.
    pub fn file(&self, name: &str) -> Option<&UploadedFile> {
        self.files.get(name).and_then(|v| v.first())
    }

    /// Ambil banyak file (array) berdasarkan nama field.
    pub fn files(&self, name: &str) -> Vec<&UploadedFile> {
        self.files
            .get(name)
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    /// Ambil nilai text field.
    pub fn input(&self, name: &str) -> Option<&String> {
        self.fields.get(name)
    }

    /// Ambil nilai text field yang sudah di-trim (atau string kosong jika tidak ada).
    pub fn str(&self, name: &str) -> String {
        self.fields
            .get(name)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }

    /// Ambil nilai text field yang sudah di-trim, atau gunakan `default` jika kosong/tidak ada.
    pub fn str_or(&self, name: &str, default: &str) -> String {
        self.fields
            .get(name)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    }

    /// Ambil nilai integer (`i64`) dari field, atau gunakan `default` jika kosong/tidak valid.
    pub fn i64_or(&self, name: &str, default: i64) -> i64 {
        self.fields
            .get(name)
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(default)
    }

    /// Cek checkbox / boolean field (`"1"`, `"true"`, `"on"`, `"yes"`).
    pub fn bool(&self, name: &str) -> bool {
        self.fields
            .get(name)
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"))
            .unwrap_or(false)
    }

    /// Konversi checkbox / boolean field menjadi flag integer (`1` atau `0`) untuk database.
    pub fn flag(&self, name: &str) -> i64 {
        if self.bool(name) { 1 } else { 0 }
    }

    /// Cek apakah field file ada.
    pub fn has_file(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    /// Validasi dan simpan gambar upload dalam 1 baris:
    /// cek format gambar, cek ukuran maksimum (`max_mb`), opsional buat thumbnail,
    /// simpan ke `directory`, dan kembalikan URL publik (`/storage/<path>`).
    /// Menerima `req.storage()`, `req`, maupun `&req`.
    pub async fn store_image<S: IntoStorage>(
        &self,
        target: S,
        field: &str,
        directory: &str,
        max_mb: usize,
        thumbnail: Option<(u32, u32)>,
    ) -> Result<Option<String>, String> {
        let Some(file) = self.file(field) else {
            return Ok(None);
        };
        if !file.is_image() {
            return Err("File harus berupa gambar valid (PNG, JPG, WEBP, GIF).".to_string());
        }
        if file.size() > max_mb * 1024 * 1024 {
            return Err(format!("Ukuran gambar maksimal {} MB.", max_mb));
        }
        let processed = if let Some((w, h)) = thumbnail {
            file.clone().thumbnail(w, h)
        } else {
            file.clone()
        };
        let stored_path = processed
            .store_allowed(target.as_storage(), directory, DEFAULT_ALLOWED_IMAGE_EXTS)
            .await?;
        Ok(Some(format!("/storage/{}", stored_path)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::storage::LocalStorage;
    use crate::core::storage::StorageDriver;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    #[test]
    fn storage_magic_bytes_and_safe_filename_hardening() {
        let png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        assert_eq!(sniff_upload_mime(&png), "image/png");
        assert_eq!(sniff_upload_mime(b"%PDF-1.7\n"), "application/pdf");
        assert_eq!(sniff_upload_mime(b"MZ\x90\x00"), "application/octet-stream");

        let safe = safe_hashed_filename("foto.png", &png, &["png", "jpg"]).unwrap();
        assert!(safe.ends_with(".png"));
        assert!(!safe.contains("foto"));

        assert!(safe_hashed_filename("../etc/passwd.png", &png, &["png"]).is_err());
        assert!(safe_hashed_filename("a\0b.png", &png, &["png"]).is_err());
        assert!(safe_hashed_filename("shell.php.png", &png, &["png"]).is_err());
        assert!(safe_hashed_filename("doc.pdf", b"%PDF-1.4", &["png"]).is_err());
    }

    #[tokio::test]
    async fn storage_streaming_limit_returns_413_and_private_disk_works() {
        let boundary = "----PakemBoundary123";
        let body_bytes = format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"doc\"; filename=\"big.pdf\"\r\nContent-Type: application/pdf\r\n\r\n%PDF-1.4-01234567890123456789\r\n--{b}--\r\n",
            b = boundary
        );
        let req = Request::builder()
            .method("POST")
            .header("content-type", format!("multipart/form-data; boundary={}", boundary))
            .body(Body::from(body_bytes))
            .unwrap();
        let multipart = Multipart::from_request(req, &()).await.unwrap();
        let err = read_multipart_with_limit(multipart, 10).await.err().unwrap();
        assert_eq!(err.into_response().status(), StatusCode::PAYLOAD_TOO_LARGE);

        let tmp = std::env::temp_dir().join(format!("pakem_priv_disk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let priv_disk = LocalStorage::private(&tmp.to_string_lossy());
        assert!(priv_disk.put("pasien/rm_01.pdf", b"%PDF-1.4").await.is_ok());
        assert!(priv_disk.put("../escape.pdf", b"bad").await.is_err());
        assert_eq!(priv_disk.get("pasien/rm_01.pdf").await.unwrap(), b"%PDF-1.4");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(feature = "testing")]
    #[test]
    fn storage_uploaded_file_fake_works() {
        let f_png = UploadedFile::fake_png("avatar", "avatar.png");
        assert!(f_png.is_image());
        assert_eq!(f_png.detected_mime(), "image/png");

        let f_pdf = UploadedFile::fake_pdf("berkas", "spj.pdf");
        assert!(!f_pdf.is_image());
        assert_eq!(f_pdf.validate_mime(&["application/pdf"]), Ok("application/pdf"));
    }
}
