//! The Master's notes: which tutorial box a screen opens, and which ones
//! a player has seen (plan 5.10).
//!
//! The original keeps one list of notes for the machine's player (game
//! `+0x44`), read from `MastersNotes.txt` when a game starts
//! ([`moo3_data::rules::masters_notes`]):
//!
//! * A screen asks for its notes as it opens (`0x4ed8a0`, called by 34
//!   screens with their number). Unless notes are off, the first note in
//!   the file's order that belongs to the screen, whose turn has come
//!   (`MinTurn` at most the game's turn, game `+10`) and that has not
//!   been seen, is shown (`0x4ee2f0`), which marks it seen.
//! * Its button says NEXT when the note names a next note, else CLOSE.
//!   NEXT shows that note at once, whatever its turn and whether it was
//!   seen (`0x4ee970`). CLOSE shuts the box and asks the screen again
//!   (`0x4ee890`), so a screen's due notes follow each other anyway.
//! * DON'T SHOW MASTER'S NOTES, and the game options' Master's notes
//!   (`showMastersNotes`), turn them all off or on (`0x4ee220`).
//! * The `m` key shows the notes of the screen that asked last again, seen
//!   or not, due or not, notes off or on (`0x4ee2b0`).
//! * The save keeps each note's number and whether it was seen
//!   (`MASTERSV`, written by `0x4ed770`, read by `0x4ed810`, which skips
//!   numbers the list does not have).
//!
//! Nothing here touches the game: the notes are not hashed and change
//! nothing in a turn. Showing the box is the client's.

use moo3_data::rules::masters_notes::Note;

/// Notes whose `NextNoteID` names no note, and the one that was meant.
const MISNAMED: &[(&str, &str)] = &[("ShpF1", "ShpF2")];

/// What a shown note's button says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Next,
    Close,
}

/// The notes and what the player has seen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MastersNotes {
    notes: Vec<Note>,
    seen: Vec<bool>,
    /// All notes off (manager `+0`).
    pub off: bool,
    /// The note on screen, by number (manager `+4`).
    showing: Option<u32>,
    /// The check on the note showing was ticked, so its button says CLOSE.
    cut: bool,
    /// The game is 1.3's: the `m` key marks only what it shows as seen, and
    /// the one note whose next note the file misnames goes on to it.
    pub newer: bool,
}

impl MastersNotes {
    pub fn new(notes: Vec<Note>) -> Self {
        let seen = vec![false; notes.len()];
        Self {
            notes,
            seen,
            off: false,
            showing: None,
            cut: false,
            newer: false,
        }
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    fn index(&self, number: u32) -> Option<usize> {
        self.notes.iter().position(|n| n.number == number)
    }

    pub fn seen(&self, number: u32) -> bool {
        self.index(number).is_some_and(|i| self.seen[i])
    }

    /// The note on screen.
    pub fn showing(&self) -> Option<&Note> {
        self.showing
            .and_then(|n| self.index(n))
            .map(|i| &self.notes[i])
    }

    /// The note `screen` would show on `turn` (the original's turn
    /// number, which counts from 1), without showing it.
    pub fn due(&self, screen: u8, turn: i64) -> Option<&Note> {
        if self.off {
            return None;
        }
        self.unseen(screen, turn)
    }

    fn unseen(&self, screen: u8, turn: i64) -> Option<&Note> {
        self.notes
            .iter()
            .zip(&self.seen)
            .find(|(n, seen)| n.screen == screen && n.min_turn <= turn && !**seen)
            .map(|(n, _)| n)
    }

    /// The note NEXT goes on to, 0 for none.
    fn next_of(&self, note: &Note) -> u32 {
        let meant = MISNAMED.iter().find(|m| m.0 == note.key);
        match meant.filter(|_| self.newer && note.next == 0) {
            Some(m) => self
                .notes
                .iter()
                .find(|n| n.key == m.1)
                .map_or(0, |n| n.number),
            None => note.next,
        }
    }

    fn show(&mut self, number: u32) -> Option<&Note> {
        let i = self.index(number)?;
        self.seen[i] = true;
        self.showing = Some(number);
        self.cut = false;
        Some(&self.notes[i])
    }

    /// `screen` opens on `turn`: show its due note, if any (`0x4ed8a0`).
    pub fn open(&mut self, screen: u8, turn: i64) -> Option<&Note> {
        let number = self.due(screen, turn)?.number;
        self.show(number)
    }

    /// The `m` key: `screen`'s notes again (`0x4ee2b0`). The original shows
    /// every one of them, from the file's last to its first, whatever its
    /// turn and whether it was seen or notes are off. So the first stays up,
    /// and all count as seen, those of a later turn too (kept:
    /// `docs/original-bugs.md`). In 1.3 it shows the first that has come by
    /// `turn` and was not seen, or the first that has come, and marks only
    /// that one.
    pub fn again(&mut self, screen: u8, turn: i64) -> Option<&Note> {
        if self.newer {
            let come = |n: &&Note| n.screen == screen && n.min_turn <= turn;
            let first = || self.notes.iter().find(come);
            let number = self.unseen(screen, turn).or_else(first)?.number;
            return self.show(number);
        }
        let of = self.notes.iter().filter(|n| n.screen == screen);
        let numbers: Vec<u32> = of.map(|n| n.number).collect();
        for &number in numbers.iter().rev() {
            self.show(number);
        }
        self.show(*numbers.first()?)
    }

    /// The box's DON'T SHOW MASTER'S NOTES check (`0x4ee790`): notes off or
    /// on, and a button that said NEXT says CLOSE, or NEXT again.
    pub fn tick(&mut self, off: bool) {
        self.off = off;
        self.cut = off;
    }

    /// The shown note's button.
    pub fn button(&self) -> Option<Button> {
        self.showing().map(|n| {
            if self.next_of(n) == 0 || self.cut {
                Button::Close
            } else {
                Button::Next
            }
        })
    }

    /// NEXT: the shown note's next note, shown at once (`0x4ee970`).
    pub fn press_next(&mut self) -> Option<&Note> {
        let next = self.next_of(self.showing()?);
        self.show(next)
    }

    /// CLOSE: shut the box, then ask the same screen again on `turn`
    /// (`0x4ee890`).
    pub fn close(&mut self, turn: i64) -> Option<&Note> {
        let screen = self.showing()?.screen;
        self.showing = None;
        self.open(screen, turn)
    }

    /// What the save keeps: every note's number and whether it was seen,
    /// in the file's order (`MASTERSV`, `0x4ed770`).
    pub fn saved(&self) -> Vec<(u32, bool)> {
        self.notes
            .iter()
            .zip(&self.seen)
            .map(|(n, &s)| (n.number, s))
            .collect()
    }

    /// Take a save's flags (`0x4ed810`): numbers the list does not have
    /// are skipped.
    pub fn load_saved(&mut self, saved: &[(u32, bool)]) {
        for &(number, seen) in saved {
            if let Some(i) = self.index(number) {
                self.seen[i] = seen;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(number: u32, screen: u8, min_turn: i64, next: u32) -> Note {
        Note {
            key: format!("N{number}"),
            number,
            screen,
            size: 1,
            across: 1,
            down: 1,
            min_turn,
            next,
        }
    }

    /// Screen 4 has a chain of two (1 then 2) and one for turn 5 (3);
    /// screen 0 has one.
    fn notes() -> MastersNotes {
        MastersNotes::new(vec![
            note(1, 4, 1, 2),
            note(2, 4, 1, 0),
            note(3, 4, 5, 0),
            note(4, 0, 1, 0),
        ])
    }

    #[test]
    fn a_screen_shows_its_notes_once_in_order() {
        let mut m = notes();
        assert_eq!(m.open(4, 1).map(|n| n.number), Some(1));
        assert_eq!(m.button(), Some(Button::Next));
        assert_eq!(m.press_next().map(|n| n.number), Some(2));
        assert_eq!(m.button(), Some(Button::Close));
        // Note 3 waits for turn 5.
        assert_eq!(m.close(1), None);
        assert_eq!(m.open(4, 4), None);
        assert_eq!(m.open(4, 5).map(|n| n.number), Some(3));
        assert_eq!(m.close(5), None);
        assert_eq!(m.open(4, 9), None);
        assert!(m.seen(1) && m.seen(2) && m.seen(3) && !m.seen(4));
    }

    #[test]
    fn close_shows_the_screens_next_due_note() {
        let mut m = notes();
        m.open(4, 1);
        assert_eq!(m.close(1).map(|n| n.number), Some(2));
    }

    #[test]
    fn next_ignores_turn_and_seen() {
        let mut m = MastersNotes::new(vec![note(1, 4, 1, 2), note(2, 4, 50, 0)]);
        m.load_saved(&[(2, true)]);
        m.open(4, 1);
        assert_eq!(m.press_next().map(|n| n.number), Some(2));
    }

    #[test]
    fn off_shows_nothing() {
        let mut m = notes();
        m.off = true;
        assert_eq!(m.open(0, 1), None);
        assert!(!m.seen(4));
    }

    #[test]
    fn the_key_shows_a_screens_notes_again_and_spends_them() {
        let mut m = notes();
        m.off = true;
        assert_eq!(m.again(9, 1), None);
        assert_eq!(m.again(4, 1).map(|n| n.number), Some(1));
        // Its button follows the note, whatever the option says.
        assert_eq!(m.button(), Some(Button::Next));
        assert_eq!(m.press_next().map(|n| n.number), Some(2));
        m.off = false;
        assert_eq!(m.close(1), None);
        // Note 3 was for turn 5: it will not come by itself now.
        assert_eq!(m.open(4, 5), None);
        assert!(m.seen(3) && !m.seen(4));
        assert_eq!(m.again(4, 1).map(|n| n.number), Some(1));
    }

    #[test]
    fn the_key_marks_only_what_it_shows_in_1_3() {
        let mut m = notes();
        m.newer = true;
        m.off = true;
        assert_eq!(m.again(9, 1), None);
        // The first not seen, notes off or on.
        assert_eq!(m.again(4, 1).map(|n| n.number), Some(1));
        assert!(m.seen(1) && !m.seen(2) && !m.seen(3));
        m.off = false;
        // CLOSE or NEXT goes on to the second, and no further before its turn.
        assert_eq!(m.press_next().map(|n| n.number), Some(2));
        assert_eq!(m.close(1), None);
        assert_eq!(m.again(4, 4).map(|n| n.number), Some(1), "all seen");
        assert!(!m.seen(3));
        assert_eq!(m.close(4), None);
        // The one of turn 5 opens by itself then, or by the key.
        assert_eq!(m.clone().open(4, 5).map(|n| n.number), Some(3));
        assert_eq!(m.again(4, 5).map(|n| n.number), Some(3));
        // One that has not come yet is not spent.
        let mut later = MastersNotes::new(vec![note(3, 4, 5, 0)]);
        later.newer = true;
        assert_eq!(later.again(4, 1), None);
        assert!(!later.seen(3));
    }

    /// `ShpF1` names a next note that is not there; 1.3 goes to `ShpF2`.
    #[test]
    fn the_misnamed_note_has_its_next_in_1_3() {
        let named = |key: &str, number| Note {
            key: key.into(),
            ..note(number, 19, 1, 0)
        };
        for newer in [false, true] {
            let mut m = MastersNotes::new(vec![named("ShpF1", 30), named("ShpF2", 31)]);
            m.newer = newer;
            m.open(19, 1);
            let says = if newer { Button::Next } else { Button::Close };
            assert_eq!(m.button(), Some(says));
            let next = m.press_next().map(|n| n.number);
            assert_eq!(next, newer.then_some(31));
            if newer {
                assert_eq!(m.button(), Some(Button::Close));
                assert_eq!(m.close(1), None);
            }
        }
    }

    #[test]
    fn the_check_makes_next_close() {
        let mut m = notes();
        m.open(4, 1);
        m.tick(true);
        assert_eq!(m.button(), Some(Button::Close));
        m.tick(false);
        assert_eq!(m.button(), Some(Button::Next));
        m.tick(true);
        assert_eq!(m.close(1), None);
    }

    #[test]
    fn the_save_keeps_every_notes_flag() {
        let mut m = notes();
        m.open(0, 1);
        let saved = m.saved();
        assert_eq!(saved, vec![(1, false), (2, false), (3, false), (4, true)]);
        let mut again = notes();
        again.load_saved(&[(4, true), (60, true)]);
        assert_eq!(again.saved(), saved);
    }
}
