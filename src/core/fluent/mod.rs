//! Helper ekstraksi dan transformasi data terstruktur (JSON / object / array / collection).
//! Structured data extraction and transformation helpers (JSON / object / array / collection).
//!
//! Catatan / Note: Modul ini **bukan** library lokalisasi/terjemahan bahasa (i18n).
//! Gunakan typed `struct` (`#[derive(Deserialize)]`) di `dto.rs` sebagai jalur utama,
//! dan gunakan [`PakemData`] ketika payload bersifat dinamis atau bersarang.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

#[cfg(test)]
mod tests;

/// Nilai JSON bebas sebagai singkatan `serde_json::Value`.
///
/// Arbitrary JSON value alias for `serde_json::Value`.
pub type JsonValue = Value;

/// Objek JSON dinamis (pasangan key-value) sebagai singkatan `serde_json::Map<String, Value>`.
///
/// Dynamic JSON object map alias for `serde_json::Map<String, Value>`.
pub type JsonMap = Map<String, Value>;

/// Array JSON dinamis sebagai singkatan `Vec<Value>`.
///
/// Dynamic JSON array alias for `Vec<Value>`.
pub type JsonArray = Vec<Value>;

/// Batas trait ringkas untuk struct yang bisa diserialisasi dan dideserialisasi JSON.
///
/// Convenience supertrait for types supporting JSON serialization and deserialization.
pub trait JsonContract: Serialize + DeserializeOwned {}
impl<T: Serialize + DeserializeOwned> JsonContract for T {}

/// Menggabungkan dua `JsonMap`; kunci yang sama pada `overlay` akan menimpa `base`.
///
/// Merges two `JsonMap` values; matching keys in `overlay` override `base`.
pub fn json_merge(mut base: JsonMap, overlay: JsonMap) -> JsonMap {
    base.extend(overlay);
    base
}

/// Pembungkus aman di atas [`serde_json::Value`] untuk pembacaan data tanpa panic.
///
/// Safe wrapper over [`serde_json::Value`] for panic-free data access.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PakemData {
    inner: Value,
}

impl From<Value> for PakemData {
    fn from(value: Value) -> Self {
        Self { inner: value }
    }
}

impl PakemData {
    /// Membuat instance [`PakemData`] baru dari [`JsonValue`].
    ///
    /// Creates a new [`PakemData`] instance from a [`JsonValue`].
    pub fn new(value: Value) -> Self {
        Self { inner: value }
    }

    /// Mengakses referensi [`JsonValue`] asli di dalamnya.
    ///
    /// Returns a reference to the underlying [`JsonValue`].
    pub fn raw(&self) -> &Value {
        &self.inner
    }

    /// Akses nilai bersarang memakai notasi titik, mis. `"pasien.alamat"` atau `"items.0.kode"`.
    ///
    /// Access nested values via dot-notation, e.g. `"pasien.alamat"` or `"items.0.kode"`.
    pub fn get(&self, path: &str) -> Option<&Value> {
        if path.is_empty() {
            return Some(&self.inner);
        }

        let mut current = &self.inner;
        for segment in path.split('.') {
            match current {
                Value::Object(map) => current = map.get(segment)?,
                Value::Array(arr) => {
                    let idx: usize = segment.parse().ok()?;
                    current = arr.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(current)
    }

    /// Mengambil teks secara zero-copy (`&str`) tanpa alokasi `String` baru.
    ///
    /// Reads a string slice zero-copy (`&str`) without allocating a new `String`.
    pub fn str(&self, path: &str) -> Option<&str> {
        self.get(path)?.as_str()
    }

    /// Mengambil teks dengan nilai default aman bila key tidak ada atau bukan string.
    ///
    /// Reads a string slice with a safe fallback when missing or non-string.
    pub fn str_or<'a>(&'a self, path: &str, default: &'a str) -> &'a str {
        self.str(path).unwrap_or(default)
    }

    /// Mengambil bilangan bulat (`i64`). / Reads an integer (`i64`).
    pub fn i64(&self, path: &str) -> Option<i64> {
        self.get(path)?.as_i64()
    }

    /// Mengambil bilangan bulat dengan nilai default aman. / Reads an integer with fallback.
    pub fn i64_or(&self, path: &str, default: i64) -> i64 {
        self.i64(path).unwrap_or(default)
    }

    /// Mengambil angka desimal (`f64`). / Reads a floating-point number (`f64`).
    pub fn f64(&self, path: &str) -> Option<f64> {
        self.get(path)?.as_f64()
    }

    /// Mengambil angka desimal dengan nilai default aman. / Reads a float with fallback.
    pub fn f64_or(&self, path: &str, default: f64) -> f64 {
        self.f64(path).unwrap_or(default)
    }

    /// Mengambil nilai boolean (default `false` bila tidak ada atau bukan boolean).
    ///
    /// Reads a boolean value (defaults to `false` if missing or non-boolean).
    pub fn bool(&self, path: &str) -> bool {
        self.get(path).and_then(Value::as_bool).unwrap_or(false)
    }

    /// Mengambil slice array tanpa cloning elemen (disarankan untuk array besar).
    ///
    /// Returns a zero-copy array slice without cloning elements (preferred for large arrays).
    pub fn raw_array(&self, path: &str) -> &[Value] {
        self.get(path)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Memecah array menjadi batch slice tanpa menyalin ulang isi JSON.
    ///
    /// Splits an array into zero-copy slice batches without cloning JSON entries.
    pub fn raw_chunks(&self, path: &str, size: usize) -> std::slice::Chunks<'_, Value> {
        self.raw_array(path).chunks(size.max(1))
    }

    /// Mengubah JSON array pada `path` menjadi `Vec<PakemData>` yang siap di-loop.
    ///
    /// Converts a JSON array at `path` into `Vec<PakemData>` ready for iteration.
    pub fn array(&self, path: &str) -> Vec<PakemData> {
        self.raw_array(path)
            .iter()
            .cloned()
            .map(PakemData::from)
            .collect()
    }

    /// Mengambil satu kolom string saja dari array of object (mis. semua `"kode_obat"`).
    ///
    /// Extracts a single string field from an array of objects (e.g. all `"kode_obat"`).
    pub fn pluck<'a>(&'a self, path: &str, key: &str) -> Vec<&'a str> {
        self.raw_array(path)
            .iter()
            .filter_map(|item| item.get(key).and_then(Value::as_str))
            .collect()
    }

    /// Memecah array menjadi potongan berukuran `size` (aman jika `size == 0`).
    ///
    /// Splits an array into owned chunks of `size` (returns empty `Vec` if `size == 0`).
    pub fn chunk(&self, path: &str, size: usize) -> Vec<Vec<PakemData>> {
        if size == 0 {
            return Vec::new();
        }
        let items = self.array(path);
        if items.is_empty() {
            return Vec::new();
        }
        items.chunks(size).map(|c| c.to_vec()).collect()
    }
}
