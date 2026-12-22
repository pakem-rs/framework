//! Utilitas pengujian opt-in Pakem Framework (`#[cfg(any(test, feature = "testing"))]`).
//!
//! Modul ini **tidak** pernah dikompilasi ke build produksi normal (tidak ada di
//! feature `default`, `api`, `fullstack`, atau `all`).

pub mod client;

pub use client::{CookieJar, MAX_REDIRECT_HOPS, TestClient, extract_csrf_token};
pub use pakem_orm::ambient::{
    TestTxGuard, run_tx_test, tx_on_commit, tx_on_commit_named, tx_on_rollback,
};
