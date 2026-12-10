//! The game simulation.
//!
//! Everything that decides what happens in a game lives here and runs
//! without a window. A frontend (whatever graphics library is eventually
//! chosen) reads [`GameState`] to draw it and submits orders back; it never
//! mutates the state directly.

pub mod galaxy;
pub mod state;

pub use galaxy::{Galaxy, GalaxyConfig, Star};
pub use state::{GameState, TurnReport};
