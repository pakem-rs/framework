//! Helper numerik atomic (pure `std`, zero-cost) untuk `Option<f64>` dan `f64`.
//! Atomic pure-`std`, zero-cost numeric helpers for `Option<f64>` and `f64`.

/// Helper angka desimal opsional (`Option<f64>`) aman terhadap `None`, `NaN`, dan `±Infinity`.
///
/// Helpers for `Option<f64>` safely guarding against `None`, `NaN`, and `±Infinity`.
pub trait PakemOptionF64Ext {
    /// Mengembalikan nilai `f64` yang finite, atau `0.0` jika `None` / `NaN` / `±Infinity`.
    /// Returns the finite `f64` value, or `0.0` for `None` / `NaN` / `±Infinity`.
    fn or_zero(self) -> f64;

    /// Membulatkan nominal `Option<f64>` (*half away from zero*) ke `i64` terdekat (`0` jika `None` / non-finite).
    /// Rounds `Option<f64>` (half away from zero) to the nearest `i64` (`0` for `None` / non-finite).
    fn round_i64(self) -> i64;
}

impl PakemOptionF64Ext for Option<f64> {
    #[inline]
    fn or_zero(self) -> f64 {
        match self {
            Some(v) if v.is_finite() => v,
            _ => 0.0,
        }
    }

    #[inline]
    fn round_i64(self) -> i64 {
        self.or_zero().round() as i64
    }
}

/// Helper pembagian aman untuk rasio/persentase (`f64`).
///
/// Safe division helper for ratios and percentages (`f64`).
pub trait PakemF64Ext {
    /// Membagi `self / denom`, mengembalikan `0.0` bila pembagi `0.0` atau hasil tidak finite.
    /// Divides `self / denom`, returning `0.0` when divisor is `0.0` or the result is non-finite.
    fn div_or_zero(self, denom: f64) -> f64;
}

impl PakemF64Ext for f64 {
    #[inline]
    fn div_or_zero(self, denom: f64) -> f64 {
        if !self.is_finite() || !denom.is_finite() || denom == 0.0 {
            return 0.0;
        }
        let res = self / denom;
        if res.is_finite() { res } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::{PakemF64Ext, PakemOptionF64Ext};

    #[test]
    fn f64_helpers_guard_non_finite_and_div_by_zero() {
        assert_eq!(None::<f64>.or_zero(), 0.0);
        assert_eq!(Some(f64::NAN).or_zero(), 0.0);
        assert_eq!(Some(f64::INFINITY).or_zero(), 0.0);
        assert_eq!(Some(f64::NEG_INFINITY).or_zero(), 0.0);
        assert_eq!(Some(12.6).round_i64(), 13);
        assert_eq!(Some(-12.6).round_i64(), -13);
        assert_eq!(Some(f64::NAN).round_i64(), 0);

        assert_eq!(100.0_f64.div_or_zero(0.0), 0.0);
        assert_eq!(f64::NAN.div_or_zero(2.0), 0.0);
        assert_eq!(100.0_f64.div_or_zero(f64::INFINITY), 0.0);
        assert_eq!(100.0_f64.div_or_zero(4.0), 25.0);
    }
}
