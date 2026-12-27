//! When a press of the mouse came, for telling a double click.
//!
//! The window's system hands events on without their times, and only between
//! two pictures: a press made while a picture is laid out and drawn is seen
//! when that is done. On a computer slow to draw, the second press of a
//! double click is seen long after the first, though it came at once.
//! Windows stamps its messages, so there the stamps say. Elsewhere a press
//! counts from the earliest it can have come, which on a very slow computer
//! takes some slow clicks for a double one.

use std::time::{Duration, Instant};

/// Two presses on one place this near are a double click (`0x7336d0`,
/// `0x93b0a8`).
pub const APART: Duration = Duration::from_millis(500);

/// A wait at least this long was one: what ends it came just then.
const RESTED: Duration = Duration::from_millis(2);

/// A press of a button, or its release.
#[derive(Debug, Clone, Copy)]
pub struct Press {
    /// When the game saw it.
    seen: Instant,
    /// When the system says it came, in milliseconds that wrap round.
    stamp: Option<u32>,
}

impl Press {
    /// The one being handled.
    pub fn now() -> Press {
        Press {
            seen: Instant::now(),
            stamp: moo3_press_time::of_this_message(),
        }
    }
}

/// The rounds of the window's loop: events, pictures, then a wait.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rounds {
    /// When this round began, or its last picture did.
    began: Option<Instant>,
    /// When the last one was done.
    done: Option<Instant>,
    /// The earliest this round's events can have come.
    since: Option<Instant>,
}

impl Rounds {
    /// A round begins.
    pub fn begin(&mut self, now: Instant) {
        let rested = self
            .done
            .is_none_or(|t| now.saturating_duration_since(t) >= RESTED);
        self.since = if rested { Some(now) } else { self.began };
        self.began = Some(now);
    }

    /// A picture is laid out and drawn. The system asks for one only once
    /// every event before it was handed on, so those seen next, in this
    /// round (Windows) or the one after, came since.
    pub fn draw(&mut self, now: Instant) {
        self.since = Some(now);
        self.began = Some(now);
    }

    /// The round is done, and the loop waits for the next event.
    pub fn end(&mut self, now: Instant) {
        self.done = Some(now);
    }

    /// Whether `now`, the press being handled, makes a double click with
    /// `first`.
    pub fn pairs(&self, first: Press, now: Press) -> bool {
        self.pairs_in(first, now, APART)
    }

    /// The same, for two that must be less than `apart` from each other.
    pub fn pairs_in(&self, first: Press, now: Press, apart: Duration) -> bool {
        if let (Some(a), Some(b)) = (first.stamp, now.stamp) {
            return u128::from(b.wrapping_sub(a)) < apart.as_millis();
        }
        let (first, now) = (first.seen, now.seen);
        let came = self.since.map_or(now, |t| t.min(now));
        came.saturating_duration_since(first) < apart
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(seen: Instant) -> Press {
        Press { seen, stamp: None }
    }

    /// The stamps settle it, whenever the presses were seen.
    #[test]
    fn the_systems_times_go_first() {
        let start = Instant::now();
        let at = |ms: u64, stamp: u32| Press {
            seen: start + Duration::from_millis(ms),
            stamp: Some(stamp),
        };
        let r = Rounds::default();
        assert!(r.pairs(at(0, 7000), at(900, 7100)));
        assert!(!r.pairs(at(0, 7000), at(10, 7700)));
        // They wrap round after 49 days.
        assert!(r.pairs(at(0, u32::MAX - 50), at(900, 50)));
    }

    /// The second press comes `gap` ms after the first, whose picture takes
    /// `drawing` ms.
    fn double(gap: u64, drawing: u64) -> bool {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut r = Rounds::default();
        r.begin(at(0));
        r.end(at(0));
        r.begin(at(1000));
        let first = at(1000);
        r.end(at(1000 + drawing));
        let later = at(1000 + gap.max(drawing));
        r.begin(later);
        r.pairs(seen(first), seen(later))
    }

    #[test]
    fn a_slow_picture_does_not_break_a_double_click() {
        for drawing in [5, 400, 900, 3000] {
            assert!(double(100, drawing), "{drawing}");
        }
    }

    #[test]
    fn two_slow_clicks_are_no_double_click() {
        for drawing in [5, 100, 400] {
            assert!(double(490, drawing), "{drawing}");
            assert!(!double(510, drawing), "{drawing}");
        }
        // Pictures without a rest between them, as while the map moves:
        // no further back than the one before.
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut r = Rounds::default();
        for n in 0..5 {
            r.begin(at(n * 300));
            r.end(at(n * 300 + 300));
        }
        r.begin(at(1500));
        assert!(!r.pairs(seen(at(600)), seen(at(1500))));
        assert!(r.pairs(seen(at(900)), seen(at(1500))));
        // Several pictures in one round: no further back than the last.
        r.draw(at(1600));
        assert!(r.pairs(seen(at(1590)), seen(at(2300))));
        r.draw(at(2300));
        assert!(!r.pairs(seen(at(1590)), seen(at(3000))));
    }
}
