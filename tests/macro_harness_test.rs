//! WP0 Harness Pengujian Macro (Phase 9: Clean Controller).
//!
//! Inventaris macro sebelum WP1:
//! - `pakem_derive::pakem_form` (proc_macro_attribute; tanpa argumen; membaca `#[rule("required|email|url|min:<n>|max:<n>")]`)
//! - `pakem_derive::PakemModel` (proc_macro_derive; atribut `table`, `primary_key`, `column`, `pakem`, `soft_deletes`)
//! - `pakem_orm::{has_many, has_one, belongs_to, belongs_to_many}` (macro relasi deklaratif)
//! - `TestApp` (`pakem::testing::TestApp`) sudah tersedia sebagai harness HTTP in-memory.

use pakem::pakem_form;
use validator::Validate;

#[pakem_form]
pub struct DummyPhase9Form {
    #[rule("required|min:3")]
    pub title: String,
    #[rule("required|email")]
    pub email: String,
}

#[test]
fn wp0_dummy_macro_harness_smoke_test() {
    let valid = DummyPhase9Form {
        title: "Batik Pekalongan".to_string(),
        email: "dev@pakem.my.id".to_string(),
    };
    assert!(valid.validate().is_ok());

    let invalid = DummyPhase9Form {
        title: "Ab".to_string(),
        email: "bukan-email".to_string(),
    };
    assert!(invalid.validate().is_err());
}
