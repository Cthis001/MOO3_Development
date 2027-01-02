//! Travel between stars (plan 3.9): what a leg costs, how fast a task
//! force goes, and how it moves along its route each turn.
//!
//! See `docs/reverse-engineering/ships-and-task-forces.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x67c6c0: Empire slot 204: the first star of a lane route the empire knows.
// - 0x67c770: Empire slot 203: a lane route for the empire.

use std::collections::BTreeMap;

use moo3_core::{EmpireId, Fixed, StableHash, StarId, StateHasher};
use moo3_data::rules::star_lane::WarpSpeedMultipliers;

use crate::diplomacy::Diplomacy;
use crate::fleet::{Design, Fleets, HullKind, Ship, TaskForce};
use crate::galaxy::Galaxy;

/// `StarLane.txt` `WarpSpeedMultipliers`, read as the original reads them
/// (`0x6dced0`): fixed-point numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TravelCosts {
    pub offroad: Fixed,
    pub warp_lane: Fixed,
    pub wormhole: Fixed,
    pub fudge: Fixed,
    /// The game setting the cost is divided by (`0x97a118`); 1 in a new
    /// game of the shipped version.
    pub divisor: i64,
}

impl Default for TravelCosts {
    /// The exe's defaults, for when the table is missing.
    fn default() -> Self {
        Self {
            offroad: Fixed::from_int(20),
            warp_lane: Fixed::ONE,
            wormhole: Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO),
            fudge: Fixed::from_int(100),
            divisor: 1,
        }
    }
}

impl TravelCosts {
    pub fn from_data(m: &WarpSpeedMultipliers) -> Self {
        let d = Self::default();
        let fixed = |v: f64, or: Fixed| Fixed::parse_decimal(&format!("{v}")).unwrap_or(or);
        Self {
            offroad: fixed(m.offroad, d.offroad),
            warp_lane: fixed(m.warp_lane, d.warp_lane),
            wormhole: fixed(m.wormhole, d.wormhole),
            fudge: fixed(m.fudge_factor, d.fudge),
            divisor: 1,
        }
    }

    fn scaled(&self, distance: Fixed, multiplier: Fixed) -> Fixed {
        (distance * multiplier * self.fudge).div_int(self.divisor.max(1))
    }
}

/// A task force between two stars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Leg {
    pub to: StarId,
    /// How far along it is, in the same units as `total`.
    pub progress: Fixed,
    pub total: Fixed,
}

impl StableHash for Leg {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.to);
        h.value(&self.progress);
        h.value(&self.total);
    }
}

/// Straight-line distance between two stars, height included (`0x6d4600`).
pub fn distance(galaxy: &Galaxy, a: StarId, b: StarId) -> Option<Fixed> {
    let a = galaxy.stars.get(a.0 as usize)?;
    let b = galaxy.stars.get(b.0 as usize)?;
    let dx = a.position.x - b.position.x;
    let dy = a.position.y - b.position.y;
    let dz = a.height - b.height;
    Some((dx * dx + dy * dy + dz * dz).sqrt())
}

/// What a leg from `a` to `b` costs. A warp lane costs its length times
/// the warp-lane multiplier and the fudge factor, over the divisor
/// (`tWarpLane` slot 19, `0x6dd1c0`); a wormhole always costs 1 (`tWormHole`
/// slot 19); any other way goes off road, at the off-road multiplier
/// (`0x6dd620`).
pub fn leg_cost(costs: &TravelCosts, galaxy: &Galaxy, a: StarId, b: StarId) -> Option<Fixed> {
    let linked = |x: StarId, y: StarId| (x == a && y == b) || (x == b && y == a);
    if galaxy.wormholes.iter().any(|w| linked(w.a, w.b)) {
        return Some(Fixed::ONE);
    }
    let d = distance(galaxy, a, b)?;
    if galaxy.lanes.iter().any(|l| linked(l.from, l.to)) {
        Some(costs.scaled(d, costs.warp_lane))
    } else {
        Some(costs.scaled(d, costs.offroad))
    }
}

/// A task force's speed (`0x49c9f0`): its slowest ship's warp speed, at
/// least 1.
pub fn speed(designs: &[Design], ships: &[Ship], tf: &TaskForce) -> Fixed {
    let slowest = tf
        .rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| ships.get(s.0 as usize))
        .filter_map(|s| designs.get(usize::from(s.design)))
        .map(|d| d.warp_speed)
        .min()
        .unwrap_or(Fixed::ZERO)
        .max(Fixed::ZERO);
    slowest.max(Fixed::ONE)
}

/// Move a task force one turn (`0x49c8b0`). At a star it sets off for the
/// first star of its route; on a lane it goes `speed` further. Reaching a
/// star, it stops if `stops_at` says so (another empire is there),
/// otherwise what is left of its move carries it on along the route the
/// same turn. A star it sets off for leaves the route, and the star it
/// sets off from is kept as the last it left (`tFlotilla` `+0x2a`).
pub fn advance(
    tf: &mut TaskForce,
    speed: Fixed,
    costs: &TravelCosts,
    galaxy: &Galaxy,
    stops_at: impl Fn(StarId) -> bool,
) {
    // `None` until a star is reached: the first lane step uses the speed.
    let mut amount: Option<Fixed> = None;
    loop {
        let mut leg = match tf.travel {
            Some(leg) => leg,
            None => {
                // At a star (`tStarSystemPosition` slot 2, `0x4029b0`).
                let Some(&next) = tf.route.first() else {
                    return;
                };
                if next == tf.star {
                    return;
                }
                let Some(total) = leg_cost(costs, galaxy, tf.star, next) else {
                    return;
                };
                tf.route.remove(0);
                tf.last_star = Some(tf.star);
                Leg {
                    to: next,
                    progress: Fixed::ZERO,
                    total,
                }
            }
        };
        // On a lane (`tWarpLanePosition` slot 2, `0x402620`).
        leg.progress += amount.unwrap_or(speed);
        if leg.progress < leg.total {
            tf.travel = Some(leg);
            return;
        }
        // Arrived (`0x4020a0`).
        let left = leg.progress - leg.total;
        tf.star = leg.to;
        tf.travel = None;
        if tf.route.first() == Some(&leg.to) {
            tf.route.remove(0);
        }
        if stops_at(leg.to) {
            return;
        }
        amount = Some(left);
    }
}

/// Move every task force one turn, in id order, and keep each ship's star
/// with its task force. A task force that got away from a battle may be
/// given orders again once it has been through here (`0x49c8b0` clears
/// `+0x2c` every time).
///
/// At a star on its way it stops only for another empire's task force or
/// system ship there, and not under a treaty with that empire (`0x4020a0`,
/// `0x5be1d0`). Planets do not stop it.
pub fn move_fleets(
    fleets: &mut Fleets,
    designs: &[&[Design]],
    costs: &TravelCosts,
    galaxy: &Galaxy,
    diplomacy: &Diplomacy,
) {
    // Whose system ships and how many of whose task forces are at each star.
    let mut there: BTreeMap<StarId, BTreeMap<EmpireId, u32>> = BTreeMap::new();
    for s in fleets.ships.iter().filter(|s| !s.gone) {
        let design = designs.get(s.owner.0 as usize);
        let design = design.and_then(|d| d.get(usize::from(s.design)));
        if design.is_some_and(|d| d.kind == HullKind::System) {
            *there.entry(s.star).or_default().entry(s.owner).or_default() += 1;
        }
    }
    for t in &fleets.task_forces {
        if t.active() && t.travel.is_none() {
            *there.entry(t.star).or_default().entry(t.owner).or_default() += 1;
        }
    }
    for i in 0..fleets.task_forces.len() {
        if !fleets.task_forces[i].active() {
            continue;
        }
        let owner = fleets.task_forces[i].owner;
        let Some(designs) = designs.get(owner.0 as usize) else {
            continue;
        };
        let speed = speed(designs, &fleets.ships, &fleets.task_forces[i]);
        let tf = &mut fleets.task_forces[i];
        let from = tf.travel.is_none().then_some(tf.star);
        let stops_at = |star: StarId| {
            there.get(&star).is_some_and(|all| {
                all.iter()
                    .any(|(&e, &n)| n > 0 && !diplomacy.in_treaty(owner, e))
            })
        };
        advance(tf, speed, costs, galaxy, stops_at);
        let to = tf.travel.is_none().then_some(tf.star);
        if from != to {
            if let Some(n) = from.and_then(|s| there.get_mut(&s)?.get_mut(&owner)) {
                *n -= 1;
            }
            if let Some(star) = to {
                *there.entry(star).or_default().entry(owner).or_default() += 1;
            }
        }
        tf.blocked = false;
        let star = tf.star;
        for s in tf
            .rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
        {
            if let Some(ship) = fleets.ships.get_mut(s.0 as usize) {
                ship.star = star;
            }
        }
    }
}

/// The stars a task force of `empire` goes through from `from` to `to`
/// (not counting `from`), as the star map plans a person's (`0x44d290`):
/// the cheapest lanes the empire knows (one end explored), on only from
/// stars it may pass ([`crate::settling::Map::passes`]), the first
/// included. With no such way, the cheapest of all it knows: any star may
/// be passed, and leaving the lanes, or going by one it does not know,
/// costs the off-road price ([`way_any`]). Reads the state only, so a
/// client may plan with it and send the result as waypoint orders.
pub fn path(
    state: &crate::GameState,
    empire: moo3_core::EmpireId,
    from: StarId,
    to: StarId,
) -> Vec<StarId> {
    if from == to {
        return Vec::new();
    }
    let costs = state.travel_costs();
    let links = crate::settling::links(&state.galaxy, &costs);
    let map = crate::settling::Map {
        systems: &state.galaxy.systems,
        links: &links,
        fog: &state.fog,
        diplomacy: &state.diplomacy,
        home: state.empire(empire).and_then(|e| e.home),
        inside: None,
        unexplored_count: false,
    };
    let (a, b) = (from.0 as usize, to.0 as usize);
    let n = state.galaxy.stars.len();
    if a >= n || b >= n {
        return vec![to];
    }
    // The start gets no exemption: the original's tree marks it as its own
    // way in, and spares only a star with none (`0x6d2e70`, `0x6d3150`).
    let by_lane = map
        .passes(empire, a)
        .then(|| crate::settling::route(&map, empire, a, b))
        .flatten();
    by_lane.filter(|p| !p.is_empty()).unwrap_or_else(|| {
        let knows = |s: usize| state.fog.is_explored(empire, StarId(s as u32));
        way_any(&state.galaxy, &costs, &knows, a, b, Fixed::ONE).1
    })
}

/// How far each star is from one, in turns, with leaving the lanes allowed
/// (`0x6d3520` without flag 8), and the star before it on that way.
///
/// With `knows` (an empire and its map) only the lanes and wormholes it
/// knows count as such: another lane costs what leaving the lanes costs,
/// another wormhole is no way at all. Without, every one counts (flag 4).
struct Spread {
    turns: Vec<Option<Fixed>>,
    before: Vec<Option<usize>>,
}

/// What a straight way off the lanes costs (`0x6dd620`).
fn straight(costs: &TravelCosts, galaxy: &Galaxy, a: usize, b: usize) -> Fixed {
    distance(galaxy, StarId(a as u32), StarId(b as u32))
        .map_or(Fixed::ZERO, |d| costs.scaled(d, costs.offroad))
}

fn spread(
    galaxy: &Galaxy,
    costs: &TravelCosts,
    knows: Option<&dyn Fn(usize) -> bool>,
    from: usize,
    speed: Fixed,
) -> Spread {
    let n = galaxy.stars.len();
    let in_turns = |c: Fixed| c.checked_div(speed).unwrap_or(Fixed::ZERO);
    // Each star's links: the other end, and the cost when it goes along a
    // lane or wormhole.
    let mut links: Vec<Vec<(usize, Option<Fixed>)>> = vec![Vec::new(); n];
    let mut add = |a: StarId, b: StarId, road: bool| {
        let cost = road.then(|| leg_cost(costs, galaxy, a, b)).flatten();
        let (a, b) = (a.0 as usize, b.0 as usize);
        if a < n && b < n {
            links[a].push((b, cost));
            links[b].push((a, cost));
        }
    };
    let known = |a: StarId, b: StarId| knows.map_or(true, |k| k(a.0 as usize) || k(b.0 as usize));
    for l in &galaxy.lanes {
        add(l.from, l.to, known(l.from, l.to));
    }
    for w in galaxy.wormholes.iter().filter(|w| known(w.a, w.b)) {
        add(w.a, w.b, true);
    }
    for l in &galaxy.offroad {
        add(l.from, l.to, false);
    }
    let mut out = Spread {
        turns: vec![None; n],
        before: vec![None; n],
    };
    let mut off = vec![false; n];
    let mut heap = std::collections::BinaryHeap::new();
    if from < n {
        out.turns[from] = Some(Fixed::ZERO);
        out.before[from] = Some(from);
        heap.push(std::cmp::Reverse((Fixed::ZERO, from)));
    }
    while let Some(std::cmp::Reverse((so_far, s))) = heap.pop() {
        if out.turns[s] != Some(so_far) {
            continue;
        }
        for &(m, road) in &links[s] {
            // A second leg off the lanes is measured from where the first
            // began, on top of the first (`0x6d2e70`).
            let start = if off[s] {
                out.before[s].unwrap_or(s)
            } else {
                s
            };
            let leg = road.unwrap_or_else(|| straight(costs, galaxy, start, m));
            let c = so_far + in_turns(leg);
            if out.turns[m].map_or(true, |t| c < t) {
                out.turns[m] = Some(c);
                out.before[m] = Some(start);
                off[m] = road.is_none();
                heap.push(std::cmp::Reverse((c, m)));
            }
        }
    }
    out
}

/// The cheapest way from `from` to `to` by what an empire knows, on the
/// lanes or off them, whoever is on it (`0x6d3f40` without flags 2 and 8):
/// what it costs in turns at `speed`, and its stars after `from`.
fn way_any(
    galaxy: &Galaxy,
    costs: &TravelCosts,
    knows: &dyn Fn(usize) -> bool,
    from: usize,
    to: usize,
    speed: Fixed,
) -> (Fixed, Vec<StarId>) {
    if from == to {
        return (Fixed::ZERO, Vec::new());
    }
    let by_links = spread(galaxy, costs, Some(knows), from, speed);
    let in_turns = |c: Fixed| c.checked_div(speed).unwrap_or(Fixed::ZERO);
    let direct = in_turns(straight(costs, galaxy, from, to));
    // The stars after `from` up to `at`, by the links.
    let up_to = |mut at: usize| {
        let mut out = Vec::new();
        while at != from {
            out.push(StarId(at as u32));
            match by_links.before[at] {
                Some(b) => at = b,
                None => break,
            }
        }
        out.reverse();
        out
    };
    match by_links.turns.get(to).copied().flatten() {
        Some(t) if t < direct => (t, up_to(to)),
        // Where links do no better than the straight way, links and then
        // a straight last leg may (`0x6d32a0`).
        _ => {
            let last = (0..galaxy.stars.len())
                .filter(|&k| k != to)
                .filter_map(|k| {
                    let t = by_links.turns[k]? + in_turns(straight(costs, galaxy, k, to));
                    Some((t, k))
                })
                .min();
            match last {
                Some((t, k)) if t < direct => {
                    let mut way = up_to(k);
                    way.push(StarId(to as u32));
                    (t, way)
                }
                _ => (direct, vec![StarId(to as u32)]),
            }
        }
    }
}

/// The turns a task force at `from` takes to `to` by the cheapest way it
/// knows, on the lanes or off them (`0x49e090`, `0x6d4050`), rounded up.
fn turns_any_way(
    galaxy: &Galaxy,
    costs: &TravelCosts,
    knows: &dyn Fn(usize) -> bool,
    from: usize,
    to: usize,
    speed: Fixed,
) -> i64 {
    crate::projects::ceil(way_any(galaxy, costs, knows, from, to, speed).0)
}

/// How many turns an Antaran expedition from `from` is on its way
/// (`0x463110`): to the nearest black hole, or to the star farthest from
/// Orion (star 0) when that is sooner. Which hole is nearest and which
/// star farthest go by every lane there is; the turns by those the empire
/// knows. A star no lane leads to is a thousand million away, so black
/// holes, which have none, are "nearest" by their number, and the farthest
/// star is the last without lanes. 0 from either of the two themselves.
pub(crate) fn expedition_turns(
    galaxy: &Galaxy,
    costs: &TravelCosts,
    knows: &dyn Fn(usize) -> bool,
    from: StarId,
    speed: Fixed,
) -> i64 {
    let by_turns = |s: Spread| {
        let mut list: Vec<(Fixed, usize)> = s
            .turns
            .iter()
            .enumerate()
            .map(|(k, t)| (t.unwrap_or(Fixed::from_int(1_000_000_000)), k))
            .collect();
        list.sort_unstable();
        list
    };
    let from = from.0 as usize;
    let hundred = Fixed::from_int(100);
    let far = by_turns(spread(galaxy, costs, None, 0, hundred));
    let near = by_turns(spread(galaxy, costs, None, from, hundred));
    let hole = near
        .iter()
        .map(|&(_, k)| k)
        .find(|&k| galaxy.stars[k].kind == crate::galaxy::StarKind::BlackHole);
    let goals = hole.into_iter().chain(far.last().map(|&(_, k)| k));
    goals
        .map(|k| turns_any_way(galaxy, costs, knows, from, k, speed))
        .min()
        .unwrap_or(1)
}

/// The stars from `from` to `to` (not `from`) along the fewest `links`.
pub(crate) fn fewest_links(links: &[Vec<usize>], from: usize, to: usize) -> Option<Vec<StarId>> {
    let mut prev = vec![usize::MAX; links.len()];
    *prev.get_mut(from)? = from;
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(s) = queue.pop_front() {
        if s == to {
            let mut out = Vec::new();
            let mut at = to;
            while at != from {
                out.push(StarId(at as u32));
                at = prev[at];
            }
            out.reverse();
            return Some(out);
        }
        for &m in &links[s] {
            if prev[m] == usize::MAX {
                prev[m] = s;
                queue.push_back(m);
            }
        }
    }
    None
}

/// How many turns task force `tf` takes to reach the end of `route` from
/// where it is now (on its lane, or at its star), at its speed, if nothing
/// stops it on the way: the moves [`advance`] makes, one a turn. `None`
/// for a task force not found or more than 999 turns away.
pub fn eta(state: &crate::GameState, tf: moo3_core::TaskForceId, route: &[StarId]) -> Option<u32> {
    let t = state.fleets.task_forces.get(tf.0 as usize)?;
    let designs = state.empire(t.owner).map(|e| e.designs.as_slice())?;
    let costs = state
        .fleet_rules
        .as_ref()
        .map(|r| r.travel)
        .unwrap_or_default();
    let speed = speed(designs, &state.fleets.ships, t);
    let mut t = t.clone();
    t.route = route.to_vec();
    let mut turns = 0;
    while t.travel.is_some() || t.route.first().is_some_and(|&s| s != t.star) {
        if turns >= 999 {
            return None;
        }
        let before = (t.star, t.travel, t.route.len());
        advance(&mut t, speed, &costs, &state.galaxy, |_| false);
        turns += 1;
        if (t.star, t.travel, t.route.len()) == before {
            // A leg with no cost: it cannot go.
            return None;
        }
    }
    Some(turns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::Rings;
    use crate::galaxy::{Star, StarKind, Wormhole};
    use crate::lanes::Lane;
    use moo3_core::{EmpireId, TaskForceId, Vec2};

    /// Stars 0 (0,0), 1 (3,4), 2 (3,10), 3 (100,0); lanes 0-1 and 1-2, a
    /// wormhole 2-3.
    fn galaxy() -> Galaxy {
        let star = |i: u32, x, y| Star {
            id: StarId(i),
            position: Vec2::from_ints(x, y),
            height: Fixed::ZERO,
            kind: StarKind::Normal,
        };
        let lane = |a, b| Lane {
            from: StarId(a),
            to: StarId(b),
            level: 0,
        };
        Galaxy {
            stars: vec![
                star(0, 0, 0),
                star(1, 3, 4),
                star(2, 3, 10),
                star(3, 100, 0),
            ],
            lanes: vec![lane(0, 1), lane(1, 2)],
            wormholes: vec![Wormhole {
                a: StarId(2),
                b: StarId(3),
                two_way: true,
                length: 5,
            }],
            ..Galaxy::default()
        }
    }

    fn costs() -> TravelCosts {
        let f = |s: &str| Fixed::parse_decimal(s).unwrap();
        TravelCosts {
            offroad: f("7"),
            warp_lane: f("1"),
            wormhole: f("0.2"),
            fudge: f("10"),
            divisor: 1,
        }
    }

    #[test]
    fn an_expedition_heads_for_a_black_hole() {
        let mut g = galaxy();
        for (i, y, kind) in [(4, 20, StarKind::BlackHole), (5, 900, StarKind::Normal)] {
            g.stars.push(Star {
                id: StarId(i),
                position: Vec2::from_ints(3, y),
                height: Fixed::ZERO,
                kind,
            });
        }
        // At 70 a turn the lanes take a seventh of the length in turns,
        // leaving them the length: 11 by lane and 10 more off it.
        let turns = |knows: &dyn Fn(usize) -> bool, from| {
            expedition_turns(&g, &costs(), knows, StarId(from), Fixed::from_int(70))
        };
        assert_eq!(turns(&|_| true, 0), 12);
        // Straight there when it knows no lane.
        assert_eq!(turns(&|_| false, 0), 21);
        // No way at all from the hole, nor from the farthest star.
        assert_eq!(turns(&|_| true, 4), 0);
        assert_eq!(turns(&|_| true, 5), 0);
    }

    #[test]
    fn the_second_try_takes_what_is_known_and_leaves_the_lanes() {
        // Off the lanes costs 7 times the length, so the lanes 0-1-2 win
        // (11 against 73) when known; star 3 is by the wormhole or, that
        // not known, straight from wherever it comes cheapest.
        let g = galaxy();
        let way = |knows: &dyn Fn(usize) -> bool, to| {
            way_any(&g, &costs(), knows, 0, to, Fixed::ONE)
                .1
                .iter()
                .map(|s| s.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(way(&|_| true, 2), [1, 2]);
        assert_eq!(way(&|_| true, 3), [1, 2, 3]);
        assert_eq!(way(&|_| false, 2), [2]);
        assert_eq!(way(&|s| s == 0, 2), [1, 2]);
        assert_eq!(way(&|s| s == 0, 3), [1, 3]);
    }

    fn task_force(route: &[u32]) -> TaskForce {
        TaskForce {
            id: TaskForceId(0),
            owner: EmpireId(0),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(0),
            rings: Rings::default(),
            travel: None,
            route: route.iter().map(|&s| StarId(s)).collect(),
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
        }
    }

    #[test]
    fn legs_cost_by_route_kind() {
        let g = galaxy();
        let c = costs();
        let cost = |a, b| leg_cost(&c, &g, StarId(a), StarId(b)).unwrap();
        assert_eq!(cost(0, 1), Fixed::from_int(50));
        assert_eq!(cost(2, 1), Fixed::from_int(60));
        assert_eq!(cost(3, 2), Fixed::ONE, "a wormhole costs 1");
        // No lane: off road, sqrt(109) x 7 x 10.
        let off = cost(0, 2).to_f64();
        assert!((off - 109f64.sqrt() * 70.0).abs() < 0.01, "{off}");
    }

    #[test]
    fn a_task_force_moves_on_and_keeps_what_is_left() {
        let g = galaxy();
        let speed = Fixed::from_int(40);
        let mut tf = task_force(&[1, 2]);
        advance(&mut tf, speed, &costs(), &g, |_| false);
        let leg = tf.travel.unwrap();
        assert_eq!((leg.to, leg.progress), (StarId(1), speed));
        assert_eq!(
            tf.route,
            [StarId(2)],
            "the star it set off for leaves the route"
        );
        // Turn 2: reaches star 1 with 30 to spare and goes on.
        advance(&mut tf, speed, &costs(), &g, |_| false);
        assert_eq!(tf.star, StarId(1));
        let leg = tf.travel.unwrap();
        assert_eq!((leg.to, leg.progress), (StarId(2), Fixed::from_int(30)));
        assert!(tf.route.is_empty());
        // Turn 3: arrives and stays.
        advance(&mut tf, speed, &costs(), &g, |_| false);
        assert_eq!((tf.star, tf.travel), (StarId(2), None));
        advance(&mut tf, speed, &costs(), &g, |_| false);
        assert_eq!((tf.star, tf.travel), (StarId(2), None));
    }

    #[test]
    fn another_empire_stops_a_task_force_for_the_turn() {
        let g = galaxy();
        let speed = Fixed::from_int(40);
        let mut tf = task_force(&[1, 2]);
        advance(&mut tf, speed, &costs(), &g, |_| false);
        advance(&mut tf, speed, &costs(), &g, |s| s == StarId(1));
        assert_eq!((tf.star, tf.travel), (StarId(1), None));
        assert_eq!(tf.route, [StarId(2)]);
        advance(&mut tf, speed, &costs(), &g, |s| s == StarId(1));
        assert_eq!(tf.travel.unwrap().progress, speed, "it leaves next turn");
    }

    #[test]
    fn a_wormhole_takes_one_turn() {
        let g = galaxy();
        let mut tf = task_force(&[3]);
        tf.star = StarId(2);
        advance(&mut tf, Fixed::ONE, &costs(), &g, |_| false);
        assert_eq!((tf.star, tf.travel), (StarId(3), None));
    }

    #[test]
    fn the_slowest_ship_sets_the_speed() {
        use crate::fleet::{Design, HullKind, Ship};
        let d = |v| Design {
            data: None,
            name: String::new(),
            kind: HullKind::Star,
            mission: 0,
            warp_speed: Fixed::from_int(v),
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let designs = [d(85), d(60), d(0)];
        let ship = |i: u32, design| Ship {
            id: moo3_core::ShipId(i),
            owner: EmpireId(0),
            design,
            star: StarId(0),
            task_force: Some(TaskForceId(0)),
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        };
        let ships = [ship(0, 0), ship(1, 1), ship(2, 2)];
        let mut tf = task_force(&[]);
        tf.rings.core = vec![moo3_core::ShipId(0)];
        tf.rings.pickets = vec![moo3_core::ShipId(1)];
        assert_eq!(speed(&designs, &ships, &tf), Fixed::from_int(60));
        tf.rings.escorts = vec![moo3_core::ShipId(2)];
        assert_eq!(speed(&designs, &ships, &tf), Fixed::ONE, "never below 1");
        assert_eq!(speed(&designs, &ships, &task_force(&[])), Fixed::ONE);
    }
}
