//! Which foreign task forces an empire sees: the scan of the ageing step
//! (`0x4a38f0`). A computer empire's military only reckons with those
//! (`tAIMilitary` `+0x50`). See `docs/reverse-engineering/ai.md`,
//! "Defending colonies".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4a31e0: Lists the systems an empire's ships and planets see, with their range.
// - 0x4a3110: Lists the lanes the scan may go on by from a star.
// - 0x4a3710: Lists an empire's systems with how far each sees.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use moo3_core::{EmpireId, Fixed, StarId};

use crate::fleet::TaskForce;
use crate::galaxy::Galaxy;
use crate::modifiers::Tag;
use crate::state::GameState;
use crate::travel::{leg_cost, TravelCosts};

/// How far a system sees along the lanes, in the units a lane's cost is
/// in, before its planet's `OffSensr` (`0x6af060`).
pub const RANGE: i64 = 140;

/// What an empire's scan reaches.
#[derive(Debug, Clone, Default)]
pub struct Sight {
    /// For each star the range left there, if the scan gets that far.
    left: Vec<Option<Fixed>>,
    /// The stars whose task forces it sees from afar, unless cloaked.
    stars: BTreeSet<StarId>,
    /// The stars where it has a system or a task force: it sees everything
    /// there, cloaked or not (`0x4a3030`). An outpost alone is a system
    /// too, and so is a region it lost and still lists
    /// ([`crate::system::OldClaim`]), but the range of one is 0: only
    /// planets have one (`0x6dc3d0`).
    at: BTreeSet<StarId>,
    /// The lanes it can see along, by their two ends.
    lanes: BTreeSet<(StarId, StarId)>,
}

fn ends(a: StarId, b: StarId) -> (StarId, StarId) {
    (a.min(b), a.max(b))
}

impl Sight {
    /// The scan from an empire's systems, each with its range, along the
    /// `lanes` it can see along (`0x4a33c0`): on to the next star while the
    /// lane's cost is no more than the range left.
    ///
    /// Each time it goes on, the original marks the task forces at the star it
    /// goes on from, not at the one it gets to (`0x4a3338` passes the wrong
    /// star to `0x4a2d10`). So it sees those at a star it reaches only if the
    /// range left takes it on along another lane; not the one it came by,
    /// which is left out (`0x4a3110`). A bug of the original's, kept. With
    /// `ends_seen` it sees them at every star it gets to, as until network
    /// protocol 87.
    pub fn new(
        costs: &TravelCosts,
        galaxy: &Galaxy,
        systems: &[(StarId, Fixed)],
        fleets: impl IntoIterator<Item = StarId>,
        lanes: BTreeSet<(StarId, StarId)>,
        ends_seen: bool,
    ) -> Self {
        let mut near: BTreeMap<StarId, Vec<StarId>> = BTreeMap::new();
        for &(a, b) in &lanes {
            near.entry(a).or_default().push(b);
            near.entry(b).or_default().push(a);
        }
        let mut left: Vec<Option<Fixed>> = vec![None; galaxy.stars.len()];
        let mut stars = BTreeSet::new();
        // Each star to look at, the range left there and where it came from.
        let mut open: VecDeque<(StarId, Fixed, Option<StarId>)> =
            systems.iter().map(|&(s, range)| (s, range, None)).collect();
        while let Some((star, range, from)) = open.pop_front() {
            let Some(best) = left.get_mut(star.0 as usize) else {
                continue;
            };
            if best.is_some_and(|b| b >= range) {
                continue;
            }
            *best = Some(range);
            if ends_seen {
                stars.insert(star);
            }
            for &next in near.get(&star).into_iter().flatten() {
                if from == Some(next) {
                    continue;
                }
                if let Some(cost) = leg_cost(costs, galaxy, star, next).filter(|&c| c <= range) {
                    stars.insert(star);
                    open.push_back((next, range - cost, Some(star)));
                }
            }
        }
        Self {
            left,
            stars,
            at: systems.iter().map(|s| s.0).chain(fleets).collect(),
            lanes,
        }
    }

    /// Whether it sees ships waiting at a star, `cloaked` ones or not.
    pub fn sees_at(&self, star: StarId, cloaked: bool) -> bool {
        self.at.contains(&star) || (!cloaked && self.stars.contains(&star))
    }

    /// Whether it sees a task force (`0x4a2d10` at a star, `0x4a2da0` on a
    /// lane). One whose ships are all `cloaked` (`0x49e590`) is seen only
    /// where the empire is itself.
    pub fn sees(&self, tf: &TaskForce, cloaked: bool) -> bool {
        let left = |s: StarId| self.left.get(s.0 as usize).copied().flatten();
        let Some(leg) = tf.travel else {
            return self.sees_at(tf.star, cloaked);
        };
        if cloaked || !self.lanes.contains(&ends(tf.star, leg.to)) {
            return false;
        }
        // From either end: the whole lane, or more of it than the task
        // force is away from that end.
        let from = |s: StarId, away: Fixed| left(s).is_some_and(|l| l >= leg.total || l > away);
        from(leg.to, leg.total - leg.progress) || from(tf.star, leg.progress)
    }
}

/// How far `me`'s planet sees along the lanes: [`RANGE`] and its `OffSensr`
/// (`0x6af060`). In version 1.3 a law of the senate multiplies the whole.
pub fn range(state: &GameState, me: EmpireId, planet: &crate::system::Planet) -> Fixed {
    let tag = Tag::new("OffSensr");
    let range = Fixed::from_int(RANGE) + crate::homeworld::planet_tag(state, me, planet, tag);
    range * state.law_factor(me, tag)
}

/// What `me`'s scan reaches as things stand now. With `old`, as until
/// network protocol 87: along every lane with one end explored, and with no
/// system for a region it only still lists.
pub fn of_empire(state: &GameState, me: EmpireId, old: bool) -> Sight {
    let costs = state
        .fleet_rules
        .as_deref()
        .map(|r| r.travel)
        .unwrap_or_default();
    let galaxy = &state.galaxy;
    let mut systems = Vec::new();
    for (i, system) in galaxy.systems.iter().enumerate() {
        let best = system
            .iter()
            .flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(me))
            .map(|p| range(state, me, p))
            .max();
        let mut bodies = system.iter().flat_map(|s| &s.planets);
        let outpost = bodies.any(|p| p.body.regions.iter().any(|r| r.holder == Some(me)));
        let mut claims = system.iter().flat_map(|s| &s.old_claims);
        let there = outpost || (!old && claims.any(|c| c.empire == me));
        if let Some(range) = best.or(there.then_some(Fixed::ZERO)) {
            systems.push((StarId(i as u32), range));
        }
    }
    let fleets = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me && t.active() && t.travel.is_none())
        .map(|t| t.star);
    // It asks a lane for both its marks (`0x4a3110`): one end explored
    // (slot 4), and both (slot 6). A new lane has the New Orions' bit in
    // each (`0x6dc990` starts both at 1), so they know them all.
    let explored = |s: StarId| state.fog.is_explored(me, s);
    let lanes = galaxy
        .lanes
        .iter()
        .map(|l| ends(l.from, l.to))
        .chain(galaxy.wormholes.iter().map(|w| ends(w.a, w.b)))
        .filter(|&(a, b)| match old {
            true => explored(a) || explored(b),
            false => me == crate::empire::NEW_ORIONS || (explored(a) && explored(b)),
        })
        .collect();
    Sight::new(&costs, galaxy, &systems, fleets, lanes, old)
}

/// The bit of an empire in [`crate::fleet::Fleets::seen`].
pub(crate) fn bit(empire: EmpireId) -> u32 {
    1u32.checked_shl(empire.0).unwrap_or(0)
}

/// Every empire's scan, as the galaxy's ageing starts (`0x4a38f0`): for each
/// task force the empires that see it, its owner's among them (`+0x1c`).
/// What is explored, settled or built later in the turn shows nothing more
/// until the next.
pub(crate) fn scan(state: &GameState) -> Vec<u32> {
    let forces = &state.fleets.task_forces;
    let mut seen: Vec<u32> = forces.iter().map(|t| bit(t.owner)).collect();
    let hidden: Vec<bool> = forces.iter().map(|t| cloaked(state, t)).collect();
    for e in &state.empires {
        let sight = of_empire(state, e.id, false);
        for ((tf, seen), &hidden) in forces.iter().zip(&mut seen).zip(&hidden) {
            if tf.owner != e.id && tf.active() && sight.sees(tf, hidden) {
                *seen |= bit(e.id);
            }
        }
    }
    seen
}

/// Whether `me` sees a task force, one question for many: by the last scan
/// ([`scan`]) if there was one, else by what its scan would reach now. The
/// galaxy map (`0x5667b0`) and the computers' military (`0x631dd0`) both ask.
pub fn seen_by(state: &GameState, me: EmpireId) -> impl Fn(&TaskForce) -> bool + '_ {
    let now = state
        .fleets
        .seen
        .is_empty()
        .then(|| of_empire(state, me, state.past.sees_unexplored_lanes));
    move |tf: &TaskForce| {
        tf.owner == me
            || match &now {
                Some(sight) => sight.sees(tf, cloaked(state, tf)),
                None => {
                    let seen = state.fleets.seen.get(tf.id.0 as usize);
                    seen.is_some_and(|&s| s & bit(me) != 0)
                }
            }
    }
}

/// Whether every ship of a task force is cloaked.
pub fn cloaked(state: &GameState, tf: &TaskForce) -> bool {
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| state.fleets.ships.get(s.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| state.design(s.owner, s.design))
        .all(crate::fleet::Design::cloaked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::Rings;
    use crate::travel::Leg;
    use moo3_core::TaskForceId;

    fn seen(star: u32, travel: Option<(u32, i64, i64)>, cloaked: bool) -> bool {
        seen_from(RANGE, false, star, travel, cloaked)
    }

    /// Stars 0, 1 and 2 a warp lane of 100 apart in a row, 3 with no lane,
    /// seen from star 0 with `range`, by the `old` rule or the original's.
    fn seen_from(
        range: i64,
        old: bool,
        star: u32,
        travel: Option<(u32, i64, i64)>,
        cloaked: bool,
    ) -> bool {
        let mut galaxy = crate::GameState::new(1, &Default::default()).galaxy;
        let first = galaxy.stars[0].clone();
        galaxy.stars = (0..4)
            .map(|i| {
                let mut s = first.clone();
                s.id = StarId(i);
                s.position.x = Fixed::from_int(i64::from(i));
                s.position.y = Fixed::ZERO;
                s.height = Fixed::ZERO;
                s
            })
            .collect();
        galaxy.wormholes.clear();
        galaxy.lanes = [(0, 1), (1, 2)]
            .map(|(a, b)| crate::lanes::Lane {
                from: StarId(a),
                to: StarId(b),
                level: 0,
            })
            .to_vec();
        let lanes = [(StarId(0), StarId(1)), (StarId(1), StarId(2))]
            .into_iter()
            .collect();
        let home = [(StarId(0), Fixed::from_int(range))];
        let costs = TravelCosts::default();
        let sight = Sight::new(&costs, &galaxy, &home, [StarId(3)], lanes, old);
        sight.sees(
            &TaskForce {
                id: TaskForceId(0),
                owner: EmpireId(2),
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star: StarId(star),
                rings: Rings::default(),
                travel: travel.map(|(to, progress, total)| Leg {
                    to: StarId(to),
                    progress: Fixed::from_int(progress),
                    total: Fixed::from_int(total),
                }),
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                scrapping: false,
                expedition: false,
                duty: None,
                last_star: None,
                blocked: false,
                fresh: true,
                strike_orbit: None,
                landings: 0,
                formed_with: None,
                troops: Vec::new(),
            },
            cloaked,
        )
    }

    #[test]
    fn a_system_sees_140_along_its_lanes() {
        // At its own star, not two away.
        assert!(seen(0, None, false) && !seen(2, None, false));
        // Between the next two, up to the 40 left past the first lane.
        assert!(seen(2, Some((1, 65, 100)), false));
        assert!(!seen(2, Some((1, 55, 100)), false));
        assert!(seen(1, Some((2, 35, 100)), false));
        assert!(!seen(1, Some((2, 45, 100)), false));
        // Off the lanes it sees nothing on the way in.
        assert!(!seen(3, Some((0, 1990, 2000)), false));
    }

    /// The original marks the star it goes on from, not the one it gets to:
    /// at star 1, 100 away, it sees nothing with 40 left, and all with the 100
    /// it takes to go on. The lane it came by does not count, so at the end of
    /// the row it never sees anything.
    #[test]
    fn a_star_it_reaches_is_seen_only_when_it_can_go_on() {
        let at = |range, old, star| seen_from(range, old, star, None, false);
        assert!(!at(140, false, 1) && !at(199, false, 1) && at(200, false, 1));
        assert!(!at(200, false, 2) && !at(10_000, false, 2));
        // As until network protocol 87.
        assert!(at(140, true, 1) && !at(140, true, 2) && at(200, true, 2));
        // On its way there, one is seen all the same.
        assert!(seen_from(199, false, 1, Some((2, 90, 100)), false));
    }

    #[test]
    fn a_cloaked_task_force_is_seen_only_where_the_empire_is() {
        assert!(seen(0, None, true) && seen(3, None, true));
        assert!(!seen(1, None, true));
        assert!(!seen(1, Some((0, 90, 100)), true));
    }
}
