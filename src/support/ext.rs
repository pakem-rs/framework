//! Extension trait ringan (Lapis 1, zero-cost, pure `std`, bebas logika tanggal) untuk tipe primitif di controller Pakem.
//! Lightweight Layer-1, zero-cost, pure-`std`, non-date extension traits for common primitives in Pakem controllers.
//!
//! Catatan / Note:
//! Semua helper tanggal (`date_only`, `try_iso_date`, `to_iso_date`, `to_dmy_date`, `PakemDate`, `PakemDateTime`)
//! dipisahkan ke modul atomic `crate::support::date`.

use std::fmt::Display;

/// Helper ringkas non-tanggal untuk `Option<String>` dan `Option<&str>` tanpa alokasi ulang.
///
/// Concise borrowing non-date helpers for `Option<String>` and `Option<&str>`.
///
/// Catatan / Note:
/// Method meminjam dari `&self`, cocok untuk ekspresi langsung (mis. `view.with(...)`).
/// Jika membutuhkan lifetime `'a` asli dari `Option<&'a str>`, gunakan `opt.map(str::trim).unwrap_or("")`.
pub trait PakemOptionStrExt {
    /// Mengembalikan teks yang sudah di-trim, atau `""` jika kosong / `None`.
    /// Returns the trimmed text, or `""` when empty / `None`.
    fn or_empty(&self) -> &str;

    /// Mengembalikan teks yang sudah di-trim, atau `"-"` jika kosong / `None`.
    /// Returns the trimmed text, or `"-"` when empty / `None`.
    fn or_dash(&self) -> &str;

    /// `true` jika `None` atau isinya hanya spasi / kosong.
    /// Returns `true` when `None`, empty, or whitespace-only.
    fn is_blank(&self) -> bool;

    /// Mengubah `None` atau teks kosong/spasi menjadi `None`; selain itu `Some(trimmed)`.
    /// Returns `Some(trimmed)` when non-blank, otherwise `None`.
    fn filter_not_blank(&self) -> Option<&str>;
}

impl PakemOptionStrExt for Option<String> {
    #[inline]
    fn or_empty(&self) -> &str {
        self.as_deref().map(str::trim).unwrap_or("")
    }

    #[inline]
    fn or_dash(&self) -> &str {
        let s = self.or_empty();
        if s.is_empty() { "-" } else { s }
    }

    #[inline]
    fn is_blank(&self) -> bool {
        self.or_empty().is_empty()
    }

    #[inline]
    fn filter_not_blank(&self) -> Option<&str> {
        let s = self.or_empty();
        if s.is_empty() { None } else { Some(s) }
    }
}

impl PakemOptionStrExt for Option<&str> {
    #[inline]
    fn or_empty(&self) -> &str {
        self.map(str::trim).unwrap_or("")
    }

    #[inline]
    fn or_dash(&self) -> &str {
        let s = self.or_empty();
        if s.is_empty() { "-" } else { s }
    }

    #[inline]
    fn is_blank(&self) -> bool {
        self.or_empty().is_empty()
    }

    #[inline]
    fn filter_not_blank(&self) -> Option<&str> {
        let s = self.or_empty();
        if s.is_empty() { None } else { Some(s) }
    }
}

/// Helper string non-tanggal (diimplementasikan `for str` agar mendukung `&str`, `String`, `Cow<str>`).
///
/// Non-date string helpers implemented `for str` so `&str`, `String`, and `Cow<str>` all work via deref coercion.
pub trait PakemStrExt {
    /// `true` jika teks kosong atau hanya berisi spasi.
    /// Returns `true` if empty or whitespace-only.
    fn is_blank(&self) -> bool;

    /// Mengubah `""` / spasi menjadi `None` (berguna sebelum *insert* kolom DB *nullable*).
    /// Converts empty/whitespace-only text to `None` (handy for nullable DB columns).
    fn none_if_blank(&self) -> Option<&str>;

    /// Merapikan spasi ganda, tab, dan newline menjadi satu spasi + trim.
    /// Collapses consecutive whitespace into single spaces and trims ends.
    fn collapse_ws(&self) -> String;

    /// Memotong string maksimal `max` karakter Unicode secara aman (tanpa memecah UTF-8).
    /// Truncates safely to at most `max` Unicode scalar values without splitting UTF-8.
    ///
    /// Catatan MSSQL / MSSQL note:
    /// Untuk kolom `VARCHAR(N)` non-UTF8 yang menghitung **byte**, kode ASCII aman 1:1.
    fn truncate_chars(&self, max: usize) -> &str;

    /// Memotong teks tampilan UI (setelah di-trim) maksimal `max` karakter sumber lalu menambah `ellipsis`.
    /// Truncates UI display text (trimmed) to at most `max` characters before appending `ellipsis`.
    fn limit_ellipsis(&self, max: usize, ellipsis: &str) -> String;

    /// Mengambil hanya digit ASCII (`0-9`) dari string (NPWP, HP, input rupiah) tanpa regex.
    /// Extracts ASCII digits (`0-9`) only without regex overhead.
    fn only_digits(&self) -> String;
}

impl PakemStrExt for str {
    #[inline]
    fn is_blank(&self) -> bool {
        self.trim().is_empty()
    }

    #[inline]
    fn none_if_blank(&self) -> Option<&str> {
        let s = self.trim();
        if s.is_empty() { None } else { Some(s) }
    }

    fn collapse_ws(&self) -> String {
        let mut out = String::with_capacity(self.len());
        for (i, word) in self.split_whitespace().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(word);
        }
        out
    }

    #[inline]
    fn truncate_chars(&self, max: usize) -> &str {
        if max == 0 {
            return "";
        }
        match self.char_indices().nth(max) {
            Some((idx, _)) => &self[..idx],
            None => self,
        }
    }

    fn limit_ellipsis(&self, max: usize, ellipsis: &str) -> String {
        if max == 0 {
            return String::new();
        }
        let s = self.trim();
        match s.char_indices().nth(max) {
            Some((idx, _)) => {
                let mut out = String::with_capacity(idx + ellipsis.len());
                out.push_str(&s[..idx]);
                out.push_str(ellipsis);
                out
            }
            None => s.to_string(),
        }
    }

    #[inline]
    fn only_digits(&self) -> String {
        self.chars().filter(char::is_ascii_digit).collect()
    }
}

pub use super::number::{PakemF64Ext, PakemOptionF64Ext};

/// Helper `Result<T, E>` agar error dicatat ke log sebelum kembali ke nilai *fallback*.
///
/// `Result<T, E>` helper that logs errors before returning a fallback value.
pub trait PakemResultExt<T, E> {
    /// Mencatat error ke log dengan konteks `context`, lalu mengembalikan `fallback`.
    /// Logs the error with `context`, then returns `fallback`.
    fn unwrap_or_log(self, fallback: T, context: &str) -> T
    where
        E: Display;
}

impl<T, E> PakemResultExt<T, E> for Result<T, E> {
    #[inline]
    fn unwrap_or_log(self, fallback: T, context: &str) -> T
    where
        E: Display,
    {
        match self {
            Ok(v) => v,
            Err(err) => {
                tracing::warn!("[pakem] {context}: {err}");
                fallback
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PakemOptionStrExt, PakemResultExt, PakemStrExt};

    #[test]
    fn option_str_helpers_handle_none_blank_and_trimmed() {
        let none: Option<String> = None;
        let blank = Some("   \t\n ".to_string());
        let filled = Some("  RSUD Kraton  ".to_string());

        assert_eq!(none.or_empty(), "");
        assert_eq!(blank.or_empty(), "");
        assert_eq!(filled.or_empty(), "RSUD Kraton");

        assert_eq!(none.or_dash(), "-");
        assert_eq!(blank.or_dash(), "-");
        assert_eq!(filled.or_dash(), "RSUD Kraton");

        assert!(none.is_blank());
        assert!(blank.is_blank());
        assert!(!filled.is_blank());

        assert_eq!(none.filter_not_blank(), None);
        assert_eq!(blank.filter_not_blank(), None);
        assert_eq!(filled.filter_not_blank(), Some("RSUD Kraton"));

        let opt_ref: Option<&str> = Some("  Pekalongan ");
        assert_eq!(opt_ref.or_empty(), "Pekalongan");
        assert_eq!(opt_ref.filter_not_blank(), Some("Pekalongan"));
    }

    #[test]
    fn str_helpers_handle_utf8_whitespace_and_digits() {
        assert!(PakemStrExt::is_blank(" \t\r\n "));
        assert!(!PakemStrExt::is_blank(" a "));
        assert_eq!("  ".none_if_blank(), None);
        assert_eq!(" ok ".none_if_blank(), Some("ok"));

        assert_eq!("  Satu   dua\t\ntiga  ".collapse_ws(), "Satu dua tiga");

        let utf8 = "Obat — Pekalongan 🏥";
        assert_eq!(utf8.truncate_chars(0), "");
        assert_eq!(utf8.truncate_chars(6), "Obat —");
        assert_eq!(utf8.truncate_chars(99), utf8);

        assert_eq!("  abcdef ".limit_ellipsis(0, "..."), "");
        assert_eq!("  abcdef ".limit_ellipsis(3, "..."), "abc...");
        assert_eq!("  abc ".limit_ellipsis(5, "..."), "abc");

        assert_eq!("01.234.567.8-901.000".only_digits(), "012345678901000");
        assert_eq!("Rp 15.750.000,-".only_digits(), "15750000");
    }

    #[test]
    fn result_helpers_log_and_return_fallback() {
        let ok_res: Result<i32, &str> = Ok(42);
        let err_res: Result<i32, &str> = Err("db timeout");
        assert_eq!(ok_res.unwrap_or_log(0, "test_ok"), 42);
        assert_eq!(err_res.unwrap_or_log(99, "test_err"), 99);
    }
}
