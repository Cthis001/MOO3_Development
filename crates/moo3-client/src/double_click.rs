//! When a press of the mouse came, for telling a double click.
//!
//! The window's system hands events on without their times, and only between
//! two pictures: a press made while a picture is laid out and drawn is seen
//! when that is done. On a computer slow to draw, the second press of a
//! double click is seen long after the first, though it came at once. So a
//! press counts from the earliest it can have come.

use std::time::{Duration, Instant};

/// Two presses on one place this near are a double click (`0x7336d0`,
/// `0x93b0a8`).
pub const APART: Duration = Duration::from_millis(500);

/// A wait at least this long was one: what ends it came just then.
const RESTED: Duration = Duration::from_millis(2);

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

    /// Whether a press seen at `now` makes a double click with the one seen
    /// at `first`.
    pub fn pairs(&self, first: Instant, now: Instant) -> bool {
        let came = self.since.map_or(now, |t| t.min(now));
        came.saturating_duration_since(first) < APART
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let seen = at(1000 + gap.max(drawing));
        r.begin(seen);
        r.pairs(first, seen)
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
        assert!(!r.pairs(at(600), at(1500)));
        assert!(r.pairs(at(900), at(1500)));
        // Several pictures in one round: no further back than the last.
        r.draw(at(1600));
        assert!(r.pairs(at(1590), at(2300)));
        r.draw(at(2300));
        assert!(!r.pairs(at(1590), at(3000)));
    }
}
