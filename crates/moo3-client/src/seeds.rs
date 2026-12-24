//! The seeds new games are made from.
//!
//! The simulation never reads a clock: a game's seed comes in from here,
//! is in its [`moo3_net::StartGame`], and so is the same on every machine
//! of a network game and in every save.

/// Gives each new game its seed: a new one every time, or the one
/// `--seed` named, every time.
#[derive(Debug, Clone, Default)]
pub struct Seeds {
    given: Option<u64>,
    last: Option<u64>,
}

impl Seeds {
    /// `given` is what `--seed` said, if it was there.
    pub fn new(given: Option<u64>) -> Seeds {
        Seeds { given, last: None }
    }

    /// The seed of the next new game.
    pub fn next_game(&mut self) -> u64 {
        let clock = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        self.at(clock)
    }

    /// [`Seeds::next_game`] when the clock reads `clock`: never the same
    /// twice running, however coarse the clock is.
    fn at(&mut self, clock: u64) -> u64 {
        if let Some(seed) = self.given {
            return seed;
        }
        let mut seed = mix(clock);
        if self.last == Some(seed) {
            seed = mix(seed);
        }
        self.last = Some(seed);
        seed
    }
}

/// SplitMix64's step, so that near readings make far seeds.
fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_games_in_a_row_differ() {
        let mut s = Seeds::new(None);
        assert_ne!(s.next_game(), s.next_game());
        // Even when the clock has not moved.
        let (a, b) = (s.at(7), s.at(7));
        assert_ne!(a, b);
        assert_ne!(b, s.at(7));
    }

    #[test]
    fn a_given_seed_is_every_games() {
        let mut s = Seeds::new(Some(42));
        assert_eq!([s.next_game(), s.next_game(), s.at(1)], [42; 3]);
    }
}
