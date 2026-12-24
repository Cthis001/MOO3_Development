//! How the original writes amounts: whole with separators, or short.

/// `n` in full, with a comma every three digits (`0x6eb010`): the
/// ledger's lines, totals and balances.
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// `n` short (`0x6eb140`): from a thousand, a million, a (US) billion and
/// a trillion up, its thousands and so on to `decimals` places, rounded,
/// and `k`, `M`, `G` or `T` (`%0.*f%c`). Below a thousand it is whole and
/// at least two characters wide (`%2lld`), so a lone digit has a space
/// before it. The step goes by the amount before it is rounded, so
/// 999,950 is `1000.0k`.
pub fn short(n: i64, decimals: usize) -> String {
    // The exe multiplies by these, so an exact half can fall either way.
    let (unit, letter) = match n.unsigned_abs() {
        0..1_000 => return format!("{n:2}"),
        1_000..1_000_000 => (1e-3, 'k'),
        1_000_000..1_000_000_000 => (1e-6, 'M'),
        1_000_000_000..1_000_000_000_000 => (1e-9, 'G'),
        _ => (1e-12, 'T'),
    };
    format!("{:.decimals$}{letter}", n as f64 * unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_amounts_have_a_comma_every_three_digits() {
        for (n, words) in [
            (0, "0"),
            (7, "7"),
            (999, "999"),
            (1000, "1,000"),
            (47_237, "47,237"),
            (999_999, "999,999"),
            (1_000_000, "1,000,000"),
            (1_857_562, "1,857,562"),
            (-7, "-7"),
            (-999, "-999"),
            (-1000, "-1,000"),
            (-1_234_567, "-1,234,567"),
        ] {
            assert_eq!(grouped(n), words, "{n}");
        }
    }

    #[test]
    fn short_amounts_step_at_a_thousand_a_million_and_on() {
        for (n, words) in [
            // Under a thousand whole, at least two characters (`%2lld`).
            (0, " 0"),
            (7, " 7"),
            (42, "42"),
            (999, "999"),
            (-7, "-7"),
            (-999, "-999"),
            (1000, "1.0k"),
            (-1000, "-1.0k"),
            // Rounded, not cut.
            (9587, "9.6k"),
            (9149, "9.1k"),
            (9999, "10.0k"),
            (-9587, "-9.6k"),
            // The step is taken on the amount, before rounding.
            (999_949, "999.9k"),
            (999_999, "1000.0k"),
            (1_000_000, "1.0M"),
            (1_924_463, "1.9M"),
            (1_957_929, "2.0M"),
            (-1_957_929, "-2.0M"),
            (999_999_999, "1000.0M"),
            (1_000_000_000, "1.0G"),
            (1_000_000_000_000, "1.0T"),
            // An exact half goes to the even digit.
            (1250, "1.2k"),
            (1750, "1.8k"),
        ] {
            assert_eq!(short(n, 1), words, "{n}");
        }
        assert_eq!(short(123_456, 0), "123k");
    }
}
