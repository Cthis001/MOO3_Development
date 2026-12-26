//! Fixed-point numbers for game quantities.
//!
//! Lockstep multiplayer needs every machine to compute bit-identical
//! results. Floating-point maths does not guarantee that across compilers,
//! CPUs and maths libraries; integer maths does. The original game used the
//! same representation: a 48.16 fixed-point value in a 64-bit integer (see
//! `docs/reverse-engineering/combat-and-columns.md`).
//!
//! Rounding follows plain integer rules and is documented on each method.
//! Where the original's helpers turn out to round differently, the method is
//! changed here, in one place.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6f4110: Fixed-point arithmetic.
// - 0x6f41e0: Fixed-point arithmetic.
// - 0x6f4310: Fixed-point arithmetic.
// - 0x6f4380: Fixed-point arithmetic.
// - 0x6f43d0: Fixed-point arithmetic.
// - 0x6f4410: Fixed-point arithmetic.
// - 0x6f4450: Fixed-point arithmetic.
// - 0x6f4490: Fixed-point arithmetic.
// - 0x6f44b0: Fixed-point arithmetic.
// - 0x6f4560: Fixed-point arithmetic.
// - 0x6f48c0: Fixed-point arithmetic.
// - 0x6f48e0: Fixed-point arithmetic.
// - 0x6f4900: Fixed-point arithmetic.
// - 0x6f4930: Fixed-point arithmetic.
// - 0x6f4960: Fixed-point arithmetic.
// - 0x6f4980: Fixed-point arithmetic.
// - 0x6f4a70: Fixed-point arithmetic.
// - 0x6f4ac0: Fixed-point arithmetic.
// - 0x6f4b10: Fixed-point arithmetic.
// - 0x6f4c70: Fixed-point arithmetic.

use std::fmt;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// A 48.16 fixed-point number: `raw / 65536`.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Fixed(i64);

const FRAC_BITS: u32 = 16;

impl Fixed {
    pub const ZERO: Fixed = Fixed(0);
    pub const ONE: Fixed = Fixed(1 << FRAC_BITS);
    pub const MAX: Fixed = Fixed(i64::MAX);
    pub const MIN: Fixed = Fixed(i64::MIN);

    pub const fn from_raw(raw: i64) -> Self {
        Fixed(raw)
    }

    pub const fn raw(self) -> i64 {
        self.0
    }

    /// Saturates outside the 48-bit integer range.
    pub const fn from_int(v: i64) -> Self {
        Fixed(v.saturating_mul(1 << FRAC_BITS))
    }

    /// `num / den`, truncated toward zero. `None` if `den` is 0.
    pub fn from_ratio(num: i64, den: i64) -> Option<Self> {
        if den == 0 {
            return None;
        }
        Some(Self::saturate(
            (i128::from(num) << FRAC_BITS) / i128::from(den),
        ))
    }

    /// Largest integer not above the value.
    pub const fn floor(self) -> i64 {
        self.0 >> FRAC_BITS
    }

    /// The integer part, truncated toward zero (the original's `0x6f3b30`).
    pub const fn trunc(self) -> i64 {
        self.0 / (1 << FRAC_BITS)
    }

    /// Divide by an integer, truncating toward zero like the original's
    /// 64-bit divide (`0x7bd320`). Zero for a zero divisor.
    pub const fn div_int(self, d: i64) -> Fixed {
        if d == 0 {
            Fixed(0)
        } else {
            Fixed(self.0 / d)
        }
    }

    /// Nearest integer, as the original's rounding helper at `0x6f3b50`
    /// does: truncate toward zero, then step one away from zero when the
    /// fraction's top bit (`0x8000` of the raw value) says so. That bit is
    /// read from the two's-complement value, so for a negative number it
    /// is set when the part dropped is at most a half: `-2.5` rounds to
    /// `-2`, and a whole negative number steps down (`-3` gives `-4`).
    pub const fn round(self) -> i64 {
        let t = self.trunc();
        let top = self.0 & (1 << (FRAC_BITS - 1)) != 0;
        match (self.0 >= 0, top) {
            (true, true) => t + 1,
            (false, false) => t - 1,
            _ => t,
        }
    }

    pub const fn abs(self) -> Self {
        Fixed(self.0.saturating_abs())
    }

    /// `self / rhs`, truncated toward zero. `None` if `rhs` is zero.
    pub fn checked_div(self, rhs: Fixed) -> Option<Fixed> {
        if rhs.0 == 0 {
            return None;
        }
        Some(Self::saturate(
            (i128::from(self.0) << FRAC_BITS) / i128::from(rhs.0),
        ))
    }

    /// Square root, rounded to the nearest 1/65536 like the original's
    /// `0x6f3fb0`. Negative values give zero.
    pub fn sqrt(self) -> Fixed {
        if self.0 <= 0 {
            return Fixed::ZERO;
        }
        // sqrt(raw / 2^16) * 2^16 = sqrt(raw * 2^16)
        let n = (self.0 as u128) << FRAC_BITS;
        let r = isqrt_u128(n);
        // Round half up: r + 1 when n - r^2 > r.
        let r = if n - r * r > r { r + 1 } else { r };
        Fixed(r as i64)
    }

    /// Parse decimal text such as `"-12.75"` the way the original does
    /// (`0x6f3da0`): integer part exact, fraction truncated toward zero to
    /// 1/65536. Leading and trailing spaces or tabs are allowed. Returns
    /// `None` for anything else, including exponents (`1.99E+30`), which the
    /// original also rejects.
    pub fn parse_decimal(text: &str) -> Option<Fixed> {
        let t = text.trim_matches([' ', '\t']);
        let (neg, t) = match t.as_bytes().first()? {
            b'-' => (true, &t[1..]),
            b'+' => (false, &t[1..]),
            _ => (false, t),
        };
        let t = t.trim_start_matches([' ', '\t']);
        let (int, frac) = t.split_once('.').unwrap_or((t, ""));
        if int.is_empty() && frac.is_empty() {
            return None;
        }
        if !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut v: i128 = 0;
        for b in int.bytes() {
            v = v.checked_mul(10)?.checked_add(i128::from(b - b'0'))?;
        }
        v = v.checked_mul(1 << FRAC_BITS)?;
        let mut num: i128 = 0;
        let mut den: i128 = 1;
        // Digits past 30 cannot change a 16-bit fraction.
        for b in frac.bytes().take(30) {
            num = num * 10 + i128::from(b - b'0');
            den *= 10;
        }
        v += (num << FRAC_BITS) / den;
        if neg {
            v = -v;
        }
        i64::try_from(v).ok().map(Fixed)
    }

    /// For display, logs and tools only. Never feed the result back into
    /// game state.
    pub fn to_f64(self) -> f64 {
        self.0 as f64 / f64::from(1u32 << FRAC_BITS)
    }

    fn saturate(v: i128) -> Fixed {
        Fixed(v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
    }
}

/// Integer square root, rounded down.
fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    // Newton's method from an estimate above the root.
    let bits = 128 - n.leading_zeros();
    let mut x = 1u128 << bits.div_ceil(2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

impl Add for Fixed {
    type Output = Fixed;
    fn add(self, rhs: Fixed) -> Fixed {
        Fixed(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Fixed {
    fn add_assign(&mut self, rhs: Fixed) {
        *self = *self + rhs;
    }
}

impl Sub for Fixed {
    type Output = Fixed;
    fn sub(self, rhs: Fixed) -> Fixed {
        Fixed(self.0.saturating_sub(rhs.0))
    }
}

impl SubAssign for Fixed {
    fn sub_assign(&mut self, rhs: Fixed) {
        *self = *self - rhs;
    }
}

impl Neg for Fixed {
    type Output = Fixed;
    fn neg(self) -> Fixed {
        Fixed(self.0.saturating_neg())
    }
}

/// Product truncated toward zero, saturating: the original's `0x6f42a0`
/// multiplies the two raw values, then divides by 65536 with its signed
/// 64-bit divide (`0x7bd320`).
impl Mul for Fixed {
    type Output = Fixed;
    fn mul(self, rhs: Fixed) -> Fixed {
        Fixed::saturate((i128::from(self.0) * i128::from(rhs.0)) / (1 << FRAC_BITS))
    }
}

impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    #[test]
    fn basic_arithmetic() {
        assert_eq!(fx(2) + fx(3), fx(5));
        assert_eq!(fx(2) - fx(3), fx(-1));
        assert_eq!(fx(6) * fx(7), fx(42));
        assert_eq!(fx(-6) * fx(7), fx(-42));
        assert_eq!(fx(1).checked_div(fx(4)), Fixed::from_ratio(1, 4));
        assert_eq!(fx(1).checked_div(Fixed::ZERO), None);
        assert_eq!(Fixed::from_ratio(3, 2).map(Fixed::raw), Some(98304));
    }

    #[test]
    fn truncation() {
        assert_eq!(Fixed::from_ratio(-7, 2).unwrap().trunc(), -3);
        assert_eq!(Fixed::from_ratio(7, 2).unwrap().trunc(), 3);
        assert_eq!(
            Fixed::from_int(-7).div_int(2),
            Fixed::from_ratio(-7, 2).unwrap()
        );
        assert_eq!(Fixed::from_raw(-7).div_int(2), Fixed::from_raw(-3));
        // A product loses its last part the same way on either side of 0.
        let (a, b) = (Fixed::from_raw(3), Fixed::from_ratio(1, 2).unwrap());
        assert_eq!((a * b).raw(), 1);
        assert_eq!(((-a) * b).raw(), -1);
        assert_eq!((a * -b).raw(), -1);
    }

    #[test]
    fn rounding() {
        let h = Fixed::from_ratio(5, 2).unwrap();
        assert_eq!((h.floor(), h.round()), (2, 3));
        assert_eq!(((-h).floor(), (-h).round()), (-3, -2));
        let q = Fixed::from_ratio(9, 4).unwrap();
        assert_eq!(q.round(), 2);
        assert_eq!((-q).round(), -2);
        assert_eq!(Fixed::from_ratio(-11, 4).unwrap().round(), -3);
        // The original's quirk: a whole negative number steps down.
        assert_eq!(Fixed::from_int(-3).round(), -4);
        assert_eq!(Fixed::from_raw(-1).round(), 0);
    }

    #[test]
    fn saturates_instead_of_overflowing() {
        assert_eq!(Fixed::MAX + Fixed::ONE, Fixed::MAX);
        assert_eq!(Fixed::MAX * fx(2), Fixed::MAX);
        assert_eq!(Fixed::MIN * fx(2), Fixed::MIN);
    }

    #[test]
    fn square_roots_round_to_nearest() {
        assert_eq!(fx(25).sqrt(), fx(5));
        assert_eq!(fx(2).sqrt().raw(), 92682); // 1.41421 * 65536 = 92681.9
        assert_eq!(fx(-4).sqrt(), Fixed::ZERO);
        for raw in [1, 2, 3, 65535, 65536, 1 << 40, i64::MAX] {
            let r = Fixed::from_raw(raw).sqrt().raw() as i128;
            let n = (raw as i128) << 16;
            // r is the nearest integer to sqrt(n).
            assert!((r - 1) * r < n && n <= r * (r + 1), "{raw}");
        }
    }

    #[test]
    fn parses_decimals_like_the_original() {
        let p = |s| Fixed::parse_decimal(s).map(Fixed::raw);
        assert_eq!(p("1"), Some(65536));
        assert_eq!(p("  -1.5\t"), Some(-98304));
        assert_eq!(p("+0.1"), Some(6553)); // 6553.6 truncated
        assert_eq!(p(".5"), Some(32768));
        assert_eq!(p("8.84"), Some(579338)); // 579338.24
        assert_eq!(p("4073802.778"), Some(266_980_738_859));
        assert_eq!(p("1.99E+30"), None);
        assert_eq!(p(""), None);
        assert_eq!(p("-"), None);
        assert_eq!(p("1.2.3"), None);
    }
}
