//! How the game ends (plan item 5.7). See
//! `docs/reverse-engineering/victory.md`.
//!
//! Three ways to win, each switched on by the game's settings: the last
//! empire standing (conquest), knowing all five Antaran technologies, and
//! being elected president of the Orion Senate. An empire with no planets
//! left dies.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4ae100: How many empires are left.

use moo3_core::{EmpireId, StableHash, StateHasher};

/// What a win was for (`0x4ae400`'s kind, the setting at game `+0x30 +
/// kind`).
pub mod kind {
    pub const CONQUEST: u8 = 0;
    pub const ANTARAN: u8 = 1;
    pub const DIPLOMATIC: u8 = 2;
}

/// Why an empire died (`0x4ae1b0`'s reason, kept at `0x9c04ac` when it is
/// the local player's).
pub mod reason {
    /// It resigned.
    pub const RESIGNED: u8 = 0;
    /// It has no planets left, and its capital went the way the empire's
    /// `+0x88` tells ([`crate::breakaway::reason`]).
    pub const CONQUERED: u8 = 0;
    pub const REVOLT: u8 = 1;
    pub const DEPOPULATED: u8 = 2;
    /// It went bankrupt (its planets broke away first).
    pub const BANKRUPT: u8 = 3;
}

/// The game's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    /// `None` when nobody is left to win (`0x6b4050` gives -1).
    pub winner: Option<EmpireId>,
    /// See [`kind`].
    pub kind: u8,
    /// The turn it was decided on.
    pub turn: u32,
}

/// One empire's death.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Death {
    pub empire: EmpireId,
    /// See [`reason`].
    pub reason: u8,
    pub turn: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Victory {
    /// By [`kind`]: whether that win ends the game.
    pub enabled: [bool; 3],
    /// Set once a win is decided. The original ends the game there; a
    /// later win in the same turn replaces it, as `0x4ae400` does.
    pub outcome: Option<Outcome>,
    /// Who died and when, in order.
    pub deaths: Vec<Death>,
}

impl Default for Victory {
    fn default() -> Self {
        Self {
            enabled: [true; 3],
            outcome: None,
            deaths: Vec::new(),
        }
    }
}

impl StableHash for Victory {
    fn stable_hash(&self, h: &mut StateHasher) {
        for e in self.enabled {
            h.bool(e);
        }
        match self.outcome {
            Some(o) => {
                h.bool(true);
                match o.winner {
                    Some(w) => {
                        h.bool(true);
                        h.value(&w);
                    }
                    None => h.bool(false),
                }
                h.u8(o.kind);
                h.u32(o.turn);
            }
            None => h.bool(false),
        }
        h.u64(self.deaths.len() as u64);
        for d in &self.deaths {
            h.value(&d.empire);
            h.u8(d.reason);
            h.u32(d.turn);
        }
    }
}

impl Victory {
    /// `0x4ae400`: a win of `kind` for `winner`, if the settings allow it.
    /// Returns whether it counted.
    pub fn win(&mut self, winner: Option<EmpireId>, kind: u8, turn: u32) -> bool {
        if !self
            .enabled
            .get(usize::from(kind))
            .copied()
            .unwrap_or(false)
        {
            return false;
        }
        self.outcome = Some(Outcome { winner, kind, turn });
        true
    }

    /// The game is over.
    pub fn over(&self) -> bool {
        self.outcome.is_some()
    }
}

/// `0x6b4050`: the only empire left, or `None` when there are none or
/// several.
pub fn last_standing(alive: &[(EmpireId, bool)]) -> Option<EmpireId> {
    let mut left = alive.iter().filter(|(_, a)| *a).map(|(id, _)| *id);
    match (left.next(), left.next()) {
        (Some(id), None) => Some(id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_win_needs_its_setting() {
        let mut v = Victory {
            enabled: [true, false, true],
            ..Default::default()
        };
        assert!(!v.win(Some(EmpireId(1)), kind::ANTARAN, 3));
        assert!(!v.over());
        assert!(v.win(Some(EmpireId(2)), kind::DIPLOMATIC, 4));
        assert_eq!(v.outcome.unwrap().winner, Some(EmpireId(2)));
        assert!(v.win(None, kind::CONQUEST, 4));
        assert_eq!(v.outcome.unwrap().kind, kind::CONQUEST);
    }

    #[test]
    fn last_standing_needs_exactly_one() {
        let e = |i, a| (EmpireId(i), a);
        assert_eq!(last_standing(&[e(0, false), e(1, true)]), Some(EmpireId(1)));
        assert_eq!(last_standing(&[e(0, true), e(1, true)]), None);
        assert_eq!(last_standing(&[e(0, false)]), None);
    }
}
