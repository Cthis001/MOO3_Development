//! Commit hashes for turn orders, and the ids compared in the handshake.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4a6190: Builds the local player's encrypted order buffer (EPCMDBUF, zlib then XOR key); the
//   port commits a SHA-256 hash instead (turn-and-multiplayer.md).

use crate::message::Digest;
use crate::sha256::{sha256, Sha256};
use moo3_sim::CommandBuffer;

/// `SHA-256(encode(buffer) || salt)`: sent before the orders themselves, so
/// no one can change their orders after seeing anyone else's.
pub fn commit_hash(buffer: &CommandBuffer, salt: &Digest) -> Digest {
    let mut h = Sha256::new();
    h.update(&buffer.encode());
    h.update(salt);
    h.finish()
}

/// Whether revealed orders and salt match a commit.
pub fn reveal_matches(commit: &Digest, buffer: &CommandBuffer, salt: &Digest) -> bool {
    commit_hash(buffer, salt) == *commit
}

/// A fresh salt. It only has to be unguessable by the other players before
/// the reveal: the standard library's randomly keyed hasher (seeded from
/// the operating system) and the clock are mixed through SHA-256. Never
/// used by the sim.
pub fn new_salt() -> Digest {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha256::new();
    for i in 0..4u64 {
        let mut k = RandomState::new().build_hasher();
        k.write_u64(i);
        h.update(&k.finish().to_le_bytes());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    h.update(&now.to_le_bytes());
    h.update(&COUNT.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    h.update(&std::process::id().to_le_bytes());
    h.finish()
}

/// The build id sent in `Hello`: the sim code is part of the protocol, so
/// two builds must not play together. `text` names the build (version and
/// source revision).
pub fn build_id(text: &str) -> Digest {
    sha256(text.as_bytes())
}

/// The data id sent in `Hello`: a hash of the rule files read from the
/// player's own install, by name and contents, in the order given.
pub fn data_id<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Digest {
    let mut h = Sha256::new();
    for (name, bytes) in files {
        h.update(&(name.len() as u64).to_le_bytes());
        h.update(name.as_bytes());
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::EmpireId;
    use moo3_sim::{Command, Issuer};

    #[test]
    fn commits_bind_orders_and_salt() {
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(1)), 4);
        b.push(Command::Resign);
        let salt = new_salt();
        let c = commit_hash(&b, &salt);
        assert!(reveal_matches(&c, &b, &salt));
        assert!(!reveal_matches(&c, &b, &new_salt()));
        let mut other = b.clone();
        other.turn = 5;
        assert!(!reveal_matches(&c, &other, &salt));
        assert_ne!(new_salt(), new_salt());
    }

    #[test]
    fn data_ids_see_names_and_contents() {
        let a = data_id([("a", &b"xy"[..]), ("b", &b"z"[..])]);
        assert_eq!(a, data_id([("a", &b"xy"[..]), ("b", &b"z"[..])]));
        assert_ne!(a, data_id([("a", &b"x"[..]), ("b", &b"yz"[..])]));
        assert_ne!(a, data_id([("b", &b"z"[..]), ("a", &b"xy"[..])]));
    }
}
