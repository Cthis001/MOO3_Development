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

use std::fmt;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// A 48.16 fixed-point number: `raw / 65536`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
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

    /// Nearest integer, halves rounded away from zero (as the original's
    /// rounding helper at `0x6f3b50` does).
    pub const fn round(self) -> i64 {
        let half = 1 << (FRAC_BITS - 1);
        if self.0 >= 0 {
            (self.0 + half) >> FRAC_BITS
        } else {
            -((-self.0 + half) >> FRAC_BITS)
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

    /// Square root, rounded down. Negative values give zero.
    pub fn sqrt(self) -> Fixed {
        if self.0 <= 0 {
            return Fixed::ZERO;
        }
        // sqrt(raw / 2^16) * 2^16 = sqrt(raw * 2^16)
        let n = (self.0 as u128) << FRAC_BITS;
        Fixed(isqrt_u128(n) as i64)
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

/// Product rounded toward negative infinity, saturating.
impl Mul for Fixed {
    type Output = Fixed;
    fn mul(self, rhs: Fixed) -> Fixed {
        Fixed::saturate((i128::from(self.0) * i128::from(rhs.0)) >> FRAC_BITS)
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
    fn rounding() {
        let h = Fixed::from_ratio(5, 2).unwrap();
        assert_eq!((h.floor(), h.round()), (2, 3));
        assert_eq!(((-h).floor(), (-h).round()), (-3, -3));
        let q = Fixed::from_ratio(9, 4).unwrap();
        assert_eq!(q.round(), 2);
    }

    #[test]
    fn saturates_instead_of_overflowing() {
        assert_eq!(Fixed::MAX + Fixed::ONE, Fixed::MAX);
        assert_eq!(Fixed::MAX * fx(2), Fixed::MAX);
        assert_eq!(Fixed::MIN * fx(2), Fixed::MIN);
    }

    #[test]
    fn square_roots_round_down() {
        assert_eq!(fx(25).sqrt(), fx(5));
        assert_eq!(fx(2).sqrt().raw(), 92681); // 1.41421 * 65536 = 92681.9
        assert_eq!(fx(-4).sqrt(), Fixed::ZERO);
        for raw in [1, 2, 3, 65535, 65536, 1 << 40, i64::MAX] {
            let r = Fixed::from_raw(raw).sqrt().raw() as i128;
            let n = (raw as i128) << 16;
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "{raw}");
        }
    }
}
