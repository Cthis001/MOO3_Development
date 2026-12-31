//! Which version of the game is played: the original's rules, or version
//! 1.3 with the changes of plan section 10. The player picks it on the main
//! menu, a game keeps the one it began with, and in a network game everyone
//! plays the host's.
//!
//! A rule that 1.3 changes asks [`crate::GameState::edition`] (or
//! [`crate::GalaxyConfig::edition`] while the galaxy is made) and leaves the
//! original's way untouched: `docs/decisions/save-format.md`, "The game's
//! version". This is not [`crate::PastRules`], which is about faults of
//! earlier builds of the port.

/// The version a game is played by.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum Edition {
    /// As the original plays, its faults too.
    #[default]
    Original,
    /// Version 1.3.
    V1_3,
}

impl Edition {
    pub const ALL: [Edition; 2] = [Edition::Original, Edition::V1_3];

    /// Whether the original's rules are played.
    pub fn is_original(&self) -> bool {
        *self == Edition::Original
    }

    /// Its number in saves and messages.
    pub fn code(self) -> u8 {
        match self {
            Edition::Original => 0,
            Edition::V1_3 => 1,
        }
    }

    pub fn from_code(code: u8) -> Option<Edition> {
        Edition::ALL.into_iter().find(|e| e.code() == code)
    }

    /// Its name in the settings file and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            Edition::Original => "original",
            Edition::V1_3 => "1.3",
        }
    }

    pub fn from_key(key: &str) -> Option<Edition> {
        let key = key.trim();
        Edition::ALL
            .into_iter()
            .find(|e| e.key().eq_ignore_ascii_case(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controller, EmpireSetup, GalaxyConfig, GameState};

    fn game(edition: Edition) -> GameState {
        let config = GalaxyConfig {
            edition,
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        GameState::with_empires(4, &config, &setups)
    }

    #[test]
    fn names_and_numbers_read_back() {
        for e in Edition::ALL {
            assert_eq!(Edition::from_code(e.code()), Some(e));
            assert_eq!(Edition::from_key(e.key()), Some(e));
        }
        assert_eq!(Edition::default(), Edition::Original);
        assert_eq!(Edition::from_key("2.0"), None);
        assert_eq!(Edition::from_code(9), None);
    }

    /// Two machines that play by other versions part at once, and are told by
    /// the part of the hash that has the game's own figures.
    #[test]
    fn the_version_counts_in_the_hash() {
        let (old, new) = (game(Edition::Original), game(Edition::V1_3));
        assert_eq!(
            (old.edition, new.edition),
            (Edition::Original, Edition::V1_3)
        );
        let (a, b) = (old.state_hash(), new.state_hash());
        assert_ne!(a.full, b.full);
        let parts = a.parts.iter().zip(&b.parts).filter(|(a, b)| a != b);
        let parts: Vec<_> = parts.map(|(a, _)| a.0).collect();
        assert_eq!(parts, [crate::state::HASH_PARTS[0]]);
    }

    /// A game keeps its version through its turns and a stored state, and one
    /// of the original's is stored without a word of it, as builds before 1.3
    /// stored theirs.
    #[test]
    fn a_stored_state_keeps_the_version() {
        for edition in Edition::ALL {
            let first = game(edition);
            let mut state = first.clone();
            state.advance(&[]);
            assert_eq!(state.edition, edition);
            let bytes = state.to_snapshot().unwrap();
            assert_eq!(GameState::from_snapshot(&bytes, &first).unwrap(), state);
            let named = rmp_serde::to_vec_named(&state).unwrap();
            // Its length goes before a word: "expedition" is another.
            let told = named.windows(8).any(|w| w == b"\xa7edition");
            assert_eq!(told, !edition.is_original());
        }
    }
}
