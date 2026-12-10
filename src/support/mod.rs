pub mod debug;
pub mod json;
pub mod media;
pub mod sql;
pub mod str;
pub mod time;

pub use json::{json_decode, json_encode};
pub use media::{data_url, sniff_mime, strip_ole_header};

// Helper functions dan utilities
pub fn env(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}
