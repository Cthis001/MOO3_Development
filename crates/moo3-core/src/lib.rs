//! Shared primitives used by every other crate.
//!
//! This crate must stay free of game rules, file I/O and anything
//! rendering-related so it can be used from tests, tools and any future
//! frontend alike.

pub mod fixed;
pub mod hash;
pub mod id;
pub mod math;
pub mod rng;
pub mod trig;

pub use fixed::Fixed;
pub use hash::{stable_hash, StableHash, StateHasher};
pub use id::{EmpireId, ShipId, StarId, TaskForceId};
pub use math::Vec2;
pub use rng::GameRng;
