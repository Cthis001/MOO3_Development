//! The two sets of stars an empire keeps that trade agreements count
//! (empire `+0x35c` and `+0x39c`): systems it shares with another empire,
//! and stars one lane away where another empire has planets. How they were
//! found and checked is in `docs/reverse-engineering/diplomacy.md`,
//! "The star sets".

use moo3_core::{EmpireId, StarId};

use crate::empire::Empire;
use crate::galaxy::Galaxy;

/// Who owns each planet, star by star.
pub type Owners = Vec<Vec<Option<EmpireId>>>;

fn insert(set: &mut Vec<StarId>, star: StarId) {
    if let Err(i) = set.binary_search(&star) {
        set.insert(i, star);
    }
}

/// Star slot 38 (`0x6d5860`, from system slot 74 `0x6d9d60`): an empire
/// that gets its first planet at a star shares it with every other empire
/// that has planets there, and they with it. Nothing takes a star out
/// again.
///
/// `before` is who owned what earlier, when there were `known` empires. An
/// empire made since took its capital without that call (`0x675c00` passes
/// 0), so its home star does not count.
pub fn note_shared(empires: &mut [Empire], before: &Owners, now: &Owners, known: usize) {
    for (s, (was, now)) in before.iter().zip(now).enumerate() {
        if was == now {
            continue;
        }
        let star = StarId(s as u32);
        for (i, &owner) in now.iter().enumerate() {
            let Some(e) = owner else { continue };
            if now[..i].contains(&owner) || was.contains(&owner) {
                continue;
            }
            let index = e.0 as usize;
            if index >= known && empires.get(index).is_some_and(|m| m.home == Some(star)) {
                continue;
            }
            let others: Vec<EmpireId> =
                now.iter().flatten().filter(|&&o| o != e).copied().collect();
            if others.is_empty() {
                continue;
            }
            for id in others.into_iter().chain([e]) {
                // The Guardian is not among the empires.
                if let Some(m) = empires.get_mut(id.0 as usize) {
                    insert(&mut m.shared_stars, star);
                }
            }
        }
    }
}

/// Empire slot 9 (`0x672960`) empties the set each turn, and each system's
/// turn (`0x6db9c0`) adds every star one lane away where another empire has
/// planets. A wormhole counts as a lane, from either end; off-road links do
/// not count, nor does the Guardian (its slot, 32, is past the pass's
/// last).
pub fn note_near(empires: &mut [Empire], galaxy: &Galaxy) {
    let n = galaxy.stars.len();
    let mut owners = vec![0u32; n];
    for (mask, sys) in owners.iter_mut().zip(&galaxy.systems) {
        for o in sys.iter().flat_map(|s| &s.planets).filter_map(|p| p.owner) {
            if o.0 < 32 {
                *mask |= 1 << o.0;
            }
        }
    }
    for e in empires.iter_mut() {
        e.near_stars.clear();
    }
    let lanes = galaxy.lanes.iter().map(|l| (l.from, l.to));
    let links = lanes.chain(galaxy.wormholes.iter().map(|w| (w.a, w.b)));
    for (from, to) in links.flat_map(|(a, b)| [(a, b), (b, a)]) {
        let (Some(&here), Some(&there)) = (owners.get(from.0 as usize), owners.get(to.0 as usize))
        else {
            continue;
        };
        for (i, e) in empires.iter_mut().enumerate().take(32) {
            let me = 1u32 << i;
            if here & me != 0 && there & !me != 0 {
                insert(&mut e.near_stars, to);
            }
        }
    }
}

/// The stars where an empire has a system (star slot 29 finds its
/// `tSystemImp`): it owns a planet there, or its people hold a region of
/// a planet nobody owns.
pub fn systems_of(galaxy: &Galaxy, id: EmpireId) -> Vec<StarId> {
    let held = |p: &crate::system::Planet| match p.owner {
        Some(o) => o == id,
        None => p.body.regions.iter().any(|r| r.holder == Some(id)),
    };
    galaxy
        .systems
        .iter()
        .enumerate()
        .filter(|(_, s)| s.iter().flat_map(|s| &s.planets).any(held))
        .map(|(s, _)| StarId(s as u32))
        .collect()
}

/// What a trade agreement's size reads of an empire's stars, each in star
/// order.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TradeStars {
    /// [`systems_of`].
    pub systems: Vec<StarId>,
    /// [`Empire::shared_stars`].
    pub shared: Vec<StarId>,
    /// [`Empire::near_stars`].
    pub near: Vec<StarId>,
}

impl TradeStars {
    pub fn of(galaxy: &Galaxy, e: &Empire) -> TradeStars {
        TradeStars {
            systems: systems_of(galaxy, e.id),
            shared: e.shared_stars.clone(),
            near: e.near_stars.clone(),
        }
    }

    /// How many of this empire's shared systems and of its stars one lane
    /// away `from` has a system at, counted to 2 and 4 (`0x5c9d90`).
    pub fn met_by(&self, from: &TradeStars) -> (i64, i64) {
        let count = |set: &[StarId], most: usize| {
            let there = set.iter().filter(|s| from.systems.contains(s));
            there.take(most).count() as i64
        };
        (count(&self.shared, 2), count(&self.near, 4))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::empire::Controller;

    fn empires(homes: &[u32]) -> Vec<Empire> {
        let make = |(i, &h): (usize, &u32)| {
            let id = EmpireId(i as u32);
            Empire::new(id, String::new(), Controller::Ai, 0, Some(StarId(h)))
        };
        homes.iter().enumerate().map(make).collect()
    }

    const NONE: Option<EmpireId> = None;
    const A: Option<EmpireId> = Some(EmpireId(0));
    const B: Option<EmpireId> = Some(EmpireId(1));
    const GUARDIAN: Option<EmpireId> = Some(crate::guardian::GUARDIAN);

    fn shared(
        homes: &[u32],
        known: usize,
        before: &[Option<EmpireId>],
        now: &[Option<EmpireId>],
    ) -> Vec<usize> {
        let mut e = empires(homes);
        note_shared(&mut e, &vec![before.to_vec()], &vec![now.to_vec()], known);
        e.iter().map(|e| e.shared_stars.len()).collect()
    }

    #[test]
    fn a_first_planet_beside_another_empire_shares_the_system() {
        let homes = [8, 9];
        assert_eq!(shared(&homes, 2, &[A, NONE], &[A, B]), [1, 1]);
        // Both came at once.
        assert_eq!(shared(&homes, 2, &[NONE, NONE], &[A, B]), [1, 1]);
        // Nobody else is there, or it was not B's first planet.
        assert_eq!(shared(&homes, 2, &[NONE, NONE], &[NONE, B]), [0, 0]);
        assert_eq!(shared(&homes, 2, &[B, NONE], &[B, B]), [0, 0]);
        // The only planet changes hands: the old owner is gone first.
        assert_eq!(shared(&homes, 2, &[A], &[B]), [0, 0]);
        // The Guardian counts as another empire.
        assert_eq!(shared(&homes, 2, &[GUARDIAN, NONE], &[GUARDIAN, B]), [0, 1]);
    }

    #[test]
    fn a_new_empires_capital_shares_nothing() {
        assert_eq!(shared(&[8, 0], 1, &[A, A], &[A, B]), [0, 0]);
        // Anywhere but its home star it does.
        assert_eq!(shared(&[8, 9], 1, &[A, A], &[A, B]), [1, 1]);
    }

    #[test]
    fn shared_systems_stay_shared() {
        let mut e = empires(&[8, 9]);
        let own = |v: &[Option<EmpireId>]| vec![v.to_vec()];
        note_shared(&mut e, &own(&[A, NONE]), &own(&[A, B]), 2);
        note_shared(&mut e, &own(&[A, B]), &own(&[A, NONE]), 2);
        assert_eq!(e[0].shared_stars, [StarId(0)]);
        // Coming back does not add it twice.
        note_shared(&mut e, &own(&[A, NONE]), &own(&[A, B]), 2);
        assert_eq!(e[1].shared_stars, [StarId(0)]);
    }

    #[test]
    fn near_stars_are_one_lane_or_wormhole_away() {
        let mut g = crate::GameState::new(7, &Default::default()).galaxy;
        let star = |i: u32| StarId(i);
        // Four stars with a planet each, linked by hand.
        let [a, b, c, d] = [0, 1, 2, 3];
        for (sys, owner) in g.systems.iter_mut().zip([A, B, B, B]) {
            let mut planet = crate::zoning::tests::planet(1);
            planet.owner = owner;
            *sys = crate::specials::tests::system(planet);
        }
        let lane = |from, to| crate::lanes::Lane {
            from: star(from),
            to: star(to),
            level: 0,
        };
        g.lanes = vec![lane(b, a)];
        g.offroad = vec![lane(a, d)];
        g.wormholes = vec![crate::galaxy::Wormhole {
            a: star(a),
            b: star(c),
            two_way: false,
            length: 4,
        }];
        let mut e = empires(&[a, b]);
        // Last turn's stars go.
        e[0].near_stars = vec![star(d)];
        note_near(&mut e, &g);
        assert_eq!(e[0].near_stars, [star(b), star(c)]);
        assert_eq!(e[1].near_stars, [star(a)]);
        assert_eq!(systems_of(&g, EmpireId(1)), [star(b), star(c), star(d)]);
        // The Guardian's planets do not count.
        g.systems[b as usize].as_mut().unwrap().planets[0].owner = GUARDIAN;
        note_near(&mut e, &g);
        assert_eq!(e[0].near_stars, [star(c)]);
        // People in a region of a planet nobody owns are a system too.
        let p = &mut g.systems[b as usize].as_mut().unwrap().planets[0];
        p.owner = None;
        p.body.regions[0].holder = B;
        assert!(systems_of(&g, EmpireId(1)).contains(&star(b)));
    }

    #[test]
    fn stars_met_are_counted_to_two_and_four() {
        let stars = |v: std::ops::Range<u32>| v.map(StarId).collect::<Vec<_>>();
        let to = TradeStars {
            systems: Vec::new(),
            shared: stars(0..3),
            near: stars(10..16),
        };
        let from = |v| TradeStars {
            systems: v,
            ..Default::default()
        };
        assert_eq!(to.met_by(&from(stars(0..20))), (2, 4));
        assert_eq!(to.met_by(&from(vec![StarId(2), StarId(12)])), (1, 1));
        assert_eq!(to.met_by(&from(stars(3..10))), (0, 0));
    }
}
