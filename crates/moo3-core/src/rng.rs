//! Deterministic random number generator.
//!
//! The simulation must be reproducible from a seed: the same seed and the
//! same player orders must always give the same game. That makes bugs
//! replayable, which the original game never allowed. This is SplitMix64,
//! small, fast and identical on every platform.
//!
//! The sim does not keep one long-lived generator. Streams are derived from
//! the game seed plus a few keys (turn, subsystem, object) with
//! [`GameRng::stream`]. Most steps of a turn share one, as in the original;
//! battles, computer players and a few others have their own.

use crate::fixed::Fixed;
use std::cell::Cell;

thread_local! {
    static DRAWS: Cell<u64> = const { Cell::new(0) };
}

/// How many numbers every generator on this thread has drawn so far. The
/// sim runs a turn on one thread, so the difference across a turn is that
/// turn's draw count, compared between machines to catch a desync early
/// (plan 4.2).
pub fn draws() -> u64 {
    DRAWS.with(Cell::get)
}

/// Count `n` draws made on another thread as this thread's: a part of the
/// turn worked out on threads of its own (the computer players' orders)
/// counts as the turn's.
pub fn add_draws(n: u64) {
    DRAWS.with(|d| d.set(d.get().wrapping_add(n)));
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameRng {
    state: u64,
}

/// The SplitMix64 output function.
const fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

impl GameRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// A generator for one purpose, derived from the game seed and `keys`
    /// (for example `[turn, SUBSYSTEM_COMBAT, system id]`). Different keys
    /// give unrelated streams; the same keys always give the same stream.
    pub fn stream(seed: u64, keys: &[u64]) -> Self {
        let mut state = mix(seed.wrapping_add(GAMMA));
        for &k in keys {
            state = mix(state ^ mix(k.wrapping_add(GAMMA)));
        }
        Self { state }
    }

    /// A generator that starts from where this one is, unrelated to what
    /// this one draws next. Draws nothing.
    pub fn branch(&self) -> Self {
        Self {
            state: mix(self.state ^ mix(GAMMA)),
        }
    }

    /// An integer in `lo..hi` that leaves this generator where it is and is
    /// not counted by [`draws`], for a figure that is only shown. Unrelated
    /// to what the generator draws next. Returns `lo` when the range is empty.
    pub fn aside(&self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        let span = hi.wrapping_sub(lo) as u64;
        let v = mix(self.branch().state.wrapping_add(GAMMA));
        lo.wrapping_add((v % span) as i64)
    }

    pub fn next_u64(&mut self) -> u64 {
        DRAWS.with(|d| d.set(d.get().wrapping_add(1)));
        self.state = self.state.wrapping_add(GAMMA);
        mix(self.state)
    }

    /// Uniform integer in `0..n`, without modulo bias. Returns 0 when `n`
    /// is 0.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        // Reject the top partial block so every residue is equally likely.
        let zone = u64::MAX - (u64::MAX % n);
        loop {
            let v = self.next_u64();
            if v < zone {
                return v % n;
            }
        }
    }

    /// Uniform integer in `lo..hi` (`hi` excluded, like the original's
    /// `0x6f67b0`). Returns `lo` when the range is empty.
    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        let span = hi.wrapping_sub(lo) as u64;
        lo.wrapping_add(self.below(span) as i64)
    }

    /// Uniform fixed-point value in `[lo, hi)`, at full 1/65536 resolution.
    pub fn range_fixed(&mut self, lo: Fixed, hi: Fixed) -> Fixed {
        Fixed::from_raw(self.range_i64(lo.raw(), hi.raw()))
    }

    /// Uniform float in `[0, 1)`. For presentation only: never let the result
    /// reach game state.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}

/// The original's random numbers (`0x6f6460`): three small
/// multiplicative generators summed, Wichmann and Hill's way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginalRng {
    s: [u32; 3],
}

impl OriginalRng {
    /// `0x6f64b0`: a 0 is taken as 1.
    pub fn seeded(a: u8, b: u8, c: u8) -> OriginalRng {
        let one = |x: u8| u32::from(x.max(1));
        OriginalRng {
            s: [one(a), one(b), one(c)],
        }
    }

    /// `0x6f67b0`: a number in `lo..hi`; `lo` when the range is empty.
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        self.range_i64(i64::from(lo), i64::from(hi)) as u32
    }

    /// [`OriginalRng::range`] for the port's wider numbers.
    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        self.s[0] = self.s[0] * 0xab % 0x763d;
        self.s[1] = self.s[1] * 0xac % 0x7663;
        self.s[2] = self.s[2] * 0xaa % 0x7673;
        let n = hi.abs_diff(lo);
        let part = |s: u32, of: u128| u128::from(s) * u128::from(n) / of;
        let sum = part(self.s[1], 0x7663) + part(self.s[0], 0x763d) + part(self.s[2], 0x7673);
        lo.wrapping_add((sum % u128::from(n)) as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = GameRng::new(42);
        let mut b = GameRng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn a_roll_aside_changes_nothing() {
        let mut r = GameRng::new(5);
        let mut seen = [0; 12];
        for _ in 0..1200 {
            let (before, drawn) = (r.clone(), draws());
            seen[r.aside(1, 13) as usize - 1] += 1;
            assert_eq!((&r, draws()), (&before, drawn));
            r.next_u64();
        }
        assert!(seen.iter().all(|&n| (60..=140).contains(&n)), "{seen:?}");
        assert_eq!(r.aside(4, 4), 4);
    }

    #[test]
    fn sequence_is_pinned() {
        // SplitMix64 reference output for seed 0. If this changes, every
        // saved game and replay changes with it.
        let mut r = GameRng::new(0);
        assert_eq!(r.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(r.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    }

    #[test]
    fn streams_are_independent_and_repeatable() {
        let a = GameRng::stream(7, &[1, 2]).next_u64();
        assert_eq!(a, GameRng::stream(7, &[1, 2]).next_u64());
        assert_ne!(a, GameRng::stream(7, &[2, 1]).next_u64());
        assert_ne!(a, GameRng::stream(7, &[1]).next_u64());
        assert_ne!(a, GameRng::stream(8, &[1, 2]).next_u64());
    }

    #[test]
    fn ranges_stay_in_bounds() {
        let mut rng = GameRng::new(7);
        let mut seen = [false; 15];
        for _ in 0..10_000 {
            let v = rng.range_i64(1, 16);
            assert!((1..16).contains(&v));
            seen[(v - 1) as usize] = true;
            let f = rng.range_fixed(Fixed::ZERO, Fixed::ONE);
            assert!(f >= Fixed::ZERO && f < Fixed::ONE);
            let u = rng.next_f64();
            assert!((0.0..1.0).contains(&u));
        }
        assert!(seen.iter().all(|&s| s));
        assert_eq!(rng.range_i64(5, 5), 5);
        assert_eq!(rng.below(0), 0);
    }

    #[test]
    fn the_original_generator_steps_as_0x6f67b0() {
        let mut r = OriginalRng::seeded(1, 1, 1);
        // s = 171, 172, 170 after one step; n = 100:
        // 172*100/30307 + 171*100/30269 + 170*100/30323 = 0 + 0 + 0.
        assert_eq!(r.range(0, 100), 0);
        // A zero seed counts as one; an empty range gives its start.
        assert_eq!(OriginalRng::seeded(0, 0, 0), OriginalRng::seeded(1, 1, 1));
        assert_eq!(r.range(5, 5), 5);
        let a: Vec<u32> = {
            let mut r = OriginalRng::seeded(7, 3, 9);
            (0..50).map(|_| r.range(0, 1000)).collect()
        };
        assert!(a.iter().all(|&x| x < 1000));
        assert!(a.iter().collect::<std::collections::BTreeSet<_>>().len() > 30);
    }
}
