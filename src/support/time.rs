//! Modul waktu pure-`std` Pakem (tanpa dependensi `chrono`, mendukung `APP_TIMEZONE`).
//! Pakem's zero-dependency pure-`std` time module (no `chrono`, honors `APP_TIMEZONE`).

use std::time::{SystemTime, UNIX_EPOCH};

use super::date::{OFFSET_UTC, OFFSET_WIB, OFFSET_WIT, OFFSET_WITA, PakemDateTime};

/// Mengembalikan offset detik dari konfigurasi `APP_TIMEZONE` (default `Asia/Jakarta` = +07:00).
/// Returns the UTC offset in seconds from `APP_TIMEZONE` (defaults to `Asia/Jakarta` = +07:00).
pub fn timezone_offset_seconds() -> i32 {
    let tz = crate::config::app().timezone.trim();
    match tz {
        "UTC" | "GMT" | "Etc/UTC" => OFFSET_UTC,
        "Asia/Jakarta" | "Asia/Bangkok" | "Asia/Ho_Chi_Minh" | "WIB" => OFFSET_WIB,
        "Asia/Makassar" | "Asia/Singapore" | "Asia/Kuala_Lumpur" | "WITA" => OFFSET_WITA,
        "Asia/Jayapura" | "Asia/Tokyo" | "Asia/Seoul" | "WIT" => OFFSET_WIT,
        _ => {
            if let Some(hours_str) = tz.strip_prefix("UTC+").or_else(|| tz.strip_prefix('+')) {
                if let Ok(h) = hours_str.split(':').next().unwrap_or("0").parse::<i32>() {
                    return h.clamp(-12, 14) * 3600;
                }
            }
            if let Some(hours_str) = tz.strip_prefix("UTC-").or_else(|| tz.strip_prefix('-')) {
                if let Ok(h) = hours_str.split(':').next().unwrap_or("0").parse::<i32>() {
                    return -h.clamp(0, 12) * 3600;
                }
            }
            OFFSET_WIB
        }
    }
}

/// Mengembalikan Unix timestamp detik saat ini (UTC).
/// Returns the current Unix timestamp in seconds (UTC).
#[inline]
pub fn unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Mengembalikan Unix timestamp milidetik saat ini (UTC).
/// Returns the current Unix timestamp in milliseconds (UTC).
#[inline]
pub fn unix_timestamp_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Mengembalikan `PakemDateTime` saat ini sesuai `APP_TIMEZONE`.
/// Returns the current `PakemDateTime` according to `APP_TIMEZONE`.
#[inline]
pub fn now() -> PakemDateTime {
    PakemDateTime::now_with_offset(timezone_offset_seconds())
}

/// Mengembalikan `PakemDateTime` saat ini dalam WIB (`+07:00`).
/// Returns the current `PakemDateTime` in WIB (`+07:00`).
#[inline]
pub fn now_wib() -> PakemDateTime {
    PakemDateTime::now_wib()
}

/// Mengembalikan `PakemDateTime` saat ini dalam UTC (`+00:00`).
/// Returns the current `PakemDateTime` in UTC (`+00:00`).
#[inline]
pub fn now_utc() -> PakemDateTime {
    PakemDateTime::now_utc()
}

/// Mengembalikan timestamp ISO 8601 dengan offset (`YYYY-MM-DDTHH:MM:SS+07:00`) sesuai `APP_TIMEZONE`.
/// Returns an ISO 8601 timestamp with offset according to `APP_TIMEZONE`.
#[inline]
pub fn now_iso() -> String {
    now().to_iso_offset()
}

/// Mengembalikan format tanggal-waktu standar SQL (`YYYY-MM-DD HH:MM:SS`) sesuai `APP_TIMEZONE`.
/// Returns the SQL datetime string (`YYYY-MM-DD HH:MM:SS`) according to `APP_TIMEZONE`.
#[inline]
pub fn now_sql() -> String {
    now().to_sql()
}

/// Mengembalikan format tanggal-waktu ringkas Indonesia (`DD/MM/YYYY HH:MM`) sesuai `APP_TIMEZONE`.
/// Returns the short Indonesian datetime string (`DD/MM/YYYY HH:MM`).
#[inline]
pub fn now_dmy_hm() -> String {
    now().to_dmy_hm()
}

/// Mengembalikan format tanggal-waktu lengkap Indonesia (`DD/MM/YYYY HH:MM:SS`) sesuai `APP_TIMEZONE`.
/// Returns the full Indonesian datetime string (`DD/MM/YYYY HH:MM:SS`).
#[inline]
pub fn now_dmy_hms() -> String {
    now().to_dmy_hms()
}

/// Mengembalikan `PakemDateTime` sebesar `minutes` menit yang lalu (sesuai `APP_TIMEZONE`).
/// Returns the `PakemDateTime` from `minutes` minutes ago (honoring `APP_TIMEZONE`).
#[inline]
pub fn minutes_ago(minutes: i64) -> PakemDateTime {
    now().sub_minutes(minutes)
}

/// Mengembalikan `PakemDateTime` sebesar `hours` jam yang lalu (sesuai `APP_TIMEZONE`).
/// Returns the `PakemDateTime` from `hours` hours ago (honoring `APP_TIMEZONE`).
#[inline]
pub fn hours_ago(hours: i64) -> PakemDateTime {
    now().sub_hours(hours)
}

/// Mengembalikan `PakemDateTime` sebesar `days` hari yang lalu (sesuai `APP_TIMEZONE`).
/// Returns the `PakemDateTime` from `days` days ago (honoring `APP_TIMEZONE`).
#[inline]
pub fn days_ago(days: i64) -> PakemDateTime {
    now().sub_days(days)
}
