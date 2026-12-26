//! The whole state of a game as bytes, so that a save opens without every
//! turn being played again (`docs/decisions/save-format.md`, "Stored
//! states").
//!
//! The bytes name every field and every choice of an enum (MessagePack with
//! names, deflated), and a state read from them must give the very same
//! bytes again. So a build whose state is laid out another way, with a field
//! more, less or renamed, cannot take them for its own: it says so, and the
//! save is played again from its orders, which always works. Nothing here has
//! to be kept readable when the state changes.
//!
//! The rules are not in it: they come from the install, by the game's
//! start.

use crate::GameState;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};

/// The most a stored state may unpack to: far over any game's, so a damaged
/// or made-up file cannot fill the memory.
const MOST: u64 = 1 << 28;

impl GameState {
    fn named(&self) -> Result<Vec<u8>, String> {
        rmp_serde::to_vec_named(self).map_err(|e| e.to_string())
    }

    /// The state between two turns, but for the rules it is played by.
    pub fn to_snapshot(&self) -> Result<Vec<u8>, String> {
        let mut out = ZlibEncoder::new(Vec::new(), Compression::fast());
        out.write_all(&self.named()?).map_err(|e| e.to_string())?;
        out.finish().map_err(|e| e.to_string())
    }

    /// The state [`Self::to_snapshot`] gave, with the rules of `first`, the
    /// same game's first state. An error means that a build with another state
    /// wrote it, or that it is damaged. That it is the right state its
    /// [`GameState::state_hash`] tells.
    pub fn from_snapshot(bytes: &[u8], first: &GameState) -> Result<Self, String> {
        let mut named = Vec::new();
        ZlibDecoder::new(bytes)
            .take(MOST)
            .read_to_end(&mut named)
            .map_err(|e| e.to_string())?;
        let mut state: GameState = rmp_serde::from_slice(&named).map_err(|e| e.to_string())?;
        // A field these bytes lack can be read as empty, and one the state
        // lacks is passed over: neither gives the same bytes back.
        if state.named()? != named {
            return Err("a build with another state wrote it".into());
        }
        state.races.clone_from(&first.races);
        state.fleet_rules.clone_from(&first.fleet_rules);
        state.skip = first.skip;
        state.name_peoples();
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controller, EmpireSetup, GalaxyConfig};

    fn played() -> GameState {
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
        for _ in 0..5 {
            state.advance(&[]);
        }
        state
    }

    fn deflated(named: &[u8]) -> Vec<u8> {
        let mut out = ZlibEncoder::new(Vec::new(), Compression::fast());
        out.write_all(named).unwrap();
        out.finish().unwrap()
    }

    /// The state's bytes with a field called something else.
    fn renamed(state: &GameState, field: &str, to: &str) -> Vec<u8> {
        assert_eq!(field.len(), to.len());
        let named = state.named().unwrap();
        // A name is its length and its letters.
        let key = |f: &str| [&[0xa0 | f.len() as u8], f.as_bytes()].concat();
        let (from, to) = (key(field), key(to));
        let mut out = Vec::new();
        let mut at = 0;
        while at < named.len() {
            if named[at..].starts_with(&from) {
                out.extend(&to);
                at += from.len();
            } else {
                out.push(named[at]);
                at += 1;
            }
        }
        assert_ne!(out, named, "no field {field}");
        deflated(&out)
    }

    #[test]
    fn a_state_comes_back_as_it_was() {
        let state = played();
        let first = played();
        let bytes = state.to_snapshot().unwrap();
        assert_eq!(GameState::from_snapshot(&bytes, &first).unwrap(), state);
    }

    /// As from a build whose state has another field: one that must be there,
    /// one that may be empty, and one this build does not know.
    #[test]
    fn a_state_laid_out_another_way_is_refused() {
        let state = played();
        for (field, to) in [("draws", "drawn"), ("ruler", "rules")] {
            let bytes = renamed(&state, field, to);
            assert!(GameState::from_snapshot(&bytes, &state).is_err(), "{field}");
        }
        // The state is a map: one more entry in it, at the end.
        let mut named = state.named().unwrap();
        assert_eq!(named[0], 0xde, "a map of more than 15 fields");
        named[2] += 1;
        named.extend([0xa3, b'n', b'e', b'w', 7]);
        let told = GameState::from_snapshot(&deflated(&named), &state).unwrap_err();
        assert!(told.contains("another state"), "{told}");
    }
}
