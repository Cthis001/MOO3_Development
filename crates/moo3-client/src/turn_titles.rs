//! The titles over the planet picture while a turn is worked out, in the
//! order of the original's turn steps (`0x4d2390`).
//!
//! The original shows each for as long as its step takes. The port plays the
//! whole turn at once, on its own thread, so its titles go by a clock: those
//! before the battles run from END TURN on, "Resolving Remaining Space
//! Combats" stays until the turn is played, and those after it follow. They
//! end no later than [`AFTER`] once the turn is played, however short it was.

use std::time::Duration;

/// How long a panel "Resolving Remaining ..." and the titles after it show at
/// most, once there is nothing left to work out.
pub const AFTER: Duration = Duration::from_millis(800);

/// A title's key in the original's strings and its English words.
pub type Words = (&'static str, &'static str);

/// What the screen says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Title {
    /// `PROCTURN`, on a screen of its own with nothing under it.
    Processing,
    /// A step's title, with the player and the computer empires still to
    /// finish it under it: all of them, or none.
    Step { words: Words, computers_busy: bool },
    /// The combat scheduler's "Resolving Remaining ...".
    Resolving,
}

const fn step(key: &'static str, words: &'static str, computers_busy: bool) -> Title {
    Title::Step {
        words: (key, words),
        computers_busy,
    }
}

/// The titles before the battles, and for how many milliseconds each shows.
/// In the original the count is red for the first moments of a step, when
/// the step takes that long.
const BEFORE: [(Title, u64); 6] = [
    (Title::Processing, 120),
    (step("GWTITLE3", "Empire Turn Commands", true), 50),
    (step("GWTITLE3", "Empire Turn Commands", false), 30),
    (step("GWTITLE2", "Receiving Command Keys", false), 80),
    (step("GWTITLE4", "Space Combat", true), 40),
    (step("GWTITLE4", "Space Combat", false), 40),
];

/// "Resolving Remaining Space Combats", at the least, in a turn with battles.
const RESOLVING: u64 = 160;

/// The titles after the battles. "Waiting for Empires" is what the original
/// has for a step without a title (`gcbtInit`).
const LAST: [(Title, u64); 4] = [
    (step("GWTITLE5", "Space Bombardment", false), 80),
    (step("GWWAITNG", "Waiting for Empires", false), 40),
    (step("GWTITLE6", "Ground Combat", false), 80),
    (step("GWTITLE7", "Aging Galaxy", false), 80),
];

/// The step the turn is at when its last panel is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Next {
    /// The bombardments, then the rest.
    #[default]
    Bombardment,
    /// The ground battles are over.
    GroundOver,
    /// One of the player's phases comes: no title.
    Phase,
}

fn total(titles: &[(Title, u64)]) -> u64 {
    titles.iter().map(|t| t.1).sum()
}

/// The title `ms` into `titles`, or `None` past their end.
fn at(titles: &[(Title, u64)], ms: u64) -> Option<Title> {
    let mut end = 0;
    titles.iter().find_map(|(title, long)| {
        end += long;
        (ms < end).then_some(*title)
    })
}

/// How long the titles still show once the turn is played, `since` END TURN.
pub fn left(since: Duration, battles: bool) -> Duration {
    let least = total(&BEFORE) + if battles { RESOLVING } else { 0 };
    let before = Duration::from_millis(least).saturating_sub(since);
    before + Duration::from_millis(total(&LAST))
}

/// The title to show: `since` END TURN, for the turn's own titles, and with
/// `left` to go, once that is known.
pub fn title(since: Option<Duration>, left: Option<Duration>, next: Next) -> Title {
    let ms = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
    let last = match next {
        Next::Bombardment => &LAST[..],
        Next::GroundOver => &LAST[2..],
        Next::Phase => &[],
    };
    let into = left.and_then(|left| total(last).checked_sub(ms(left)));
    into.and_then(|into| at(last, into))
        .or_else(|| at(&BEFORE, ms(since?)))
        .unwrap_or(Title::Resolving)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The titles of a turn that takes `played` milliseconds, and its length.
    fn shown(played: u64, battles: bool) -> (Vec<&'static str>, u64) {
        let ms = Duration::from_millis;
        let end = played + left(ms(played), battles).as_millis() as u64;
        let mut out = Vec::new();
        for now in 0..end {
            let left = (now >= played).then(|| ms(end - now));
            let words = match title(Some(ms(now)), left, Next::Bombardment) {
                Title::Processing => "Processing",
                Title::Step { words, .. } => words.1,
                Title::Resolving => "Resolving",
            };
            if out.last() != Some(&words) {
                out.push(words);
            }
        }
        (out, end)
    }

    const ALL: [&str; 9] = [
        "Processing",
        "Empire Turn Commands",
        "Receiving Command Keys",
        "Space Combat",
        "Resolving",
        "Space Bombardment",
        "Waiting for Empires",
        "Ground Combat",
        "Aging Galaxy",
    ];

    #[test]
    fn a_turn_shows_every_title_in_order() {
        for played in [0, 100, 359, 360, 500, 3000] {
            assert_eq!(shown(played, true).0, ALL, "{played} ms");
        }
    }

    #[test]
    fn a_quick_turn_without_battles_resolves_none() {
        let mut quiet = ALL.to_vec();
        quiet.remove(4);
        assert_eq!(shown(50, false).0, quiet);
        // One still being played at the end of the first titles might.
        assert_eq!(shown(500, false).0, ALL);
    }

    #[test]
    fn no_turn_takes_longer_for_its_titles() {
        for played in 0..2000 {
            let (after, battles) = (AFTER.as_millis() as u64, played % 2 == 0);
            let left = left(Duration::from_millis(played), battles);
            assert!(left <= AFTER, "{played} ms");
            assert!(played < 520 || left.as_millis() as u64 == total(&LAST));
            assert!(total(&LAST) < after);
        }
    }

    #[test]
    fn a_phase_of_the_players_comes_without_a_title() {
        let ms = Duration::from_millis;
        for left in [1, 100, 279, 800] {
            assert_eq!(title(None, Some(ms(left)), Next::Phase), Title::Resolving);
        }
        let bombs = title(None, Some(ms(280)), Next::Bombardment);
        assert!(matches!(bombs, Title::Step { words, .. } if words.0 == "GWTITLE5"));
        // After the ground battles only those from theirs on.
        assert_eq!(
            title(None, Some(ms(161)), Next::GroundOver),
            Title::Resolving
        );
        let ground = title(None, Some(ms(160)), Next::GroundOver);
        assert!(matches!(ground, Title::Step { words, .. } if words.0 == "GWTITLE6"));
    }
}
