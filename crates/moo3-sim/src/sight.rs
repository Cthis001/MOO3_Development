//! Which foreign task forces an empire sees: the scan of the ageing step
//! (`0x4a38f0`). A computer empire's military only reckons with those
//! (`tAIMilitary` `+0x50`). See `docs/reverse-engineering/ai.md`,
//! "Defending colonies".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4a31e0: Lists the systems an empire's ships and planets see, with their range.

use std::collections::BTreeSet;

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
    /// The stars where it has a system or a task force: it sees everything
    /// there, cloaked or not (`0x4a3030`). An outpost alone is a system
    /// too, but its range is 0: only planets have one (`0x6dc3d0`).
    at: BTreeSet<StarId>,
    /// The lanes it can see along, by their two ends.
    lanes: BTreeSet<(StarId, StarId)>,
}

fn ends(a: StarId, b: StarId) -> (StarId, StarId) {
    (a.min(b), a.max(b))
}

impl Sight {
    /// The scan from an empire's systems, each with its range, along the
    /// lanes it `knows` (`0x4a33c0`): on to the next star while the lane's
    /// cost is no more than the range left.
    pub fn new(
        costs: &TravelCosts,
        galaxy: &Galaxy,
        systems: &[(StarId, Fixed)],
        fleets: impl IntoIterator<Item = StarId>,
        lanes: BTreeSet<(StarId, StarId)>,
    ) -> Self {
        let mut left: Vec<Option<Fixed>> = vec![None; galaxy.stars.len()];
        let mut open: Vec<(StarId, Fixed)> = systems.to_vec();
        while let Some((star, range)) = open.pop() {
            let Some(best) = left.get_mut(star.0 as usize) else {
                continue;
            };
            if best.is_some_and(|b| b >= range) {
                continue;
            }
            *best = Some(range);
            for &(a, b) in &lanes {
                let next = match star {
                    s if s == a => b,
                    s if s == b => a,
                    _ => continue,
                };
                if let Some(cost) = leg_cost(costs, galaxy, star, next).filter(|&c| c <= range) {
                    open.push((next, range - cost));
                }
            }
        }
        Self {
            left,
            at: systems.iter().map(|s| s.0).chain(fleets).collect(),
            lanes,
        }
    }

    /// Whether it sees a task force (`0x4a2d10` at a star, `0x4a2da0` on a
    /// lane). One whose ships are all `cloaked` (`0x49e590`) is seen only
    /// where the empire is itself.
    pub fn sees(&self, tf: &TaskForce, cloaked: bool) -> bool {
        let left = |s: StarId| self.left.get(s.0 as usize).copied().flatten();
        let Some(leg) = tf.travel else {
            return self.at.contains(&tf.star) || (!cloaked && left(tf.star).is_some());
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

/// What `me`'s scan reaches now.
pub fn of_empire(state: &GameState, me: EmpireId) -> Sight {
    let costs = state
        .fleet_rules
        .as_deref()
        .map(|r| r.travel)
        .unwrap_or_default();
    let galaxy = &state.galaxy;
    let base = Fixed::from_int(RANGE);
    let mut systems = Vec::new();
    for (i, system) in galaxy.systems.iter().enumerate() {
        let best = system
            .iter()
            .flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(me))
            .map(|p| base + crate::homeworld::planet_tag(state, me, p, Tag::new("OffSensr")))
            .max();
        let mut bodies = system.iter().flat_map(|s| &s.planets);
        let outpost = bodies.any(|p| p.body.regions.iter().any(|r| r.holder == Some(me)));
        if let Some(range) = best.or(outpost.then_some(Fixed::ZERO)) {
            systems.push((StarId(i as u32), range));
        }
    }
    let fleets = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me && t.active() && t.travel.is_none())
        .map(|t| t.star);
    // A lane slot 4 and 6 both ask for: either end explored, then both.
    let explored = |s: StarId| state.fog.is_explored(me, s);
    let lanes = galaxy
        .lanes
        .iter()
        .map(|l| ends(l.from, l.to))
        .chain(galaxy.wormholes.iter().map(|w| ends(w.a, w.b)))
        .filter(|&(a, b)| explored(a) || explored(b))
        .collect();
    Sight::new(&costs, galaxy, &systems, fleets, lanes)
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

    /// Stars 0, 1 and 2 a warp lane of 100 apart in a row, 3 with no lane.
    fn seen(star: u32, travel: Option<(u32, i64, i64)>, cloaked: bool) -> bool {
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
        let home = [(StarId(0), Fixed::from_int(RANGE))];
        let sight = Sight::new(&TravelCosts::default(), &galaxy, &home, [StarId(3)], lanes);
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
                troops: Vec::new(),
            },
            cloaked,
        )
    }

    #[test]
    fn a_system_sees_140_along_its_lanes() {
        // At its own star, at the next (100 away) and not two away.
        assert!(seen(0, None, false) && seen(1, None, false));
        assert!(!seen(2, None, false));
        // Between the next two, up to the 40 left past the first lane.
        assert!(seen(2, Some((1, 65, 100)), false));
        assert!(!seen(2, Some((1, 55, 100)), false));
        assert!(seen(1, Some((2, 35, 100)), false));
        assert!(!seen(1, Some((2, 45, 100)), false));
        // Off the lanes it sees nothing on the way in.
        assert!(!seen(3, Some((0, 1990, 2000)), false));
    }

    #[test]
    fn a_cloaked_task_force_is_seen_only_where_the_empire_is() {
        assert!(seen(0, None, true) && seen(3, None, true));
        assert!(!seen(1, None, true));
        assert!(!seen(1, Some((0, 90, 100)), true));
    }
}
