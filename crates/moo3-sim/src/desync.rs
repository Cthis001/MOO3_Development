//! Desync detection (plan 4.2): compare two machines' state hashes after a
//! turn, say where they differ, and keep the last few turns' hashes so a
//! late report can still be checked.
//!
//! See `docs/design/multiplayer-protocol.md`, "State hash and desync
//! repair". Repair (the host's save sent to the machines that differ) is
//! the network layer's job (4.3, 4.6).

use crate::state::StateHash;
use crate::CommandBuffer;
use std::collections::VecDeque;
use std::fmt::Write as _;

/// Where two hashes of the same turn differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    pub turn: u32,
    /// Subsystems whose hashes differ, in hash order. A part only one side
    /// has counts as different.
    pub parts: Vec<&'static str>,
    /// Empire slots whose hashes differ; a slot only one side has counts.
    pub empires: Vec<usize>,
    /// Random numbers each side drew in the turn, when they differ.
    pub draws: Option<(u64, u64)>,
}

/// Compare a local and a remote hash of `turn`; `None` when they match.
pub fn compare(turn: u32, local: &StateHash, remote: &StateHash) -> Option<Divergence> {
    if local == remote {
        return None;
    }
    let mut parts = Vec::new();
    for (name, v) in &local.parts {
        let theirs = remote.parts.iter().find(|(n, _)| n == name).map(|p| p.1);
        if theirs != Some(*v) {
            parts.push(*name);
        }
    }
    for (name, _) in &remote.parts {
        if !local.parts.iter().any(|(n, _)| n == name) {
            parts.push(*name);
        }
    }
    let n = local.empires.len().max(remote.empires.len());
    let empires = (0..n)
        .filter(|&i| local.empires.get(i) != remote.empires.get(i))
        .collect();
    let draws = (local.draws != remote.draws).then_some((local.draws, remote.draws));
    Some(Divergence {
        turn,
        parts,
        empires,
        draws,
    })
}

/// The last few turns' hashes on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashHistory {
    keep: usize,
    turns: VecDeque<(u32, StateHash)>,
}

impl HashHistory {
    /// Keep `keep` turns (at least one).
    pub fn new(keep: usize) -> Self {
        Self {
            keep: keep.max(1),
            turns: VecDeque::new(),
        }
    }

    /// Record the hash after `turn`, dropping the oldest beyond the limit.
    /// A turn recorded again replaces the old hash.
    pub fn record(&mut self, turn: u32, hash: StateHash) {
        self.turns.retain(|(t, _)| *t != turn);
        self.turns.push_back((turn, hash));
        while self.turns.len() > self.keep {
            self.turns.pop_front();
        }
    }

    pub fn get(&self, turn: u32) -> Option<&StateHash> {
        self.turns.iter().find(|(t, _)| *t == turn).map(|(_, h)| h)
    }

    /// Check a remote hash against ours for the same turn. `Err` when this
    /// machine no longer has (or never had) that turn.
    pub fn check(&self, turn: u32, remote: &StateHash) -> Result<Option<Divergence>, u32> {
        let local = self.get(turn).ok_or(turn)?;
        Ok(compare(turn, local, remote))
    }

    /// Turns held, oldest first.
    pub fn turns(&self) -> impl Iterator<Item = u32> + '_ {
        self.turns.iter().map(|(t, _)| *t)
    }
}

/// What both sides write to a local folder on a desync so the bug can be
/// replayed: the hashes, where they differ, and the turn's orders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesyncReport {
    /// Identifies the build, so the report is replayed with the same code.
    pub build: String,
    pub seed: u64,
    pub divergence: Divergence,
    pub local: StateHash,
    pub remote: StateHash,
    /// Every empire's orders for the turn, as applied.
    pub orders: Vec<CommandBuffer>,
}

impl DesyncReport {
    /// A plain-text report.
    pub fn render(&self) -> String {
        let d = &self.divergence;
        let mut s = String::new();
        let _ = writeln!(s, "desync after turn {}", d.turn);
        let _ = writeln!(s, "build {}", self.build);
        let _ = writeln!(s, "seed {}", self.seed);
        let _ = writeln!(
            s,
            "full hash: local {:016x}, remote {:016x}",
            self.local.full, self.remote.full
        );
        if let Some((a, b)) = d.draws {
            let _ = writeln!(s, "random draws: local {a}, remote {b}");
        }
        for name in &d.parts {
            let get = |h: &StateHash| {
                h.parts
                    .iter()
                    .find(|(n, _)| n == name)
                    .map_or("missing".to_owned(), |(_, v)| format!("{v:016x}"))
            };
            let _ = writeln!(
                s,
                "part {name}: local {}, remote {}",
                get(&self.local),
                get(&self.remote)
            );
        }
        for &i in &d.empires {
            let get = |h: &StateHash| {
                h.empires
                    .get(i)
                    .map_or("missing".to_owned(), |v| format!("{v:016x}"))
            };
            let _ = writeln!(
                s,
                "empire {i}: local {}, remote {}",
                get(&self.local),
                get(&self.remote)
            );
        }
        for b in &self.orders {
            let _ = writeln!(s, "orders {:?} turn {}:", b.issuer, b.turn);
            for c in &b.commands {
                let _ = writeln!(s, "  {c:?}");
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(parts: &[(&'static str, u64)], empires: &[u64], draws: u64) -> StateHash {
        StateHash {
            full: parts.iter().map(|p| p.1).sum::<u64>() + empires.iter().sum::<u64>() + draws,
            parts: parts.to_vec(),
            empires: empires.to_vec(),
            draws,
        }
    }

    #[test]
    fn names_what_differs() {
        let a = hash(&[("galaxy", 1), ("empires", 2), ("fog", 3)], &[5, 6], 10);
        assert_eq!(compare(4, &a, &a.clone()), None);
        let b = hash(
            &[("galaxy", 1), ("empires", 9), ("fleets", 3)],
            &[5, 7, 8],
            11,
        );
        let d = compare(4, &a, &b).unwrap();
        assert_eq!(d.turn, 4);
        assert_eq!(d.parts, ["empires", "fog", "fleets"]);
        assert_eq!(d.empires, [1, 2]);
        assert_eq!(d.draws, Some((10, 11)));
    }

    #[test]
    fn history_keeps_the_last_turns() {
        let mut h = HashHistory::new(2);
        for t in 1..=3 {
            h.record(t, hash(&[("galaxy", u64::from(t))], &[], 0));
        }
        assert_eq!(h.turns().collect::<Vec<_>>(), [2, 3]);
        assert_eq!(h.check(1, &hash(&[], &[], 0)), Err(1));
        assert_eq!(h.check(3, &hash(&[("galaxy", 3)], &[], 0)), Ok(None));
        let d = h
            .check(2, &hash(&[("galaxy", 5)], &[], 0))
            .unwrap()
            .unwrap();
        assert_eq!(d.parts, ["galaxy"]);
    }
}
