//! Helper presentasi paginasi untuk view Blade & REST/SSR partial.
//!
//! Pagination presentation helper for Blade views and SSR partial responses.
//! Ditempatkan di `framework/src/support/` agar `pakem-orm` tetap murni data/query
//! dan `PaginationView` dapat digunakan untuk sumber data apa pun (ORM, raw SQL, API).

use serde::{Deserialize, Serialize};

/// Model presentasi paginasi siap render di template Blade maupun JSON API.
///
/// Ready-to-render pagination view model for Blade templates and JSON APIs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaginationView<T> {
    /// Daftar item pada halaman saat ini. / Items for the current page.
    pub items: Vec<T>,
    /// Total seluruh baris data. / Total number of records across all pages.
    pub total: usize,
    /// Jumlah item per halaman. / Number of items per page.
    pub per_page: usize,
    /// Nomor halaman aktif (1-indexed). / Active page number (1-indexed).
    pub current_page: usize,
    /// Nomor halaman terakhir (minimal 1). / Last page number (at least 1).
    pub last_page: usize,
    /// Nomor urut baris pertama di halaman ini (0 jika kosong). / First item index on page (0 if empty).
    pub from: usize,
    /// Nomor urut baris terakhir di halaman ini (0 jika kosong). / Last item index on page (0 if empty).
    pub to: usize,
    /// Daftar nomor halaman untuk tombol navigasi (sliding window). / Page numbers for navigation buttons.
    pub pages: Vec<usize>,
    /// Apakah tersedia halaman sebelumnya. / Whether a previous page exists.
    pub has_prev: bool,
    /// Apakah tersedia halaman berikutnya. / Whether a next page exists.
    pub has_next: bool,
    /// Nomor halaman sebelumnya jika ada. / Previous page number if available.
    pub prev_page: Option<usize>,
    /// Nomor halaman berikutnya jika ada. / Next page number if available.
    pub next_page: Option<usize>,
    /// Bernilai `true` jika terdapat lebih dari 1 halaman. / `true` when there is more than 1 page.
    pub show_pagination: bool,
    /// Teks ringkasan ramah pengguna (Bahasa Indonesia). / Human-readable summary text.
    pub info_text: String,
}

impl<T> PaginationView<T> {
    /// Bangun `PaginationView` dari daftar item dan metadata paginasi (aman terhadap `total == 0`,
    /// `per_page == 0`, dan `current_page > last_page`).
    ///
    /// Build a `PaginationView` from items and pagination metadata (safe for zero totals/per_page
    /// and out-of-range page numbers).
    pub fn new(items: Vec<T>, total: usize, per_page: usize, current_page: usize) -> Self {
        let safe_per_page = per_page.max(1);
        let last_page = if total == 0 {
            1
        } else {
            total.div_ceil(safe_per_page)
        };
        let safe_current = current_page.clamp(1, last_page);
        let (from, to, info_text) = if total == 0 {
            (0, 0, "Tidak ada data".to_string())
        } else {
            let start = (safe_current - 1) * safe_per_page + 1;
            let end = (start + items.len().saturating_sub(1)).min(total);
            (
                start,
                end,
                format!("Menampilkan {}-{} dari {} data", start, end, total),
            )
        };
        let has_prev = safe_current > 1;
        let has_next = safe_current < last_page;
        let pages = compute_page_window(safe_current, last_page, 5);

        Self {
            items,
            total,
            per_page: safe_per_page,
            current_page: safe_current,
            last_page,
            from,
            to,
            pages,
            has_prev,
            has_next,
            prev_page: has_prev.then_some(safe_current - 1),
            next_page: has_next.then_some(safe_current + 1),
            show_pagination: last_page > 1,
            info_text,
        }
    }

    /// Konversi langsung dari `pakem_orm::orm::LengthAwarePaginator<T>`.
    ///
    /// Convert directly from `pakem_orm::orm::LengthAwarePaginator<T>`.
    pub fn from_paginator(paginator: pakem_orm::orm::LengthAwarePaginator<T>) -> Self {
        let total = usize::try_from(paginator.total.max(0)).unwrap_or(0);
        Self::new(
            paginator.items,
            total,
            paginator.per_page,
            paginator.current_page,
        )
    }

    /// Ubah ukuran jendela tombol halaman (`pages`), misal `with_window(7)`.
    ///
    /// Adjust the page button sliding window size (default: 5).
    pub fn with_window(mut self, window: usize) -> Self {
        self.pages = compute_page_window(self.current_page, self.last_page, window.max(1));
        self
    }

    /// Ubah `info_text` dengan pesan kustom.
    ///
    /// Override `info_text` with a custom message.
    pub fn with_info_text(mut self, text: impl Into<String>) -> Self {
        self.info_text = text.into();
        self
    }
}

impl<T> From<pakem_orm::orm::LengthAwarePaginator<T>> for PaginationView<T> {
    fn from(paginator: pakem_orm::orm::LengthAwarePaginator<T>) -> Self {
        Self::from_paginator(paginator)
    }
}

fn compute_page_window(current: usize, last: usize, window: usize) -> Vec<usize> {
    if last <= window {
        return (1..=last).collect();
    }
    let half = window / 2;
    let mut start = current.saturating_sub(half).max(1);
    let mut end = start + window - 1;
    if end > last {
        end = last;
        start = end.saturating_sub(window - 1).max(1);
    }
    (start..=end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pakem_orm::orm::LengthAwarePaginator;

    #[test]
    fn handles_empty_and_zero_per_page_safely() {
        let view: PaginationView<String> = PaginationView::new(vec![], 0, 0, 0);
        assert_eq!(view.current_page, 1);
        assert_eq!(view.last_page, 1);
        assert_eq!(view.per_page, 1);
        assert_eq!(view.from, 0);
        assert_eq!(view.to, 0);
        assert!(!view.has_prev);
        assert!(!view.has_next);
        assert!(!view.show_pagination);
        assert_eq!(view.pages, vec![1]);
        assert_eq!(view.info_text, "Tidak ada data");
    }

    #[test]
    fn clamps_out_of_range_current_page() {
        let view = PaginationView::new(vec![1, 2], 12, 10, 99);
        assert_eq!(view.current_page, 2);
        assert_eq!(view.last_page, 2);
        assert_eq!(view.from, 11);
        assert_eq!(view.to, 12);
        assert!(view.has_prev);
        assert!(!view.has_next);
        assert_eq!(view.prev_page, Some(1));
        assert_eq!(view.next_page, None);
        assert!(view.show_pagination);
        assert_eq!(view.info_text, "Menampilkan 11-12 dari 12 data");
    }

    #[test]
    fn converts_from_length_aware_paginator_with_sliding_window() {
        let paginator = LengthAwarePaginator {
            items: vec!["a", "b", "c"],
            total: 100,
            per_page: 10,
            current_page: 6,
            last_page: 10,
        };
        let view = PaginationView::from(paginator).with_window(5);
        assert_eq!(view.pages, vec![4, 5, 6, 7, 8]);
        assert_eq!(view.prev_page, Some(5));
        assert_eq!(view.next_page, Some(7));
        assert_eq!(view.info_text, "Menampilkan 51-53 dari 100 data");
    }
}
