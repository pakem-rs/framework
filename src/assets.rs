//! Loader runtime & helper HTML untuk manifest aset hash-busted (`kind: "pakem-asset-manifest"`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub const ASSET_MANIFEST_KIND: &str = "pakem-asset-manifest";
pub const ASSET_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Satu entri aset hash-busted di dalam `pakem-assets.json`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct AssetEntry {
    pub file: String,
    #[serde(default)]
    pub integrity: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub content_type: String,
}

/// Manifest aset hash-busted (`pakem-assets.json`).
/// Terpisah secara ketat dari `pakem-app-manifest`, `pakem-doctor-report`, dan `pakem-compat-matrix`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetManifest {
    pub kind: String,
    pub schema_version: u32,
    #[serde(default = "default_public_prefix")]
    pub public_prefix: String,
    #[serde(default)]
    pub entries: BTreeMap<String, AssetEntry>,
}

fn default_public_prefix() -> String {
    "/build".to_string()
}

/// Header `Cache-Control` aman untuk aset hash-busted vs dev fallback.
pub fn asset_cache_control(is_hashed: bool) -> &'static str {
    if is_hashed {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }
}

/// Validasi path/key aset agar bebas traversal, skema berbahaya, atau karakter injeksi HTML.
pub fn validate_asset_key(key: &str) -> Result<(), String> {
    let trimmed = key.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("Key aset tidak boleh kosong atau mengandung null byte".to_string());
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains("..") {
        return Err(format!("Key aset '{trimmed}' tidak valid (path traversal ditolak)"));
    }
    if trimmed.contains('"') || trimmed.contains('\'') || trimmed.contains('<') || trimmed.contains('>') {
        return Err(format!("Key aset '{trimmed}' mengandung karakter tidak aman"));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("http:") || lower.starts_with("https:") || lower.starts_with("data:") {
        return Err(format!("Key aset '{trimmed}' tidak boleh memakai skema URL"));
    }
    Ok(())
}

/// Escape atribut HTML dasar untuk URL, `integrity`, dan `nonce`.
pub fn html_escape_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Muat dan validasi `pakem-assets.json` ke dalam `Arc<AssetManifest>`.
pub fn load_asset_manifest(path: impl AsRef<Path>) -> Result<Arc<AssetManifest>, String> {
    let path = path.as_ref();
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Gagal membaca manifest aset '{}': {e}", path.display()))?;
    parse_asset_manifest(&raw)
}

/// Parse dan validasi string JSON `pakem-assets.json`.
pub fn parse_asset_manifest(raw: &str) -> Result<Arc<AssetManifest>, String> {
    let manifest: AssetManifest =
        serde_json::from_str(raw).map_err(|e| format!("Manifest aset JSON tidak valid: {e}"))?;
    if manifest.kind != ASSET_MANIFEST_KIND {
        return Err(format!(
            "Header manifest aset tidak valid: mengharapkan kind=\"{}\", mendapat \"{}\"",
            ASSET_MANIFEST_KIND, manifest.kind
        ));
    }
    if manifest.schema_version != ASSET_MANIFEST_SCHEMA_VERSION {
        return Err(format!(
            "Versi skema manifest aset tidak didukung: {} (didukung: {})",
            manifest.schema_version, ASSET_MANIFEST_SCHEMA_VERSION
        ));
    }
    for (k, entry) in &manifest.entries {
        validate_asset_key(k)?;
        validate_asset_key(&entry.file)?;
    }
    Ok(Arc::new(manifest))
}

impl AssetManifest {
    /// Kembalikan URL publik ter-escape untuk key aset (mis. `/build/assets/app.a1b2c3d4e5f6.css`).
    pub fn url_for(&self, key: &str) -> Result<String, String> {
        validate_asset_key(key)?;
        let entry = self
            .entries
            .get(key)
            .ok_or_else(|| format!("ASSET-E001: key aset '{key}' tidak ditemukan di manifest"))?;
        let prefix = self.public_prefix.trim_end_matches('/');
        Ok(html_escape_attr(&format!("{prefix}/{}", entry.file)))
    }

    /// Kembalikan tag `<link>` (CSS) atau `<script>` (JS) lengkap dengan `integrity` SRI dan optional CSP `nonce`.
    pub fn tag_for(&self, key: &str, nonce: Option<&str>) -> Result<String, String> {
        validate_asset_key(key)?;
        let entry = self
            .entries
            .get(key)
            .ok_or_else(|| format!("ASSET-E001: key aset '{key}' tidak ditemukan di manifest"))?;
        let prefix = self.public_prefix.trim_end_matches('/');
        let url = html_escape_attr(&format!("{prefix}/{}", entry.file));
        let sri = if entry.integrity.is_empty() {
            String::new()
        } else {
            format!(
                " integrity=\"{}\" crossorigin=\"anonymous\"",
                html_escape_attr(&entry.integrity)
            )
        };
        let nonce_attr = nonce
            .filter(|n| !n.is_empty())
            .map(|n| format!(" nonce=\"{}\"", html_escape_attr(n)))
            .unwrap_or_default();

        if key.ends_with(".css") || entry.file.ends_with(".css") {
            Ok(format!(
                "<link rel=\"stylesheet\" href=\"{url}\"{sri}{nonce_attr}>"
            ))
        } else if key.ends_with(".js") || entry.file.ends_with(".js") {
            Ok(format!(
                "<script src=\"{url}\"{sri}{nonce_attr} defer></script>"
            ))
        } else {
            Ok(url)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_rejects_wrong_kind_and_unsafe_keys() {
        let wrong_kind = r#"{"kind":"pakem-app-manifest","schema_version":1,"entries":{}}"#;
        let err = parse_asset_manifest(wrong_kind).unwrap_err();
        assert!(err.contains("pakem-asset-manifest"), "got: {err}");

        assert!(validate_asset_key("../secret").is_err());
        assert!(validate_asset_key("javascript:alert(1)").is_err());
        assert!(validate_asset_key("/abs/path.css").is_err());
        assert!(validate_asset_key("css/app.css").is_ok());
    }

    #[test]
    fn assets_renders_escaped_css_js_tags_and_cache_headers() {
        let raw = r#"{
            "kind": "pakem-asset-manifest",
            "schema_version": 1,
            "public_prefix": "/build",
            "entries": {
                "css/app.css": {
                    "file": "assets/app.a1b2c3d4e5f6.css",
                    "integrity": "sha384-abc123",
                    "bytes": 100,
                    "content_type": "text/css; charset=utf-8"
                },
                "js/app.js": {
                    "file": "assets/app.9f8e7d6c5b4a.js",
                    "integrity": "sha384-xyz789",
                    "bytes": 200,
                    "content_type": "application/javascript; charset=utf-8"
                }
            }
        }"#;
        let m = parse_asset_manifest(raw).unwrap();
        let css_tag = m.tag_for("css/app.css", Some("n\"1")).unwrap();
        assert!(css_tag.contains("<link rel=\"stylesheet\" href=\"/build/assets/app.a1b2c3d4e5f6.css\""));
        assert!(css_tag.contains("integrity=\"sha384-abc123\""));
        assert!(css_tag.contains("nonce=\"n&quot;1\""));

        let js_tag = m.tag_for("js/app.js", None).unwrap();
        assert!(js_tag.contains("<script src=\"/build/assets/app.9f8e7d6c5b4a.js\""));
        assert!(js_tag.contains("defer></script>"));

        assert_eq!(asset_cache_control(true), "public, max-age=31536000, immutable");
        assert_eq!(asset_cache_control(false), "no-cache");
    }
}
