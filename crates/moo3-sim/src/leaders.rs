//! Leaders (plan 3.11). So far the entourage: up to four leaders an empire
//! hires by chance, who change its modifiers while they stay.
//!
//! See `docs/reverse-engineering/leaders.md`.

use crate::modifiers::Entry;
use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StateHasher};

/// Entourage places an empire has (empire `+0x23c`, four leader jobs).
pub const PLACES: usize = 4;

/// One entourage leader the game offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntourageRule {
    pub name: String,
    pub modifiers: Vec<Entry>,
    pub min_luck: i64,
    pub max_luck: i64,
}

/// The entourage tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeaderRules {
    /// The chance of hiring in a turn by places taken, as the original
    /// compares it: `round(chance × 1000)` against a roll in `0..1000`.
    pub hire_per_mille: [i64; PLACES],
    pub entourage: Vec<EntourageRule>,
}

impl LeaderRules {
    pub fn from_data(d: &moo3_data::rules::LeaderRules) -> Self {
        let mut hire_per_mille = [0; PLACES];
        for (out, p) in hire_per_mille.iter_mut().zip(d.hire_chance) {
            *out = (crate::modifiers::fixed_from_f64(p) * Fixed::from_int(1000)).round();
        }
        Self {
            hire_per_mille,
            entourage: d
                .entourage
                .iter()
                .map(|l| EntourageRule {
                    name: l.name.clone(),
                    modifiers: l.modifiers.iter().filter_map(Entry::from_data).collect(),
                    min_luck: l.min_luck,
                    max_luck: l.max_luck,
                })
                .collect(),
        }
    }
}

/// A leader in an empire's entourage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entourage {
    /// Its row in [`LeaderRules::entourage`].
    pub leader: u16,
    /// Turns it has left (leader `+0x06`, its "luck"); it leaves when this
    /// drops below 0.
    pub luck: i64,
}

impl StableHash for Entourage {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(u32::from(self.leader));
        h.i64(self.luck);
    }
}

/// Which empires have ever hired each entourage leader (bit `n` for empire
/// `n`, kept on each leader of the original's table): an empire hires a
/// leader at most once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hired(pub Vec<u32>);

impl StableHash for Hired {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.0.len() as u64);
        for v in &self.0 {
            h.u32(*v);
        }
    }
}

/// The modifiers an entourage gives (each leader's slot 24, `0x68e9e0`).
pub fn modifiers(rules: &LeaderRules, entourage: &[Option<Entourage>; PLACES]) -> Vec<Entry> {
    entourage
        .iter()
        .flatten()
        .filter_map(|e| rules.entourage.get(usize::from(e.leader)))
        .flat_map(|r| r.modifiers.iter().copied())
        .collect()
}

/// Start of an empire's turn (slot 44): each entourage leader's job
/// (`0x68f970`) ages it a turn (`0x68e800`), and one whose luck runs out
/// leaves.
pub fn age(entourage: &mut [Option<Entourage>; PLACES]) {
    for place in entourage.iter_mut().rev() {
        if let Some(e) = place {
            e.luck -= 1;
            if e.luck < 0 {
                *place = None;
            }
        }
    }
}

/// End of an empire's turn (slot 335, `0x673250`): with a free place, a
/// chance by places taken to hire a leader (slot 342, `0x673340`).
pub fn maybe_hire(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    entourage: &mut [Option<Entourage>; PLACES],
    rng: &mut GameRng,
) {
    let taken = entourage.iter().flatten().count();
    let Some(&chance) = rules.hire_per_mille.get(taken) else {
        return;
    };
    if rng.range_i64(0, 1000) >= chance {
        return;
    }
    let Some(index) = pick(rules, hired, empire, rng) else {
        return;
    };
    // The first free place (`0x673340` walks them from the last).
    let Some(place) = entourage.iter_mut().find(|p| p.is_none()) else {
        return;
    };
    let r = &rules.entourage[index];
    *place = Some(Entourage {
        leader: index as u16,
        luck: rng.range_i64(r.min_luck, r.max_luck),
    });
}

/// Pick an entourage leader the empire has not had (`0x691da0`): a roll
/// among the ones left, then mark it hired. The original rolls its luck
/// here too and drops it; that roll is kept so the draws match.
fn pick(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    rng: &mut GameRng,
) -> Option<usize> {
    let bit = 1u32.checked_shl(empire.0)?;
    if hired.0.len() < rules.entourage.len() {
        hired.0.resize(rules.entourage.len(), 0);
    }
    let free: Vec<usize> = (0..rules.entourage.len())
        .filter(|&i| hired.0[i] & bit == 0)
        .collect();
    if free.is_empty() {
        return None;
    }
    let i = free[rng.range_i64(0, free.len() as i64) as usize];
    hired.0[i] |= bit;
    let r = &rules.entourage[i];
    rng.range_i64(r.min_luck, r.max_luck);
    Some(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> LeaderRules {
        LeaderRules {
            hire_per_mille: [1000, 1000, 1000, 0],
            entourage: (0..5)
                .map(|i| EntourageRule {
                    name: format!("L{i}"),
                    modifiers: Vec::new(),
                    min_luck: 2,
                    max_luck: 3,
                })
                .collect(),
        }
    }

    #[test]
    fn hires_up_to_the_chances_and_never_twice() {
        let r = rules();
        let mut hired = Hired::default();
        let mut e = [None; PLACES];
        let mut rng = GameRng::new(7);
        for _ in 0..5 {
            maybe_hire(&r, &mut hired, EmpireId(1), &mut e, &mut rng);
        }
        // The fourth place has no chance.
        assert_eq!(e.iter().flatten().count(), 3);
        let mut ids: Vec<_> = e.iter().flatten().map(|x| x.leader).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 3);
        assert!(e.iter().flatten().all(|x| x.luck == 2));
        assert_eq!(hired.0.iter().filter(|&&b| b & 2 != 0).count(), 3);
        // Leaders leave once their luck drops below 0.
        age(&mut e);
        age(&mut e);
        assert_eq!(e.iter().flatten().count(), 3);
        age(&mut e);
        assert_eq!(e.iter().flatten().count(), 0);
        // Only two leaders are left for this empire.
        for _ in 0..5 {
            maybe_hire(&r, &mut hired, EmpireId(1), &mut e, &mut rng);
        }
        assert_eq!(e.iter().flatten().count(), 2);
    }
}
