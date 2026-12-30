pub mod base64;
pub mod collections;
pub mod date;
pub mod debug;
pub mod ext;
pub mod hex;
pub mod json;
pub mod media;
pub mod number;
pub mod pagination;
pub mod sql;
pub mod str;
pub mod time;

pub use collections::{Field, PakemKey, PakemList, PakemListExt, PakemSummable};

pub use date::{
    OFFSET_UTC, OFFSET_WIB, OFFSET_WIT, OFFSET_WITA, PakemDate, PakemDateStrExt, PakemDateTime,
    PakemOptionDateStrExt,
};
pub use ext::{PakemOptionStrExt, PakemResultExt, PakemStrExt};
pub use number::{PakemF64Ext, PakemOptionF64Ext};
pub use pagination::PaginationView;
pub use json::{json_decode, json_encode};
pub use media::{data_url, sniff_mime, strip_ole_header};

// Helper functions dan utilities
pub fn env(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}
