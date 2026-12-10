//! Shared primitives used by every other crate.
//!
//! This crate must stay free of game rules, file I/O and anything
//! rendering-related so it can be used from tests, tools and any future
//! frontend alike.

pub mod id;
pub mod math;
pub mod rng;

pub use id::{EmpireId, StarId};
pub use math::Vec2;
pub use rng::GameRng;
