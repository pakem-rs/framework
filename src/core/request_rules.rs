//! Mesin validasi deklaratif Phase 9 (`#[request]` & `#[rules("...")]`).
//!
//! Mendukung validasi sinkron maupun asinkron (`unique`, `exists`), pesan berbahasa Indonesia
//! dengan cadangan bahasa Inggris, serta penanganan gagal berbeda untuk mode `api` (422 JSON)
//! dan `web` (redirect same-origin dengan flash `_errors` & `_old`).

use crate::core::error::AppError;
use crate::core::runtime::{Ctx, ResponseMode, db};
use crate::database::facade::DB;
use axum::http::header;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::future::Future;
use std::net::IpAddr;
use std::sync::{LazyLock, RwLock};
use uuid::Uuid;

static REGEX_CACHE: LazyLock<RwLock<HashMap<String, regex::Regex>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Kumpulan error validasi per field (`field -> Vec<String>`).
#[derive(Debug, Clone, Default)]
pub struct RequestValidationErrors {
    pub errors: HashMap<String, Vec<String>>,
}

impl RequestValidationErrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, field: &str, message: impl Into<String>) {
        self.errors
            .entry(field.to_string())
            .or_default()
            .push(message.into());
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn into_app_error(self) -> AppError {
        AppError::ValidationMap {
            message: "Validasi gagal.".to_string(),
            errors: self.errors,
        }
    }
}

/// Trait validasi asinkron yang diturunkan oleh `#[request]`.
pub trait Rules: Sized {
    fn validate(&self) -> impl Future<Output = Result<(), RequestValidationErrors>> + Send;
}

/// Ubah nama field snake_case menjadi label manusiawi bahasa Indonesia.
pub fn humanize_attribute(field: &str) -> String {
    match field {
        "title" => "judul".to_string(),
        "content" => "konten".to_string(),
        "name" => "nama".to_string(),
        "email" => "email".to_string(),
        "password" => "kata sandi".to_string(),
        "category_id" => "kategori".to_string(),
        "user_id" => "pengguna".to_string(),
        "phone" | "no_hp" => "nomor HP".to_string(),
        _ => field
            .strip_suffix("_id")
            .unwrap_or(field)
            .replace('_', " "),
    }
}

/// Ambil template pesan validasi berbahasa Indonesia dengan cadangan bahasa Inggris.
pub fn format_validation_message(
    lang: &str,
    rule_key: &str,
    attribute: &str,
    arg1: Option<&str>,
    arg2: Option<&str>,
) -> String {
    let id_tpl = match rule_key {
        "required" => Some(":attribute wajib diisi"),
        "min_str" => Some(":attribute minimal :a karakter"),
        "max_str" => Some(":attribute maksimal :a karakter"),
        "between_str" => Some(":attribute harus antara :a dan :b karakter"),
        "size_str" => Some(":attribute harus tepat :a karakter"),
        "min_num" => Some(":attribute minimal bernilai :a"),
        "max_num" => Some(":attribute maksimal bernilai :a"),
        "between_num" => Some(":attribute harus bernilai antara :a dan :b"),
        "size_num" => Some(":attribute harus bernilai :a"),
        "min_vec" => Some(":attribute minimal memiliki :a item"),
        "max_vec" => Some(":attribute maksimal memiliki :a item"),
        "between_vec" => Some(":attribute harus memiliki antara :a dan :b item"),
        "size_vec" => Some(":attribute harus memiliki tepat :a item"),
        "email" => Some(":attribute harus berupa alamat email yang valid"),
        "url" => Some(":attribute harus berupa URL yang valid"),
        "uuid" => Some(":attribute harus berupa UUID yang valid"),
        "ip" => Some(":attribute harus berupa alamat IP yang valid"),
        "json" => Some(":attribute harus berupa JSON yang valid"),
        "date" => Some(":attribute harus berupa tanggal yang valid"),
        "date_format" => Some(":attribute harus sesuai format tanggal :a"),
        "before" => Some(":attribute harus sebelum :a"),
        "after" => Some(":attribute harus setelah :a"),
        "in" => Some(":attribute harus salah satu dari: :a"),
        "not_in" => Some(":attribute tidak boleh bernilai: :a"),
        "regex" => Some("format :attribute tidak sesuai"),
        "alpha" => Some(":attribute hanya boleh berisi huruf"),
        "alpha_num" => Some(":attribute hanya boleh berisi huruf dan angka"),
        "digits" => Some(":attribute harus terdiri dari :a digit angka"),
        "starts_with" => Some(":attribute harus diawali dengan :a"),
        "ends_with" => Some(":attribute harus diakhiri dengan :a"),
        "confirmed" => Some("konfirmasi :attribute tidak cocok"),
        "same" => Some(":attribute harus sama dengan :a"),
        "different" => Some(":attribute harus berbeda dari :a"),
        "unique" => Some(":attribute sudah terdaftar"),
        "exists" => Some(":attribute tidak ditemukan"),
        "nik" => Some(":attribute harus berupa NIK 16 digit yang valid"),
        "npwp" => Some(":attribute harus berupa NPWP 15 atau 16 digit yang valid"),
        "phone_id" => Some(":attribute harus berupa nomor HP Indonesia yang valid (+62 atau 08)"),
        _ => None,
    };

    let en_tpl = match rule_key {
        "required" => ":attribute is required",
        "min_str" => ":attribute must be at least :a characters",
        "max_str" => ":attribute may not exceed :a characters",
        "email" => ":attribute must be a valid email address",
        "unique" => ":attribute has already been taken",
        "exists" => ":attribute does not exist",
        _ => ":attribute is invalid",
    };

    let tpl = if lang == "en" {
        en_tpl
    } else {
        id_tpl.unwrap_or(en_tpl)
    };

    let mut out = tpl.replace(":attribute", attribute);
    if let Some(a) = arg1 {
        out = out.replace(":a", a);
    }
    if let Some(b) = arg2 {
        out = out.replace(":b", b);
    }
    out
}

pub fn check_email(s: &str) -> bool {
    let trimmed = s.trim();
    if let Some((local, domain)) = trimmed.split_once('@') {
        !local.is_empty()
            && !domain.is_empty()
            && !trimmed.contains(char::is_whitespace)
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
    } else {
        false
    }
}

pub fn check_url(s: &str) -> bool {
    url::Url::parse(s.trim())
        .is_ok_and(|u| u.scheme() == "http" || u.scheme() == "https")
}

pub fn check_uuid(s: &str) -> bool {
    Uuid::parse_str(s.trim()).is_ok()
}

pub fn check_ip(s: &str) -> bool {
    s.trim().parse::<IpAddr>().is_ok()
}

pub fn check_json(s: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(s).is_ok()
}

pub fn check_date(s: &str) -> bool {
    let t = s.trim();
    chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").is_ok()
        || chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%d %H:%M:%S").is_ok()
        || chrono::DateTime::parse_from_rfc3339(t).is_ok()
}

pub fn check_date_format(s: &str, fmt: &str) -> bool {
    let chrono_fmt = fmt
        .replace('Y', "%Y")
        .replace('m', "%m")
        .replace('d', "%d")
        .replace('H', "%H")
        .replace('i', "%M")
        .replace('s', "%S");
    chrono::NaiveDate::parse_from_str(s.trim(), &chrono_fmt).is_ok()
        || chrono::NaiveDateTime::parse_from_str(s.trim(), &chrono_fmt).is_ok()
}

pub fn check_alpha(s: &str) -> bool {
    !s.is_empty() && s.chars().all(char::is_alphabetic)
}

pub fn check_alpha_num(s: &str) -> bool {
    !s.is_empty() && s.chars().all(char::is_alphanumeric)
}

pub fn check_digits(s: &str, n: usize) -> bool {
    s.chars().count() == n && s.chars().all(|c| c.is_ascii_digit())
}

pub fn check_nik(s: &str) -> bool {
    check_digits(s.trim(), 16)
}

pub fn check_npwp(s: &str) -> bool {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.len() == 15 || digits.len() == 16
}

pub fn check_phone_id(s: &str) -> bool {
    let clean: String = s
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    let normalized = if let Some(rest) = clean.strip_prefix("+62") {
        format!("0{}", rest)
    } else if let Some(rest) = clean.strip_prefix("62") {
        format!("0{}", rest)
    } else {
        clean
    };
    normalized.starts_with("08")
        && normalized.len() >= 10
        && normalized.len() <= 14
        && normalized.chars().all(|c| c.is_ascii_digit())
}

pub fn check_regex(s: &str, pattern: &str) -> bool {
    if let Ok(guard) = REGEX_CACHE.read() {
        if let Some(re) = guard.get(pattern) {
            return re.is_match(s);
        }
    }
    let Ok(re) = regex::Regex::new(pattern) else {
        return false;
    };
    let matched = re.is_match(s);
    if let Ok(mut guard) = REGEX_CACHE.write() {
        guard.insert(pattern.to_string(), re);
    }
    matched
}

/// Periksa keunikan nilai pada tabel database (`unique:tabel,kolom[,abaikan_id][,withTrashed]`).
pub async fn check_unique(
    table: &str,
    column: &str,
    value: &str,
    ignore_id: Option<&str>,
    with_trashed: bool,
) -> Result<bool, AppError> {
    let pool = db()?;
    let soft_clause = if with_trashed {
        ""
    } else {
        " AND deleted_at IS NULL"
    };
    let row = if let Some(id_val) = ignore_id.filter(|s| !s.is_empty() && *s != "0") {
        let sql = format!(
            "SELECT 1 AS found FROM {} WHERE {} = ? AND id <> ?{}",
            table, column, soft_clause
        );
        DB::raw(&pool, &sql, [value, id_val]).first().await?
    } else {
        let sql = format!(
            "SELECT 1 AS found FROM {} WHERE {} = ?{}",
            table, column, soft_clause
        );
        DB::raw(&pool, &sql, [value]).first().await?
    };
    Ok(row.is_none())
}

/// Periksa keberadaan nilai pada tabel database (`exists:tabel,kolom[,withTrashed]`).
pub async fn check_exists(
    table: &str,
    column: &str,
    value: &str,
    with_trashed: bool,
) -> Result<bool, AppError> {
    let pool = db()?;
    let soft_clause = if with_trashed {
        ""
    } else {
        " AND deleted_at IS NULL"
    };
    let sql = format!(
        "SELECT 1 AS found FROM {} WHERE {} = ?{}",
        table, column, soft_clause
    );
    let row = DB::raw(&pool, &sql, [value]).first().await?;
    Ok(row.is_some())
}

/// Ekstrak body request (JSON atau form-urlencoded; atau query string jika body kosong).
pub async fn extract_request_body<T: DeserializeOwned>(ctx: &Ctx) -> Result<T, AppError> {
    let body = ctx.take_body().await?;
    let bytes = axum::body::to_bytes(body, 10 * 1024 * 1024)
        .await
        .map_err(|e| AppError::BadRequest(format!("Gagal membaca body request: {}", e)))?;

    let content_type = ctx
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    if bytes.is_empty() {
        let q = ctx.query_raw();
        if !q.is_empty() {
            return serde_urlencoded::from_str::<T>(q).map_err(|e| {
                AppError::BadRequest(format!("Parameter query tidak valid: {}", e))
            });
        }
        return serde_json::from_str::<T>("{}").map_err(|e| {
            AppError::BadRequest(format!("Body request kosong atau tidak valid: {}", e))
        });
    }

    if content_type.contains("application/json") {
        serde_json::from_slice::<T>(&bytes)
            .map_err(|e| AppError::BadRequest(format!("Format JSON tidak valid: {}", e)))
    } else if content_type.contains("application/x-www-form-urlencoded") {
        serde_urlencoded::from_bytes::<T>(&bytes)
            .map_err(|e| AppError::BadRequest(format!("Format form tidak valid: {}", e)))
    } else if bytes.first().is_some_and(|b| *b == b'{' || *b == b'[') {
        serde_json::from_slice::<T>(&bytes)
            .map_err(|e| AppError::BadRequest(format!("Format JSON tidak valid: {}", e)))
    } else {
        serde_urlencoded::from_bytes::<T>(&bytes)
            .map_err(|e| AppError::BadRequest(format!("Format form tidak valid: {}", e)))
    }
}

/// Periksa apakah `Referer` aman (same-origin atau path relatif).
pub fn safe_same_origin_referer(ctx: &Ctx) -> String {
    let Some(referer) = ctx
        .headers()
        .get(header::REFERER)
        .and_then(|v| v.to_str().ok())
    else {
        return "/".to_string();
    };
    if referer.starts_with('/') && !referer.starts_with("//") {
        return referer.to_string();
    }
    let Ok(ref_url) = url::Url::parse(referer) else {
        return "/".to_string();
    };
    let host_header = ctx
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok());
    if let (Some(req_host), Some(ref_host)) = (host_header, ref_url.host_str()) {
        let req_host_only = req_host.split(':').next().unwrap_or(req_host);
        if ref_host.eq_ignore_ascii_case(req_host_only) {
            let mut path = ref_url.path().to_string();
            if let Some(q) = ref_url.query() {
                path.push('?');
                path.push_str(q);
            }
            return path;
        }
    }
    "/".to_string()
}

/// Tangani kegagalan validasi sesuai mode controller (`api` -> 422 JSON, `web` -> redirect + flash).
pub async fn validation_failure_error<T: Serialize>(
    ctx: &Ctx,
    bag: RequestValidationErrors,
    old_payload: &T,
) -> AppError {
    if ctx.mode() == ResponseMode::Web {
        if let Some(session) = ctx.session() {
            let flat: HashMap<String, String> = bag
                .errors
                .iter()
                .filter_map(|(k, v)| v.first().map(|msg| (k.clone(), msg.clone())))
                .collect();
            let _ = session.insert("_errors", flat).await;
            let _ = session.insert("_old", serde_json::json!(old_payload)).await;
        }
        return AppError::RedirectResponse(safe_same_origin_referer(ctx));
    }
    bag.into_app_error()
}
