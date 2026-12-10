//! The computer players.
//!
//! The AI runs inside the simulation on every machine, from the state at the
//! start of the turn, and produces the same [`Command`]s a person would.
//! Its orders never cross the network. It must be deterministic: random
//! choices come from `state.rng(streams::AI, empire)`.

use moo3_core::EmpireId;

use crate::command::Command;
use crate::state::GameState;

/// This turn's orders for an AI empire. Nothing to decide yet; grows with
/// the systems it can act on (plan 5.x).
pub fn orders(_state: &GameState, _empire: EmpireId) -> Vec<Command> {
    Vec::new()
}
