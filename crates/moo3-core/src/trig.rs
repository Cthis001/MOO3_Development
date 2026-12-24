//! Sine and cosine on the original's 8192-step circle, in fixed point.
//!
//! The original keeps two float tables of 8192 entries and indexes them
//! with `angle & 0x1fff`. Platform `sin`/`cos` may differ in the last bit
//! between machines, so these values are computed with integer maths only
//! (a Taylor series at 2^-60 precision) and rounded to 1/65536: the same on
//! every machine.

use crate::Fixed;

/// Steps in a full circle.
pub const CIRCLE: u32 = 8192;

/// π · 2^60, rounded.
const PI_Q60: i128 = 3_622_009_729_038_561_421;
const ONE_Q60: i128 = 1 << 60;

fn mul_q60(a: i128, b: i128) -> i128 {
    (a * b) >> 60
}

/// `(sin x, cos x)` in Q60 for `x` in `[0, π/2]`.
fn taylor(x: i128) -> (i128, i128) {
    let x2 = mul_q60(x, x);
    // sin: x - x³/3! + ...; cos: 1 - x²/2! + ...
    let (mut s, mut st) = (x, x);
    let (mut c, mut ct) = (ONE_Q60, ONE_Q60);
    for n in 1..=12i128 {
        st = -mul_q60(st, x2) / ((2 * n) * (2 * n + 1));
        ct = -mul_q60(ct, x2) / ((2 * n - 1) * (2 * n));
        s += st;
        c += ct;
    }
    (s, c)
}

fn to_fixed(q60: i128) -> Fixed {
    // Round half away from zero to 16 fractional bits.
    let half = 1i128 << 43;
    let v = if q60 >= 0 {
        (q60 + half) >> 44
    } else {
        -((-q60 + half) >> 44)
    };
    Fixed::from_raw(v as i64)
}

/// `(sin, cos)` of `index · 2π / 8192`. Only the low 13 bits of `index`
/// count, as in the original.
pub fn sin_cos(index: u32) -> (Fixed, Fixed) {
    // Battles ask for these many thousand times a second.
    static TABLE: std::sync::OnceLock<Vec<(Fixed, Fixed)>> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| (0..CIRCLE).map(series).collect());
    table[(index & (CIRCLE - 1)) as usize]
}

/// [`sin_cos`] of a step of the circle, worked out.
fn series(i: u32) -> (Fixed, Fixed) {
    let quarter = CIRCLE / 4;
    let (q, r) = (i / quarter, i % quarter);
    // Angle within the quadrant: r · π / 4096.
    let (s, c) = taylor(PI_Q60 * i128::from(r) / 4096);
    let (s, c) = match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    (to_fixed(s), to_fixed(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_angles() {
        let one = Fixed::ONE;
        assert_eq!(sin_cos(0), (Fixed::ZERO, one));
        assert_eq!(sin_cos(2048), (one, Fixed::ZERO));
        assert_eq!(sin_cos(4096), (Fixed::ZERO, -one));
        assert_eq!(sin_cos(6144), (-one, Fixed::ZERO));
        assert_eq!(sin_cos(8192), sin_cos(0));
        // Step 682 is 29.97°: sin = 0.49955 * 65536 = 32739.
        assert_eq!(sin_cos(682).0.raw(), 32739);
        // sin 45° = 0.70710678 * 65536 = 46340.95
        assert_eq!(sin_cos(1024).0.raw(), 46341);
        assert_eq!(sin_cos(1024).1.raw(), 46341);
    }

    #[test]
    fn close_to_float_everywhere() {
        for i in 0..CIRCLE {
            let (s, c) = sin_cos(i);
            let a = f64::from(i) * std::f64::consts::TAU / f64::from(CIRCLE);
            assert!((s.to_f64() - a.sin()).abs() <= 1.0 / 65536.0, "{i}");
            assert!((c.to_f64() - a.cos()).abs() <= 1.0 / 65536.0, "{i}");
        }
    }
}
