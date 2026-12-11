//! A stable hash of game state, for desync detection and tests.
//!
//! `std::hash` is not suitable: its default hasher is randomly keyed per
//! process and its algorithm may change between Rust releases. This is
//! 64-bit FNV-1a, fixed forever, fed with values in a defined byte order.
//! It is not a cryptographic hash; the network layer hashes the canonical
//! save bytes with SHA-256 when it needs one (see
//! `docs/design/multiplayer-protocol.md`).

use crate::fixed::Fixed;
use crate::id::{EmpireId, ShipId, StarId, TaskForceId};
use crate::math::Vec2;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone)]
pub struct StateHasher(u64);

impl Default for StateHasher {
    fn default() -> Self {
        Self(OFFSET)
    }
}

impl StateHasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(PRIME);
        }
    }

    pub fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }

    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn i64(&mut self, v: i64) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }

    /// Length-prefixed, so `("ab", "c")` and `("a", "bc")` differ.
    pub fn str(&mut self, v: &str) {
        self.u64(v.len() as u64);
        self.bytes(v.as_bytes());
    }

    pub fn value<T: StableHash + ?Sized>(&mut self, v: &T) {
        v.stable_hash(self);
    }

    pub fn finish(&self) -> u64 {
        self.0
    }
}

/// Feeds a value into a [`StateHasher`] in a fixed, platform-independent
/// order. Implementations must include every field that affects the game.
pub trait StableHash {
    fn stable_hash(&self, h: &mut StateHasher);
}

impl StableHash for Fixed {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.i64(self.raw());
    }
}

impl StableHash for Vec2 {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.x);
        h.value(&self.y);
    }
}

impl StableHash for StarId {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.0);
    }
}

impl StableHash for EmpireId {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.0);
    }
}

impl StableHash for ShipId {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.0);
    }
}

impl StableHash for TaskForceId {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.0);
    }
}

impl<T: StableHash> StableHash for [T] {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.len() as u64);
        for v in self {
            v.stable_hash(h);
        }
    }
}

impl<T: StableHash> StableHash for Vec<T> {
    fn stable_hash(&self, h: &mut StateHasher) {
        self.as_slice().stable_hash(h);
    }
}

/// Hash one value.
pub fn stable_hash<T: StableHash + ?Sized>(v: &T) -> u64 {
    let mut h = StateHasher::new();
    v.stable_hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_fnv1a_vectors() {
        let mut h = StateHasher::new();
        assert_eq!(h.finish(), 0xcbf2_9ce4_8422_2325);
        h.bytes(b"a");
        assert_eq!(h.finish(), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn strings_are_length_prefixed() {
        let pair = |a: &str, b: &str| {
            let mut h = StateHasher::new();
            h.str(a);
            h.str(b);
            h.finish()
        };
        assert_ne!(pair("ab", "c"), pair("a", "bc"));
    }

    #[test]
    fn values_hash_by_content() {
        let a = vec![Fixed::ONE, Fixed::ZERO];
        let b = vec![Fixed::ZERO, Fixed::ONE];
        assert_ne!(stable_hash(&a), stable_hash(&b));
        assert_eq!(stable_hash(&a), stable_hash(&a.clone()));
    }
}
