//! Top-level game state and turn processing.

use moo3_core::GameRng;

use crate::galaxy::{Galaxy, GalaxyConfig};

/// Summary of what happened during one turn, for logs and frontends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnReport {
    pub turn: u32,
}

/// The complete state of one game. Owning everything in one place, with
/// cross-references done by id, keeps lifetimes simple and makes the whole
/// game easy to save, load and replay.
#[derive(Debug, Clone)]
pub struct GameState {
    pub seed: u64,
    pub turn: u32,
    pub galaxy: Galaxy,
    rng: GameRng,
}

impl GameState {
    pub fn new(seed: u64, config: &GalaxyConfig) -> Self {
        let mut rng = GameRng::new(seed);
        let galaxy = Galaxy::generate(config, &mut rng);
        Self {
            seed,
            turn: 0,
            galaxy,
            rng,
        }
    }

    /// Advance the game by one turn. Turn phases (economy, research,
    /// movement, combat, ...) will be added here as they are built.
    pub fn advance_turn(&mut self) -> TurnReport {
        // Keep the RNG stream moving so that later phases stay deterministic
        // relative to the turn number.
        let _ = self.rng.next_u64();
        self.turn += 1;
        TurnReport { turn: self.turn }
    }
}
