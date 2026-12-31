//! Modul atomic tanggal & waktu pure-`std` Pakem (kalender Gregorian + offset tetap WIB/WITA/WIT).
//! Pakem's zero-dependency pure-`std` date & datetime module (Gregorian calendar + fixed WIB/WITA/WIT offsets).
//!
//! Catatan batas / Scope note:
//! - Tidak menangani DST / IANA timezone database global (gunakan `jiff` atau `chrono-tz` bila dibutuhkan).
//! - Jangan dipakai untuk mengukur durasi/timeout (gunakan `std::time::Instant`).
//! - Jika proyek memakai driver DB yang mewajibkan `chrono`, aktifkan adapter opsional `#[cfg(feature = "chrono")]`.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// Offset UTC (`+00:00`) dalam detik. / UTC offset (`+00:00`) in seconds.
pub const OFFSET_UTC: i32 = 0;
/// Offset Waktu Indonesia Barat / WIB (`+07:00`). / Western Indonesian Time (`+07:00`).
pub const OFFSET_WIB: i32 = 7 * 3600;
/// Offset Waktu Indonesia Tengah / WITA (`+08:00`). / Central Indonesian Time (`+08:00`).
pub const OFFSET_WITA: i32 = 8 * 3600;
/// Offset Waktu Indonesia Timur / WIT (`+09:00`). / Eastern Indonesian Time (`+09:00`).
pub const OFFSET_WIT: i32 = 9 * 3600;

const SECS_PER_DAY: i64 = 86_400;
const MAX_OFFSET_SECS: i32 = 23 * 3600 + 59 * 60;

/// Tanggal kalender Gregorian (`0001-01-01` .. `9999-12-31`) berbasis aritmetika integer Howard Hinnant.
///
/// Proleptic Gregorian calendar date (`0001-01-01` .. `9999-12-31`) backed by Howard Hinnant integer math.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PakemDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl PakemDate {
    /// Tanggal minimum yang didukung (`0001-01-01`). / Minimum supported date.
    pub const MIN: Self = Self {
        year: 1,
        month: 1,
        day: 1,
    };
    /// Tanggal maksimum yang didukung (`9999-12-31`). / Maximum supported date.
    pub const MAX: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };

    /// Membuat `PakemDate` tervalidasi; mengembalikan `None` jika tahun di luar `1..=9999` atau tanggal tidak valid.
    /// Constructs a validated `PakemDate`, returning `None` for out-of-range or invalid calendar dates.
    #[inline]
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if year < 1 || year > 9999 || month < 1 || month > 12 || day < 1 {
            return None;
        }
        if day > Self::days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// `true` jika `year` merupakan tahun kabisat Gregorian. / Returns `true` for Gregorian leap years.
    #[inline]
    pub const fn is_leap_year(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
    }

    /// Jumlah hari pada `(year, month)` (`0` bila `month` di luar `1..=12`).
    /// Number of days in `(year, month)` (`0` if `month` is outside `1..=12`).
    #[inline]
    pub const fn days_in_month(year: i32, month: u8) -> u8 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if Self::is_leap_year(year) => 29,
            2 => 28,
            _ => 0,
        }
    }

    /// Jumlah hari sejak `1970-01-01` (Howard Hinnant `days_from_civil`, $O(1)$).
    /// Days since Unix epoch `1970-01-01` (Howard Hinnant `days_from_civil`, $O(1)$).
    #[inline]
    pub const fn to_epoch_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let m = self.month as i64;
        let d = self.day as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Kebalikan `to_epoch_days` (Howard Hinnant `civil_from_days`, aman terhadap overflow ekstrem).
    /// Inverse of `to_epoch_days` (Howard Hinnant `civil_from_days`, overflow-safe).
    #[inline]
    pub const fn from_epoch_days(days: i64) -> Option<Self> {
        let z = match days.checked_add(719_468) {
            Some(v) => v,
            None => return None,
        };
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = match era.checked_mul(400) {
            Some(base) => match base.checked_add(yoe) {
                Some(v) => v,
                None => return None,
            },
            None => return None,
        };
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = y + if m <= 2 { 1 } else { 0 };
        if year < 1 || year > 9999 {
            return None;
        }
        Some(Self {
            year: year as i32,
            month: m as u8,
            day: d as u8,
        })
    }

    /// Tanggal dari timestamp Unix (detik) dengan offset tetap.
    /// Date from Unix timestamp (seconds) using a fixed offset.
    #[inline]
    pub fn from_unix_secs(unix_secs: i64, offset_secs: i32) -> Option<Self> {
        if offset_secs.abs() > MAX_OFFSET_SECS {
            return None;
        }
        let local = unix_secs.checked_add(offset_secs as i64)?;
        Self::from_epoch_days(local.div_euclid(SECS_PER_DAY))
    }

    /// Tanggal hari ini berdasarkan offset tetap (`OFFSET_WIB`, `OFFSET_WITA`, `OFFSET_WIT`, `OFFSET_UTC`).
    /// Current date using a fixed offset.
    #[inline]
    pub fn today_with_offset(offset_secs: i32) -> Self {
        Self::from_unix_secs(system_now_unix_secs(), offset_secs).unwrap_or(Self::MIN)
    }

    /// Tanggal hari ini di UTC (`+00:00`). / Today in UTC.
    #[inline]
    pub fn today_utc() -> Self {
        Self::today_with_offset(OFFSET_UTC)
    }

    /// Tanggal hari ini di WIB (`+07:00`). / Today in WIB (`+07:00`).
    #[inline]
    pub fn today_wib() -> Self {
        Self::today_with_offset(OFFSET_WIB)
    }

    /// Tanggal hari ini di WITA (`+08:00`). / Today in WITA (`+08:00`).
    #[inline]
    pub fn today_wita() -> Self {
        Self::today_with_offset(OFFSET_WITA)
    }

    /// Tanggal hari ini di WIT (`+09:00`). / Today in WIT (`+09:00`).
    #[inline]
    pub fn today_wit() -> Self {
        Self::today_with_offset(OFFSET_WIT)
    }

    /// Parse ISO (`YYYY-MM-DD[...]`) atau Indonesia (`DD/MM/YYYY` / `DD-MM-YYYY`, pemisah wajib konsisten).
    /// Tidak menebak format AS (`MM/DD/YYYY`). Mengembalikan `None` untuk placeholder (`"-"`, `"null"`) atau tanggal tidak valid.
    ///
    /// Parses ISO (`YYYY-MM-DD[...]`) or Indonesian (`DD/MM/YYYY` / `DD-MM-YYYY`, consistent separator only).
    /// Never guesses US `MM/DD/YYYY`. Returns `None` for placeholders or invalid calendar dates.
    pub fn parse(input: &str) -> Option<Self> {
        let s = input.trim().split(['T', 't', ' ']).next().unwrap_or("");
        if s.len() != 10 || !s.is_ascii() {
            return None;
        }
        let b = s.as_bytes();
        // Format ISO: YYYY-MM-DD
        if b[4] == b'-' && b[7] == b'-' {
            let y = parse_digits(&s[0..4])? as i32;
            let m = parse_digits(&s[5..7])? as u8;
            let d = parse_digits(&s[8..10])? as u8;
            return Self::new(y, m, d);
        }
        // Format Indonesia: DD-MM-YYYY atau DD/MM/YYYY
        let sep = b[2];
        if (sep == b'-' || sep == b'/') && b[5] == sep {
            let d = parse_digits(&s[0..2])? as u8;
            let m = parse_digits(&s[3..5])? as u8;
            let y = parse_digits(&s[6..10])? as i32;
            return Self::new(y, m, d);
        }
        None
    }

    /// Menambah `days` hari (checked, mengembalikan `None` jika keluar rentang `0001-01-01`..`9999-12-31`).
    /// Adds `days` days, returning `None` if the result leaves `0001-01-01`..`9999-12-31`.
    #[inline]
    pub const fn checked_add_days(self, days: i64) -> Option<Self> {
        match self.to_epoch_days().checked_add(days) {
            Some(target) => Self::from_epoch_days(target),
            None => None,
        }
    }

    /// Menambah `days` hari (saturating di `MIN`/`MAX`, bebas panic).
    /// Adds `days` days, saturating at `MIN`/`MAX` without panicking.
    #[inline]
    pub const fn add_days(self, days: i64) -> Self {
        match self.checked_add_days(days) {
            Some(d) => d,
            None if days > 0 => Self::MAX,
            None => Self::MIN,
        }
    }

    /// Mengurangi `days` hari (saturating di `MIN`/`MAX`, bebas panic).
    /// Subtracts `days` days, saturating at `MIN`/`MAX` without panicking.
    #[inline]
    pub const fn sub_days(self, days: i64) -> Self {
        let target = self.to_epoch_days().saturating_sub(days);
        match Self::from_epoch_days(target) {
            Some(d) => d,
            None if days >= 0 => Self::MIN,
            None => Self::MAX,
        }
    }

    /// Selisih hari bertanda (`self - other`), mis. `2027-01-01.diff_days(2026-12-29) == 3`.
    /// Signed day difference (`self - other`).
    #[inline]
    pub const fn diff_days(self, other: Self) -> i64 {
        self.to_epoch_days() - other.to_epoch_days()
    }

    /// Menambah `months` bulan dengan *clamp* akhir bulan (mis. `31/01/2026 + 1 bln -> 28/02/2026`).
    /// Adds `months` months, clamping day to the target month's last day.
    #[inline]
    pub const fn checked_add_months(self, months: i32) -> Option<Self> {
        let total = (self.year as i64) * 12 + (self.month as i64 - 1) + (months as i64);
        let new_year = total.div_euclid(12);
        let new_month = total.rem_euclid(12) as u8 + 1;
        if new_year < 1 || new_year > 9999 {
            return None;
        }
        let max_day = Self::days_in_month(new_year as i32, new_month);
        let new_day = if self.day > max_day { max_day } else { self.day };
        Some(Self {
            year: new_year as i32,
            month: new_month,
            day: new_day,
        })
    }

    /// Menambah `months` bulan (saturating di `MIN`/`MAX`). / Adds `months` months (saturating).
    #[inline]
    pub const fn add_months(self, months: i32) -> Self {
        match self.checked_add_months(months) {
            Some(d) => d,
            None if months > 0 => Self::MAX,
            None => Self::MIN,
        }
    }

    /// Mengurangi `months` bulan (saturating di `MIN`/`MAX`). / Subtracts `months` months (saturating).
    #[inline]
    pub const fn sub_months(self, months: i32) -> Self {
        let total = (self.year as i64) * 12 + (self.month as i64 - 1) - (months as i64);
        let new_year = total.div_euclid(12);
        let new_month = total.rem_euclid(12) as u8 + 1;
        if new_year < 1 {
            return Self::MIN;
        }
        if new_year > 9999 {
            return Self::MAX;
        }
        let max_day = Self::days_in_month(new_year as i32, new_month);
        let new_day = if self.day > max_day { max_day } else { self.day };
        Self {
            year: new_year as i32,
            month: new_month,
            day: new_day,
        }
    }

    /// Hari pertama pada bulan yang sama. / First day of the same month.
    #[inline]
    pub const fn start_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }

    /// Hari terakhir pada bulan yang sama. / Last day of the same month.
    #[inline]
    pub const fn end_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: Self::days_in_month(self.year, self.month),
        }
    }

    /// Hari dalam minggu ISO 8601 (`1` = Senin .. `7` = Minggu).
    /// ISO 8601 weekday (`1` = Monday .. `7` = Sunday).
    #[inline]
    pub const fn weekday(self) -> u8 {
        ((self.to_epoch_days() + 3).rem_euclid(7) + 1) as u8
    }

    /// Menghitung usia penuh (tahun) pada tanggal `at` (`None` jika `self` > `at`).
    /// Calculates completed age in years on date `at` (`None` if birth date is after `at`).
    #[inline]
    pub const fn age_years_at(self, at: Self) -> Option<u32> {
        if at.year < self.year
            || (at.year == self.year
                && (at.month < self.month || (at.month == self.month && at.day < self.day)))
        {
            return None;
        }
        let mut years = at.year - self.year;
        if at.month < self.month || (at.month == self.month && at.day < self.day) {
            years -= 1;
        }
        Some(years as u32)
    }

    /// Format ISO `YYYY-MM-DD`. / Formats as ISO `YYYY-MM-DD`.
    #[inline]
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Format tampilan Indonesia `DD/MM/YYYY`. / Formats as Indonesian `DD/MM/YYYY`.
    #[inline]
    pub fn to_dmy(self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year)
    }

    /// Format Indonesia dengan tanda hubung `DD-MM-YYYY`. / Formats as `DD-MM-YYYY`.
    #[inline]
    pub fn to_dmy_dash(self) -> String {
        format!("{:02}-{:02}-{:04}", self.day, self.month, self.year)
    }
}

impl fmt::Display for PakemDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Tanggal + jam dengan offset UTC tetap (detik), cocok untuk stempel waktu WIB/WITA/WIT tanpa DST.
///
/// Date + time with a fixed UTC offset in seconds (suited for WIB/WITA/WIT timestamps without DST).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PakemDateTime {
    pub date: PakemDate,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub offset_secs: i32,
}

impl PakemDateTime {
    /// Membuat `PakemDateTime` tervalidasi. / Constructs a validated `PakemDateTime`.
    #[inline]
    pub const fn new(
        date: PakemDate,
        hour: u8,
        minute: u8,
        second: u8,
        offset_secs: i32,
    ) -> Option<Self> {
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        if offset_secs < -MAX_OFFSET_SECS || offset_secs > MAX_OFFSET_SECS {
            return None;
        }
        Some(Self {
            date,
            hour,
            minute,
            second,
            offset_secs,
        })
    }

    /// Mengubah timestamp Unix (detik) ke `PakemDateTime` pada `offset_secs` tertentu (aman pre-1970).
    /// Converts a Unix timestamp (seconds) into `PakemDateTime` at `offset_secs` (pre-1970 safe).
    #[inline]
    pub const fn from_unix_secs(unix_secs: i64, offset_secs: i32) -> Option<Self> {
        if offset_secs < -MAX_OFFSET_SECS || offset_secs > MAX_OFFSET_SECS {
            return None;
        }
        let local = match unix_secs.checked_add(offset_secs as i64) {
            Some(v) => v,
            None => return None,
        };
        let days = local.div_euclid(SECS_PER_DAY);
        let sod = local.rem_euclid(SECS_PER_DAY);
        let date = match PakemDate::from_epoch_days(days) {
            Some(d) => d,
            None => return None,
        };
        Some(Self {
            date,
            hour: (sod / 3600) as u8,
            minute: ((sod % 3600) / 60) as u8,
            second: (sod % 60) as u8,
            offset_secs,
        })
    }

    /// Mengembalikan timestamp Unix (detik UTC). / Returns the UTC Unix timestamp in seconds.
    #[inline]
    pub const fn to_unix_secs(self) -> i64 {
        let local_secs = self.date.to_epoch_days() * SECS_PER_DAY
            + (self.hour as i64) * 3600
            + (self.minute as i64) * 60
            + (self.second as i64);
        local_secs - self.offset_secs as i64
    }

    /// Mengonversi ke offset tetap lain (mis. UTC -> WIB / WITA / WIT).
    /// Converts this instant to another fixed UTC offset.
    #[inline]
    pub const fn to_offset(self, new_offset_secs: i32) -> Option<Self> {
        Self::from_unix_secs(self.to_unix_secs(), new_offset_secs)
    }

    /// Waktu sekarang berdasarkan offset tetap. / Current timestamp at a fixed offset.
    #[inline]
    pub fn now_with_offset(offset_secs: i32) -> Self {
        Self::from_unix_secs(system_now_unix_secs(), offset_secs).unwrap_or(Self {
            date: PakemDate::MIN,
            hour: 0,
            minute: 0,
            second: 0,
            offset_secs: OFFSET_UTC,
        })
    }

    /// Waktu sekarang UTC (`+00:00`). / Current UTC time.
    #[inline]
    pub fn now_utc() -> Self {
        Self::now_with_offset(OFFSET_UTC)
    }

    /// Waktu sekarang WIB (`+07:00`). / Current WIB time (`+07:00`).
    #[inline]
    pub fn now_wib() -> Self {
        Self::now_with_offset(OFFSET_WIB)
    }

    /// Waktu sekarang WITA (`+08:00`). / Current WITA time (`+08:00`).
    #[inline]
    pub fn now_wita() -> Self {
        Self::now_with_offset(OFFSET_WITA)
    }

    /// Waktu sekarang WIT (`+09:00`). / Current WIT time (`+09:00`).
    #[inline]
    pub fn now_wit() -> Self {
        Self::now_with_offset(OFFSET_WIT)
    }

    /// Mengambil komponen tanggal saja. / Extracts the `PakemDate` component.
    #[inline]
    pub const fn date(self) -> PakemDate {
        self.date
    }

    /// Parse `YYYY-MM-DD[T|t| ]HH:MM[:SS][.frac][Z|±HH:MM|±HHMM]`.
    /// Bila string tidak menyertakan offset, `default_offset_secs` yang dipakai.
    ///
    /// Parses `YYYY-MM-DD[T|t| ]HH:MM[:SS][.frac][Z|±HH:MM|±HHMM]`, using `default_offset_secs` when naive.
    pub fn parse_with_default_offset(input: &str, default_offset_secs: i32) -> Option<Self> {
        let s = input.trim();
        if s.len() < 16 || !s.is_ascii() {
            return None;
        }
        let date = PakemDate::parse(&s[0..10])?;
        let sep = s.as_bytes()[10];
        if !matches!(sep, b'T' | b't' | b' ') {
            return None;
        }
        let time_part = &s[11..];
        if time_part.len() < 5 || time_part.as_bytes()[2] != b':' {
            return None;
        }
        let hour = parse_digits(&time_part[0..2])? as u8;
        let minute = parse_digits(&time_part[3..5])? as u8;
        let mut rest = &time_part[5..];
        let mut second = 0u8;
        if rest.starts_with(':') {
            if rest.len() < 3 {
                return None;
            }
            second = parse_digits(&rest[1..3])? as u8;
            rest = &rest[3..];
        }
        if rest.starts_with('.') {
            let after_dot = &rest[1..];
            let digits_len = after_dot
                .bytes()
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits_len == 0 {
                return None;
            }
            rest = &after_dot[digits_len..];
        }
        let offset_secs = if rest.is_empty() {
            default_offset_secs
        } else {
            parse_offset(rest)?
        };
        Self::new(date, hour, minute, second, offset_secs)
    }

    /// Format ISO tanpa offset (`YYYY-MM-DDTHH:MM:SS`).
    #[inline]
    pub fn to_iso(self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second
        )
    }

    /// Format ISO 8601 dengan offset (`...Z` atau `...+07:00`).
    #[inline]
    pub fn to_iso_offset(self) -> String {
        if self.offset_secs == 0 {
            return format!("{}Z", self.to_iso());
        }
        let sign = if self.offset_secs >= 0 { '+' } else { '-' };
        let abs = self.offset_secs.unsigned_abs();
        let oh = abs / 3600;
        let om = (abs % 3600) / 60;
        format!("{}{sign}{oh:02}:{om:02}", self.to_iso())
    }

    /// Format SQL umum (`YYYY-MM-DD HH:MM:SS`).
    #[inline]
    pub fn to_sql(self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second
        )
    }

    /// Format Indonesia ringkas (`DD/MM/YYYY HH:MM`).
    #[inline]
    pub fn to_dmy_hm(self) -> String {
        format!(
            "{:02}/{:02}/{:04} {:02}:{:02}",
            self.date.day, self.date.month, self.date.year, self.hour, self.minute
        )
    }

    /// Menambah `secs` detik pada timestamp ini (tetap pada offset yang sama).
    /// Adds `secs` seconds while keeping the same UTC offset.
    #[inline]
    pub const fn add_secs(self, secs: i64) -> Self {
        match Self::from_unix_secs(self.to_unix_secs().saturating_add(secs), self.offset_secs) {
            Some(dt) => dt,
            None => self,
        }
    }

    /// Mengurangi `secs` detik pada timestamp ini.
    /// Subtracts `secs` seconds while keeping the same UTC offset.
    #[inline]
    pub const fn sub_secs(self, secs: i64) -> Self {
        self.add_secs(secs.saturating_neg())
    }

    /// Menambah `minutes` menit pada timestamp ini.
    /// Adds `minutes` minutes while keeping the same UTC offset.
    #[inline]
    pub const fn add_minutes(self, minutes: i64) -> Self {
        self.add_secs(minutes.saturating_mul(60))
    }

    /// Mengurangi `minutes` menit pada timestamp ini.
    /// Subtracts `minutes` minutes while keeping the same UTC offset.
    #[inline]
    pub const fn sub_minutes(self, minutes: i64) -> Self {
        self.sub_secs(minutes.saturating_mul(60))
    }

    /// Menambah `hours` jam pada timestamp ini.
    /// Adds `hours` hours while keeping the same UTC offset.
    #[inline]
    pub const fn add_hours(self, hours: i64) -> Self {
        self.add_secs(hours.saturating_mul(3600))
    }

    /// Mengurangi `hours` jam pada timestamp ini.
    /// Subtracts `hours` hours while keeping the same UTC offset.
    #[inline]
    pub const fn sub_hours(self, hours: i64) -> Self {
        self.sub_secs(hours.saturating_mul(3600))
    }

    /// Menambah `days` hari pada timestamp ini.
    /// Adds `days` days while keeping the same UTC offset.
    #[inline]
    pub const fn add_days(self, days: i64) -> Self {
        self.add_secs(days.saturating_mul(SECS_PER_DAY))
    }

    /// Mengurangi `days` hari pada timestamp ini.
    /// Subtracts `days` days while keeping the same UTC offset.
    #[inline]
    pub const fn sub_days(self, days: i64) -> Self {
        self.sub_secs(days.saturating_mul(SECS_PER_DAY))
    }

    /// Selisih detik (`self - other`). / Signed difference in seconds (`self - other`).
    #[inline]
    pub const fn diff_secs(self, other: Self) -> i64 {
        self.to_unix_secs().saturating_sub(other.to_unix_secs())
    }

    /// Format Indonesia lengkap (`DD/MM/YYYY HH:MM:SS`).
    #[inline]
    pub fn to_dmy_hms(self) -> String {
        format!(
            "{:02}/{:02}/{:04} {:02}:{:02}:{:02}",
            self.date.day,
            self.date.month,
            self.date.year,
            self.hour,
            self.minute,
            self.second
        )
    }
}

impl fmt::Display for PakemDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_iso_offset())
    }
}

/// Helper tanggal untuk `Option<String>` dan `Option<&str>` (dipindah bersih dari `ext.rs`).
///
/// Date string helper trait for `Option<String>` and `Option<&str>` (moved cleanly out of `ext.rs`).
pub trait PakemOptionDateStrExt {
    /// Mengambil bagian tanggal sebelum `'T'`, `'t'`, atau spasi (mis. `YYYY-MM-DD`).
    /// Returns the date prefix before `'T'`, `'t'`, or space (e.g. `YYYY-MM-DD`).
    fn date_only(&self) -> &str;
}

impl PakemOptionDateStrExt for Option<String> {
    #[inline]
    fn date_only(&self) -> &str {
        self.as_deref()
            .map(str::trim)
            .unwrap_or("")
            .split(['T', 't', ' '])
            .next()
            .unwrap_or("")
    }
}

impl PakemOptionDateStrExt for Option<&str> {
    #[inline]
    fn date_only(&self) -> &str {
        self.map(str::trim)
            .unwrap_or("")
            .split(['T', 't', ' '])
            .next()
            .unwrap_or("")
    }
}

/// Helper string tanggal (`for str`) yang mendukung `&str`, `String`, dan `Cow<str>`.
///
/// Date string extension trait implemented `for str`.
pub trait PakemDateStrExt {
    /// Mengambil bagian tanggal sebelum `'T'`, `'t'`, atau spasi.
    /// Returns the date prefix before `'T'`, `'t'`, or space.
    fn date_only(&self) -> &str;

    /// Mem-parse teks tanggal Indonesia (`DD/MM/YYYY` / `DD-MM-YYYY`) atau ISO ke `PakemDate`.
    /// Parses Indonesian or ISO date text into `PakemDate`.
    fn parse_pakem_date(&self) -> Option<PakemDate>;

    /// Mem-parse tanggal ke string ISO `YYYY-MM-DD` (pakai untuk **simpan DB**).
    /// Mengembalikan `None` bila kosong, `"-"`, `"null"`, atau tidak valid secara kalender.
    ///
    /// Parses a date into ISO `YYYY-MM-DD` (recommended for **DB writes**).
    fn try_iso_date(&self) -> Option<String>;

    /// Mengonversi tanggal ke ISO `YYYY-MM-DD` untuk **filter query**, atau teks awal ter-trim jika tidak valid.
    /// Converts to ISO `YYYY-MM-DD` for query filters, falling back to trimmed input.
    fn to_iso_date(&self) -> String;

    /// Mengonversi tanggal valid (ISO atau `DD-MM-YYYY`) ke tampilan Indonesia `DD/MM/YYYY`.
    /// Converts a valid date string to Indonesian display format `DD/MM/YYYY`.
    fn to_dmy_date(&self) -> String;
}

impl PakemDateStrExt for str {
    #[inline]
    fn date_only(&self) -> &str {
        self.trim().split(['T', 't', ' ']).next().unwrap_or("")
    }

    #[inline]
    fn parse_pakem_date(&self) -> Option<PakemDate> {
        PakemDate::parse(self)
    }

    #[inline]
    fn try_iso_date(&self) -> Option<String> {
        PakemDate::parse(self).map(PakemDate::to_iso)
    }

    #[inline]
    fn to_iso_date(&self) -> String {
        self.try_iso_date()
            .unwrap_or_else(|| self.trim().to_string())
    }

    #[inline]
    fn to_dmy_date(&self) -> String {
        match PakemDate::parse(self) {
            Some(d) => d.to_dmy(),
            None => self.date_only().to_string(),
        }
    }
}

#[inline]
fn system_now_unix_secs() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs().min(i64::MAX as u64) as i64,
        Err(e) => {
            let dur = e.duration();
            let secs = dur.as_secs().min(i64::MAX as u64) as i64;
            if dur.subsec_nanos() > 0 {
                -(secs.saturating_add(1))
            } else {
                -secs
            }
        }
    }
}

#[inline]
fn parse_digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

fn parse_offset(s: &str) -> Option<i32> {
    if s == "Z" || s == "z" {
        return Some(0);
    }
    let b = s.as_bytes();
    let sign: i32 = match b.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let tail = &s[1..];
    let (h_str, m_str) = if tail.len() == 5 && tail.as_bytes()[2] == b':' {
        (&tail[0..2], &tail[3..5])
    } else if tail.len() == 4 {
        (&tail[0..2], &tail[2..4])
    } else {
        return None;
    };
    let h = parse_digits(h_str)? as i32;
    let m = parse_digits(m_str)? as i32;
    if h > 23 || m > 59 {
        return None;
    }
    Some(sign * (h * 3600 + m * 60))
}

#[cfg(test)]
mod tests {
    use super::{
        OFFSET_UTC, OFFSET_WIB, OFFSET_WIT, OFFSET_WITA, PakemDate, PakemDateStrExt,
        PakemDateTime, PakemOptionDateStrExt,
    };

    #[test]
    fn leap_years_and_month_clamping() {
        assert!(!PakemDate::is_leap_year(1900));
        assert!(PakemDate::is_leap_year(2000));
        assert!(PakemDate::is_leap_year(2024));
        assert!(!PakemDate::is_leap_year(2026));

        assert!(PakemDate::new(2026, 2, 29).is_none());
        assert!(PakemDate::new(2024, 2, 29).is_some());
        assert!(PakemDate::new(0, 1, 1).is_none());

        let jan31 = PakemDate::new(2026, 1, 31).unwrap();
        assert_eq!(jan31.add_months(1), PakemDate::new(2026, 2, 28).unwrap());
        let leap_jan31 = PakemDate::new(2024, 1, 31).unwrap();
        assert_eq!(
            leap_jan31.add_months(1),
            PakemDate::new(2024, 2, 29).unwrap()
        );
    }

    #[test]
    fn epoch_days_and_pre1970_negative_timestamps() {
        let epoch = PakemDate::new(1970, 1, 1).unwrap();
        assert_eq!(epoch.to_epoch_days(), 0);
        assert_eq!(PakemDate::from_epoch_days(0), Some(epoch));

        let pre = PakemDateTime::from_unix_secs(-1, OFFSET_UTC).unwrap();
        assert_eq!(pre.date, PakemDate::new(1969, 12, 31).unwrap());
        assert_eq!((pre.hour, pre.minute, pre.second), (23, 59, 59));
        assert_eq!(pre.to_unix_secs(), -1);

        let wib = pre.to_offset(OFFSET_WIB).unwrap();
        assert_eq!(wib.date, PakemDate::new(1970, 1, 1).unwrap());
        assert_eq!((wib.hour, wib.minute, wib.second), (6, 59, 59));

        let wit = wib.to_offset(OFFSET_WIT).unwrap();
        assert_eq!((wit.hour, wit.minute, wit.second), (8, 59, 59));

        let wita = wib.to_offset(OFFSET_WITA).unwrap();
        assert_eq!((wita.hour, wita.minute, wita.second), (7, 59, 59));
    }

    #[test]
    fn parse_formats_and_extension_traits() {
        assert_eq!(
            PakemDate::parse("29/12/2026"),
            PakemDate::new(2026, 12, 29)
        );
        assert_eq!(
            PakemDate::parse("29-12-2026"),
            PakemDate::new(2026, 12, 29)
        );
        assert!(PakemDate::parse("29/12-2026").is_none());
        assert!(PakemDate::parse("-").is_none());

        let opt = Some("2026-12-29T10:15:30+07:00".to_string());
        assert_eq!(opt.date_only(), "2026-12-29");
        assert_eq!("29/12/2026".try_iso_date(), Some("2026-12-29".to_string()));
        assert_eq!("invalid".try_iso_date(), None);
        assert_eq!("29-12-2026".to_dmy_date(), "29/12/2026");

        let dt = PakemDateTime::parse_with_default_offset("2026-12-29 14:30:05.123+07:00", OFFSET_UTC)
            .unwrap();
        assert_eq!(dt.to_dmy_hms(), "29/12/2026 14:30:05");
        assert_eq!(dt.to_iso_offset(), "2026-12-29T14:30:05+07:00");

        let birth = PakemDate::new(2000, 12, 30).unwrap();
        assert_eq!(
            birth.age_years_at(PakemDate::new(2026, 12, 29).unwrap()),
            Some(25)
        );
        assert_eq!(
            birth.age_years_at(PakemDate::new(2026, 12, 30).unwrap()),
            Some(26)
        );
    }
}
