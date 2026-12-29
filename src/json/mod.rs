//! Helper serialisasi JSON ringkas & aman untuk HTML/script di Pakem.
//! Concise and script-safe JSON serialization helpers for Pakem.

use serde::Serialize;

#[cfg(test)]
mod tests;

/// Serialisasi ke JSON string dengan log error dan nilai fallback aman.
///
/// Serializes a value to a JSON string, logging errors before returning `fallback`.
#[inline]
pub fn to_string_or<T: Serialize + ?Sized>(value: &T, fallback: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|err| {
        eprintln!("[pakem::json] Gagal serialisasi JSON: {err}");
        fallback.to_string()
    })
}

/// Serialisasi JSON yang aman disisipkan ke tag `<script>` HTML/Blade.
/// Pada JSON normal tanpa `<`, `>`, `&`, U+2028/U+2029 tidak ada alokasi tambahan.
///
/// Script-safe JSON serialization (zero extra allocation on normal payloads).
#[inline]
pub fn to_script_json_or<T: Serialize + ?Sized>(value: &T, fallback: &str) -> String {
    escape_for_script(to_string_or(value, fallback))
}

/// Extension trait fluent agar struct/Vec bisa langsung dipanggil `.to_json_or("{}")`.
///
/// Fluent extension trait for concise `.to_json_or("{}")` calls on any `Serialize` type.
pub trait PakemJsonExt: Serialize {
    /// Serialisasi ketat yang tetap mengembalikan `Result`.
    /// Strict serialization returning `serde_json::Result<String>`.
    #[inline]
    fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Serialisasi dengan log error + fallback saat gagal.
    /// Serializes with error logging and a fallback value on failure.
    #[inline]
    fn to_json_or(&self, fallback: &str) -> String {
        to_string_or(self, fallback)
    }

    /// Serialisasi aman untuk `<script>` HTML/Blade dengan log error + fallback.
    /// Script-safe serialization for HTML/Blade `<script>` blocks with error logging + fallback.
    #[inline]
    fn to_script_json_or(&self, fallback: &str) -> String {
        to_script_json_or(self, fallback)
    }
}

impl<T: Serialize + ?Sized> PakemJsonExt for T {}

#[inline]
fn escape_for_script(json: String) -> String {
    // Fast-path: byte ASCII `<`, `>`, `&` tidak pernah muncul sebagai byte lanjutan UTF-8
    if !json.bytes().any(|b| matches!(b, b'<' | b'>' | b'&'))
        && !json.contains(['\u{2028}', '\u{2029}'])
    {
        return json;
    }

    let mut out = String::with_capacity(json.len() + 16);
    for ch in json.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}
