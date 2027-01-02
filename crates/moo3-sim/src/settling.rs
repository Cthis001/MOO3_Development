//! Where computer empires send their colony ships (the military ministry,
//! pass 64; see `docs/reverse-engineering/ai.md`, "Settling new planets").
//!
//! Each empire keeps a list of the unowned planets it has scanned
//! (`tColonyRequest`s, military `+0x1d0`, filled by planet slot 167 and
//! emptied by slot 169). Each turn (`0x6274c0`) a free colony ship draws one
//! of them (`0x6248f0`), weighted by what the planet is worth to the
//! colonists aboard (planet slot `0x264`, `0x6a81e0`), and is sent there.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x624670: Adds a planet to the request list when an empire's scan of it is raised.
// - 0x624e90: Drops a planet from every empire's request list when it is taken.
// - 0x625a70: A colony ship's target: the player's list first (empty for computers), else the draw
//   the port makes.
// - 0x6d3b40: A free scout's star for the explore step.
// - 0x462300: A colony landing or a planet that may be asked for.
// - 0x462320: A colony landing or a planet that may be asked for.
// - 0x5a6ec0: A colony landing or a planet that may be asked for.
// - 0x63c3c0: A colony landing or a planet that may be asked for.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use moo3_core::{EmpireId, Fixed, GameRng, StarId};

use crate::fog::Fog;
use crate::galaxy::Galaxy;
use crate::homeworld::ColonyRegion;
use crate::lanes::Lane;
use crate::system::{People, Planet, Region, StarSystem};
use crate::travel::TravelCosts;

/// How far the system report looks along the lanes (the `9` passed to star
/// slots `0xb0`, `0xb4` and `0xb8`).
const REACH: u8 = 9;

/// A decimal the original keeps as text (`0x92a2a3` and on).
fn dec(text: &str) -> Fixed {
    Fixed::parse_decimal(text).unwrap_or(Fixed::ZERO)
}

/// One region's worth to a colony (`0x6c1ea0`): with its population limit
/// `L`, fertility growth rate `g` and full farm and mine output `F` and `M`,
/// `(2L / 3)² + (300g - 2)² + (F + 1)² + M²`.
pub(crate) fn region_value(r: &ColonyRegion, growth: Fixed) -> Fixed {
    let a = (r.limit * Fixed::from_int(2)).div_int(3);
    let b = growth * Fixed::from_int(300) - Fixed::from_int(2);
    let c = r.food + Fixed::ONE;
    let d = r.minerals;
    a * a + b * b + c * c + d * d
}

/// Planet slot `0x260` (`0x6a80f0`): the regions' worth, times the square of
/// the planet's gravity efficiency for the race.
pub(crate) fn base_value(regions: &[ColonyRegion], gravity: Fixed, growth: &[Fixed]) -> Fixed {
    let sum = regions.iter().rev().fold(Fixed::ZERO, |a, r| {
        let g = growth.get(r.fertility).copied().unwrap_or(Fixed::ZERO);
        a + region_value(r, g)
    });
    sum * (gravity * gravity)
}

/// The empires with something at each star, as the original keeps a system
/// object for each (`tSystemImp`), and whether it is a planet (slot 75) or
/// only people on planets nobody owns, outposts among them, or regions it
/// lost there and still lists ([`crate::system::OldClaim`]; slot 78).
pub(crate) type Present = Vec<Vec<(EmpireId, bool)>>;

pub(crate) fn present(systems: &[Option<StarSystem>]) -> Present {
    let at = |s: &Option<StarSystem>| {
        let mut out: Vec<(EmpireId, bool)> = Vec::new();
        let planets = s.iter().flat_map(|s| &s.planets);
        for e in planets.clone().filter_map(|p| p.owner) {
            if !out.iter().any(|&(o, _)| o == e) {
                out.push((e, true));
            }
        }
        let unowned = planets.filter(|p| p.owner.is_none());
        for e in unowned
            .flat_map(|p| &p.body.regions)
            .filter_map(|r| r.holder)
            .chain(s.iter().flat_map(|s| &s.old_claims).map(|c| c.empire))
        {
            if !out.iter().any(|&(o, _)| o == e) {
                out.push((e, false));
            }
        }
        out
    };
    systems.iter().map(at).collect()
}

/// Whether a star is within `me`'s borders, as the Planets screen's Within
/// Borders asks (`0x4ce398`): it has a system there ([`present`]), or the star
/// is enclosed by its systems.
pub fn within_borders(state: &crate::GameState, me: EmpireId, star: StarId) -> bool {
    let system = state.galaxy.systems.get(star.0 as usize);
    let there = system.map(|s| present(std::slice::from_ref(s)));
    there.is_some_and(|p| p.iter().flatten().any(|&(e, _)| e == me))
        || crate::frontier::inside(&state.galaxy, &state.fog, me, star)
}

/// Whether any empire but `me` is at a star (`0x4c7d30`, the Planets
/// screen's No Enemy Presence): it has a system there ([`present`]) or a task
/// force waiting. Nothing about war, treaties or what `me` can see is asked.
pub fn others_at(state: &crate::GameState, me: EmpireId, star: StarId) -> bool {
    let system = state.galaxy.systems.get(star.0 as usize);
    let there = system.map(|s| present(std::slice::from_ref(s)));
    let settled = there.is_some_and(|p| p.iter().flatten().any(|&(e, _)| e != me));
    settled
        || state
            .fleets
            .task_forces
            .iter()
            .any(|t| t.active() && t.star == star && t.travel.is_none() && t.owner != me)
}

/// The ways out of each star that computer empires use: star lanes, then
/// wormholes, each in the galaxy's order. Off-road links are left out: the
/// route tree (`0x6d2e70`, flag 8) and the walks around a star (`0x6d5f20`,
/// `0x6d6370`, `0x6d67a0`) all skip a link whose slot 15 says off-road.
#[derive(Debug, Clone, Default)]
pub(crate) struct Links {
    /// The stars one link away from each star.
    pub near: Vec<Vec<usize>>,
    /// What going there costs, by the same index.
    cost: Vec<Vec<Fixed>>,
}

pub(crate) fn links(galaxy: &Galaxy, costs: &TravelCosts) -> Links {
    let near = join(galaxy, galaxy.lanes.iter());
    let cost = near
        .iter()
        .enumerate()
        .map(|(a, l)| {
            l.iter()
                .map(|&b| {
                    crate::travel::leg_cost(costs, galaxy, StarId(a as u32), StarId(b as u32))
                        .unwrap_or(Fixed::ZERO)
                })
                .collect()
        })
        .collect();
    Links { near, cost }
}

/// The stars one link away from each star, off-road links too.
pub(crate) fn neighbours(galaxy: &Galaxy) -> Vec<Vec<usize>> {
    join(galaxy, galaxy.lanes.iter().chain(&galaxy.offroad))
}

fn join<'a>(galaxy: &Galaxy, lanes: impl Iterator<Item = &'a Lane>) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); galaxy.stars.len()];
    let mut add = |a: StarId, b: StarId| {
        let (a, b) = (a.0 as usize, b.0 as usize);
        if a == b || a >= out.len() || b >= out.len() || out[a].contains(&b) {
            return;
        }
        out[a].push(b);
        out[b].push(a);
    };
    for l in lanes {
        add(l.from, l.to);
    }
    for w in &galaxy.wormholes {
        add(w.a, w.b);
    }
    out
}

/// What an empire's AI sees around a star (star slot `0xa8`, `0x6d5f20`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// A colony of its own lies within [`REACH`] steps through systems it
    /// has explored, with no other empire's colony on the way (slot
    /// `0xb4`).
    pub reach: bool,
    /// Every link from the star is known to it and leads only to its own
    /// systems (slot `0x94`).
    pub interior: bool,
    pub own_colony: bool,
    pub own_outpost: bool,
    /// Another empire has a colony in a neighbouring system it explored.
    pub enemy_near: bool,
    pub other_colony: bool,
    pub other_outpost: bool,
    /// Counted along every path out of the star (slot `0xb8`), when it has
    /// nothing here and the star is not interior: systems with nobody
    /// there, those it has colonies in at interior and other stars, other
    /// empires with colonies in a system and with outposts only (each
    /// once a system, full allies left out), and whether its capital was
    /// met.
    pub empty: i64,
    pub own_interior: i64,
    pub own_border: i64,
    pub foreign_colonies: i64,
    pub foreign_outposts: i64,
    pub capital: bool,
}

/// What the report reads about the galaxy.
pub(crate) struct Map<'a> {
    pub systems: &'a [Option<StarSystem>],
    pub links: &'a Links,
    pub fog: &'a Fog,
    pub diplomacy: &'a crate::diplomacy::Diplomacy,
    /// The empire's capital: its home star.
    pub home: Option<StarId>,
    /// By star, whether it lies inside the empire
    /// ([`crate::frontier::inside`]). `None` by the older rule: wherever the
    /// empire knows every lane. Only the report reads it.
    pub inside: Option<&'a [bool]>,
    /// When a colony beside the star that the empire has not explored counts
    /// as an enemy's ([`Map::report`]).
    pub unexplored: Unexplored,
}

/// Whether a colony at a star an empire has not explored counts as one it
/// knows of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unexplored {
    /// Never, as until network protocol 125
    /// ([`crate::PastRules::unexplored_uncounted`]). Also for a map whose
    /// report nobody asks for.
    Never,
    /// When it has met the empire whose number is the colony's place in the
    /// star's list of systems: the original's fault (`0x6d5f20` gives
    /// `0x5bdf80` the place, docs/original-bugs.md).
    ByPlace,
    /// When it has met the colony's owner: in a game of version 1.3
    /// ([`crate::GameState::counts_settlers`]).
    ByOwner,
}

impl Map<'_> {
    fn planets(&self, star: usize) -> &[Planet] {
        self.systems
            .get(star)
            .and_then(|s| s.as_ref())
            .map_or(&[], |s| s.planets.as_slice())
    }

    fn explored(&self, empire: EmpireId, star: usize) -> bool {
        self.fog.is_explored(empire, StarId(star as u32))
    }

    /// Whether a way may go on from the star (`0x6d33f0`): the empire has
    /// planets or people there itself, or still lists a region it lost
    /// there ([`crate::system::OldClaim`]), or it has explored the star and
    /// every empire of which the same is true, the Guardian too, has a
    /// treaty in force with it (`0x5be1d0`).
    pub(crate) fn passes(&self, empire: EmpireId, star: usize) -> bool {
        let system = self.systems.get(star).and_then(Option::as_ref);
        let there = || {
            let planets = self.planets(star).iter().flat_map(|p| {
                p.owner
                    .into_iter()
                    .chain(p.body.regions.iter().filter_map(|r| r.holder))
            });
            planets.chain(
                system
                    .iter()
                    .flat_map(|s| s.old_claims.iter().map(|c| c.empire)),
            )
        };
        there().any(|e| e == empire)
            || self.explored(empire, star) && there().all(|e| self.diplomacy.in_treaty(empire, e))
    }

    /// Slot `0x94` (`0x6d5740`): each link from the star is known to the
    /// empire (one end explored) and enclosed by its systems.
    fn interior(&self, empire: EmpireId, star: usize) -> bool {
        if let Some(inside) = self.inside {
            return inside.get(star).copied().unwrap_or(true);
        }
        self.links.near.get(star).map_or(true, |l| {
            l.iter()
                .all(|&n| self.explored(empire, star) || self.explored(empire, n))
        })
    }

    fn own_colony(&self, empire: EmpireId, star: usize) -> bool {
        self.planets(star).iter().any(|p| p.owner == Some(empire))
    }

    fn foreign_colony(&self, empire: EmpireId, star: usize) -> bool {
        self.planets(star)
            .iter()
            .any(|p| p.owner.is_some_and(|o| o != empire))
    }

    /// Slot `0xb4` from each neighbour: the nearest systems first, so a
    /// walk of at most [`REACH`] steps.
    fn reaches(&self, empire: EmpireId, star: usize) -> bool {
        let mut seen = vec![false; self.links.near.len()];
        let mut queue = VecDeque::new();
        if let Some(s) = seen.get_mut(star) {
            *s = true;
        }
        queue.push_back((star, 0u8));
        while let Some((s, d)) = queue.pop_front() {
            if d >= REACH {
                continue;
            }
            for &n in self.links.near.get(s).map_or(&[][..], |l| l.as_slice()) {
                if seen[n] {
                    continue;
                }
                seen[n] = true;
                if !self.explored(empire, n) {
                    continue;
                }
                if self.own_colony(empire, n) {
                    return true;
                }
                if self.foreign_colony(empire, n) {
                    continue;
                }
                queue.push_back((n, d + 1));
            }
        }
        false
    }

    /// Slot `0xb0` (`0x6d6370`): every way on from `star` within `depth`
    /// steps is explored and ends at one of the empire's colonies or at a
    /// dead end.
    fn enclosed(&self, empire: EmpireId, star: usize, depth: u8, path: &mut Vec<usize>) -> bool {
        if !self.explored(empire, star) {
            return false;
        }
        if self.own_colony(empire, star) {
            return true;
        }
        if depth == 0 {
            return false;
        }
        path.push(star);
        let mut all = true;
        for &n in self.links.near.get(star).map_or(&[][..], |l| l.as_slice()) {
            if !path.contains(&n) && !self.enclosed(empire, n, depth - 1, path) {
                all = false;
            }
        }
        path.pop();
        all
    }

    /// A full ally of the empire's, whom the report leaves out
    /// (`0x5be280`, test `0x17`).
    fn ally(&self, empire: EmpireId, other: EmpireId) -> bool {
        crate::colonize::treaty(self.diplomacy, empire, other)
            == Some(crate::diplomacy::FULL_ALLIANCE)
    }

    /// Whether the empire has met `other`.
    fn met(&self, empire: EmpireId, other: EmpireId) -> bool {
        self.diplomacy
            .relation(empire, other)
            .is_some_and(|r| r.contact != 0)
    }

    /// Slot `0xb8` (`0x6d67a0`): count what lies along every path out.
    fn count(
        &self,
        present: &Present,
        empire: EmpireId,
        star: usize,
        depth: u8,
        path: &mut Vec<usize>,
        r: &mut Report,
    ) {
        if !self.explored(empire, star) {
            return;
        }
        let (mut own, mut other) = (false, false);
        for &(e, colony) in &present[star] {
            if e == empire {
                if colony {
                    if self.home == Some(StarId(star as u32)) {
                        r.capital = true;
                    }
                    if self.interior(empire, star) {
                        r.own_interior += 1;
                    } else {
                        r.own_border += 1;
                    }
                    own = true;
                }
            } else if !self.ally(empire, e) {
                if colony {
                    r.foreign_colonies += 1;
                } else {
                    r.foreign_outposts += 1;
                }
                other = true;
            }
        }
        if !own && !other {
            r.empty += 1;
        }
        if own {
            return;
        }
        path.push(star);
        for &n in self.links.near.get(star).map_or(&[][..], |l| l.as_slice()) {
            if !path.contains(&n) && depth > 1 {
                self.count(present, empire, n, depth - 1, path, r);
            }
        }
        path.pop();
    }

    /// Star slot `0xa8` for `empire` at `star`.
    pub(crate) fn report(&self, present: &Present, empire: EmpireId, star: usize) -> Report {
        let mut r = Report {
            interior: self.interior(empire, star),
            reach: self.reaches(empire, star),
            ..Report::default()
        };
        let mut own_here = false;
        for &(e, colony) in &present[star] {
            if e == empire {
                r.own_colony |= colony;
                r.own_outpost |= !colony;
                own_here = true;
            } else if !self.ally(empire, e) {
                r.other_colony |= colony;
                r.other_outpost |= !colony;
            }
        }
        let near = self.links.near.get(star).map_or(&[][..], |l| l.as_slice());
        let foreign =
            |&(e, colony): &(EmpireId, bool)| colony && e != empire && !self.ally(empire, e);
        r.enemy_near = near.iter().any(|&n| match self.explored(empire, n) {
            true => present[n].iter().any(foreign),
            false => present[n].iter().enumerate().any(|(place, there)| {
                foreign(there)
                    && match self.unexplored {
                        Unexplored::Never => false,
                        Unexplored::ByPlace => self.met(empire, EmpireId(place as u32)),
                        Unexplored::ByOwner => self.met(empire, there.0),
                    }
            }),
        });
        if own_here || r.interior {
            return r;
        }
        let mut path = vec![star];
        for &n in near {
            if self.enclosed(empire, n, REACH, &mut path) {
                self.count(present, empire, n, REACH, &mut path, &mut r);
            }
        }
        r
    }
}

/// The report's factor on a planet's worth (`0x6a81e0`, the AI branch),
/// before it is squared. 0 when no colony of the empire is in reach.
pub(crate) fn situation(r: &Report) -> Fixed {
    if r.reach {
        listed_situation(r)
    } else {
        Fixed::ZERO
    }
}

/// The same for a planet on one of the empire's own lists (mode 1), which
/// need not be in reach of a colony.
pub(crate) fn listed_situation(r: &Report) -> Fixed {
    let mut f = Fixed::ONE;
    if r.enemy_near {
        f = f * dec("0.6");
    }
    if r.own_colony {
        f = f * if r.other_colony {
            dec("1.5")
        } else if r.other_outpost {
            dec("1.2")
        } else {
            dec("0.8")
        };
    } else if r.other_outpost {
        f = f * dec("0.5");
    } else if r.other_colony {
        f = f * dec("0.3");
    } else if r.interior {
        f = f * dec("0.9");
    } else {
        f = f * dec("0.5");
        for _ in 0..r.foreign_colonies {
            f = f * dec("0.3");
        }
        for _ in 0..r.foreign_outposts {
            f = f * dec("0.6");
        }
        if r.foreign_colonies == 0 && r.foreign_outposts == 0 {
            let g = Fixed::ONE
                + dec("0.25") * Fixed::from_int(r.empty)
                + dec("0.5") * Fixed::from_int(r.own_border)
                + Fixed::from_int(r.own_interior)
                + Fixed::from_int(i64::from(r.capital));
            f = f * g;
        }
    }
    f
}

/// Whether `empire`, whose own people are `own`, may settle a region of a
/// planet nobody owns: it is not another empire's, and nobody lives there
/// but its own people.
pub(crate) fn free(r: &Region, empire: EmpireId, own: Option<People>) -> bool {
    r.holder.map_or(true, |h| h == empire) && r.others().filter(|_| r.people != own).is_none()
}

/// What the people on a planet nobody owns do to its worth (`0x6a81e0`):
/// twice as much where the empire has more than 0.25 people there, twice
/// where another empire has, twice again where both have, and twice with
/// natives of one unit or more. `None` with no region [`free`]: the
/// planet is worth nothing.
/// An empire that has its outpost there needs only 0.1.
pub(crate) fn peopled(planet: &Planet, empire: EmpireId, own: Option<People>) -> Option<i64> {
    let regions = &planet.body.regions;
    if !regions.iter().any(|r| free(r, empire, own)) {
        return None;
    }
    let of = |holder: Option<EmpireId>| {
        let held = regions.iter().filter(|r| r.holder == holder);
        held.fold(Fixed::ZERO, |a, r| a + r.population)
    };
    let outpost = planet.outpost_of();
    let many = |e: EmpireId| {
        let few = if outpost == Some(e) { "0.1" } else { "0.25" };
        of(Some(e)) > dec(few)
    };
    let ours = many(empire);
    let theirs = regions
        .iter()
        .filter_map(|r| r.holder)
        .any(|h| h != empire && many(h));
    let twice = [ours, theirs, ours && theirs, of(None) >= Fixed::ONE];
    Some(twice.iter().filter(|&&t| t).fold(1, |f, _| f * 2))
}

/// A planet's worth as a target (`0x6a81e0` in mode 0): the base value,
/// divided by 4 when the climate is 4 or 5 classes worse than the empire
/// can terraform away and by 8 beyond that, times the situation factor
/// squared; rounded up.
pub(crate) fn target_value(base: Fixed, class: i64, terraform: i64, f: Fixed) -> i64 {
    let c = class - terraform;
    let mut v = base;
    if c >= 4 {
        v = if c < 6 { v.div_int(4) } else { v.div_int(8) };
    }
    crate::projects::ceil(v * (f * f))
}

/// A listed planet's worth (`0x6a81e0` in mode 1): the climate does not
/// count.
pub(crate) fn listed_value(base: Fixed, f: Fixed) -> i64 {
    crate::projects::ceil(base * (f * f))
}

/// The original's weighted list in its plain mode (`0x420090(0)`): each
/// entry counts with its weight, and only entries of at least half the
/// largest weight (rounded up) take part. Entries go in at the front, so
/// the draw walks them last to first. One roll of `rng`.
pub(crate) fn draw<T: Copy>(entries: &[(T, i64)], rng: &mut GameRng) -> Option<T> {
    crate::ground::top_pick(entries, dec("0.5"), rng)
}

/// The cheapest ways out of `sources` (`0x6d3520`): each star reached, with
/// the star before it on its way (itself for a source). With an empire,
/// only by the links it knows, and on from a star only if it may pass it
/// ([`Map::passes`], flag 2); without one, by every link (flag 4).
fn tree(
    links: &Links,
    knows: Option<(&Map<'_>, EmpireId)>,
    sources: &[usize],
) -> Vec<Option<usize>> {
    let n = links.near.len();
    let explored = |s: usize| knows.map_or(true, |(m, e)| m.explored(e, s));
    let passes: Vec<bool> = (0..n)
        .map(|s| knows.map_or(true, |(m, e)| m.passes(e, s)))
        .collect();
    let mut best: Vec<Option<Fixed>> = vec![None; n];
    let mut prev = vec![None; n];
    let mut heap = BinaryHeap::new();
    for &s in sources {
        if s < n && best[s].is_none() {
            best[s] = Some(Fixed::ZERO);
            prev[s] = Some(s);
            heap.push(Reverse((Fixed::ZERO, s)));
        }
    }
    while let Some(Reverse((cost, s))) = heap.pop() {
        if best[s] != Some(cost) || !(passes[s] || prev[s] == Some(s)) {
            continue;
        }
        for (&m, &leg) in links.near[s].iter().zip(&links.cost[s]) {
            if !(explored(s) || explored(m)) {
                continue;
            }
            let c = cost + leg;
            if best[m].map_or(true, |b| c < b) {
                best[m] = Some(c);
                prev[m] = Some(s);
                heap.push(Reverse((c, m)));
            }
        }
    }
    prev
}

fn way(prev: &[Option<usize>], to: usize) -> Option<Vec<StarId>> {
    let mut out = Vec::new();
    let mut at = to;
    loop {
        let before = (*prev.get(at)?)?;
        if before == at {
            break;
        }
        out.push(StarId(at as u32));
        at = before;
    }
    out.reverse();
    Some(out)
}

/// The stars from `from` to `to` (not counting `from`) along the cheapest
/// lanes and wormholes the empire knows, or `None` when there is no such
/// way (`0x6d3c50`, `0x6d3d30`).
pub(crate) fn route(
    map: &Map<'_>,
    empire: EmpireId,
    from: usize,
    to: usize,
) -> Option<Vec<StarId>> {
    way(&tree(map.links, Some((map, empire)), &[from]), to)
}

/// The same along any lane or wormhole, known or not (`0x6d3f40` with
/// flags 4).
pub(crate) fn any_route(links: &Links, from: usize, to: usize) -> Option<Vec<StarId>> {
    way(&tree(links, None, &[from]), to)
}

/// The cheapest known ways out of any of several stars (`0x6d3c50` over a
/// list of them, `0x6d3d30` for one star).
pub(crate) struct Ways(Vec<Option<usize>>);

impl Ways {
    pub(crate) fn from(map: &Map<'_>, empire: EmpireId, sources: &[usize]) -> Self {
        Self(tree(map.links, Some((map, empire)), sources))
    }

    /// The source the cheapest way to `to` starts at, and the stars after
    /// it on that way.
    pub(crate) fn to(&self, to: usize) -> Option<(StarId, Vec<StarId>)> {
        let mut at = to;
        loop {
            let before = (*self.0.get(at)?)?;
            if before == at {
                return Some((StarId(at as u32), way(&self.0, to)?));
            }
            at = before;
        }
    }
}

/// Steps along the cheapest known way from any of `sources` to every star,
/// or `None` where there is no way.
pub(crate) fn hops(map: &Map<'_>, empire: EmpireId, sources: &[usize]) -> Vec<Option<u32>> {
    let prev = tree(map.links, Some((map, empire)), sources);
    (0..prev.len())
        .map(|s| way(&prev, s).map(|w| w.len() as u32))
        .collect()
}

/// The scouting weight of an unexplored star (`0x65a0b0`): `30 - 5 ×` the
/// stars on the way from the nearest colony (both ends counted; at least
/// 10, else 5), plus a bonus for how many steps the nearest scout is
/// away: 45, 30 and 20 for 1 to 3, `18 - 2(h - 3)` for 4 to 8, `6 - (h -
/// 8)` for 9 to 13, none beyond.
pub(crate) fn scout_weight(from_colonies: u32, from_scout: u32) -> i64 {
    let len = i64::from(from_colonies) + 1;
    let mut w = 30 - 5 * len;
    if w < 10 {
        w = 5;
    }
    let h = i64::from(from_scout);
    w + match h {
        1 => 45,
        2 => 30,
        3 => 20,
        4..=8 => 18 - 2 * (h - 3),
        9..=13 => 6 - (h - 8),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    #[test]
    fn routes_take_the_cheapest_known_lanes() {
        // 0 to 3 directly costs 10, by 1 and 2 costs 3; 4 hangs off 3.
        let mut links = Links {
            near: vec![Vec::new(); 6],
            cost: vec![Vec::new(); 6],
        };
        for (a, b, c) in [(0, 3, 10), (0, 1, 1), (1, 2, 1), (2, 3, 1), (3, 4, 1)] {
            for (x, y) in [(a, b), (b, a)] {
                links.near[x].push(y);
                links.cost[x].push(f(c));
            }
        }
        let stars = |v: &[u32]| Some(v.iter().map(|&s| StarId(s)).collect::<Vec<_>>());
        assert_eq!(any_route(&links, 0, 3), stars(&[1, 2, 3]));
        assert_eq!(any_route(&links, 0, 0), stars(&[]));
        // Star 5 has no lane, so there is no way to it.
        assert_eq!(any_route(&links, 0, 5), None);
    }

    #[test]
    fn region_value_sums_four_squares() {
        let r = ColonyRegion {
            limit: f(6),
            fertility: 0,
            food: f(2),
            minerals: f(1),
        };
        // (12/3)² + (300 × 1/64 - 2)² + 3² + 1² = 16 + 2.6875² + 9 + 1
        let g = Fixed::from_ratio(1, 64).unwrap();
        let b = Fixed::from_ratio(43, 16).unwrap();
        let want = f(26) + b * b;
        assert_eq!(region_value(&r, g), want);
        // Gravity squares in.
        let half = Fixed::from_ratio(1, 2).unwrap();
        assert_eq!(base_value(&[r], half, &[g]), want.div_int(4));
    }

    #[test]
    fn climate_divides_and_situation_squares() {
        assert_eq!(target_value(f(80), 3, 0, Fixed::ONE), 80);
        assert_eq!(target_value(f(80), 5, 0, Fixed::ONE), 20);
        assert_eq!(target_value(f(80), 7, 0, Fixed::ONE), 10);
        assert_eq!(target_value(f(80), 7, 2, Fixed::ONE), 20);
        assert_eq!(target_value(f(80), 0, 0, f(2)), 320);
        assert_eq!(target_value(f(80), 0, 0, Fixed::ZERO), 0);
    }

    #[test]
    fn people_on_a_planet_raise_its_worth() {
        let me = EmpireId(1);
        let mine = Some(People {
            species: 2,
            race: 4,
        });
        let natives = People {
            species: 9,
            race: 0,
        };
        let region = |holder: Option<u32>, people, tenths| Region {
            holder: holder.map(EmpireId),
            people,
            population: Fixed::from_int(tenths).div_int(10),
            ..crate::planet_buildings::tests::region([None; 3], 0)
        };
        let worth = |regions: Vec<Region>| {
            let mut p = crate::planet_buildings::tests::planet(Vec::new());
            p.owner = None;
            p.body.regions = regions;
            peopled(&p, me, mine)
        };
        let empty = || region(None, None, 0);
        let ours = |n| region(Some(1), mine, n);
        let theirs = |n| {
            region(
                Some(2),
                Some(People {
                    species: 3,
                    race: 5,
                }),
                n,
            )
        };
        let wild = |n| region(None, Some(natives), n);
        assert_eq!(worth(vec![empty()]), Some(1));
        // Too few to count, then enough.
        assert_eq!(worth(vec![empty(), ours(2), theirs(2), wild(9)]), Some(1));
        assert_eq!(worth(vec![ours(3)]), Some(2));
        assert_eq!(worth(vec![empty(), theirs(3)]), Some(2));
        assert_eq!(worth(vec![ours(3), theirs(3)]), Some(8));
        assert_eq!(worth(vec![empty(), wild(10)]), Some(2));
        assert_eq!(worth(vec![ours(3), theirs(3), wild(10)]), Some(16));
        // Nowhere to land.
        assert_eq!(worth(vec![theirs(3), wild(10)]), None);
    }

    /// Whoever is settled over still counts as being at the star, as the
    /// original's saves show it (turn 72 of one game: star 37, orbit 6).
    #[test]
    fn people_settled_over_stay_listed_at_the_star() {
        let (me, winner) = (EmpireId(1), EmpireId(2));
        let region = |holder: Option<EmpireId>| Region {
            holder,
            population: Fixed::ONE,
            ..crate::planet_buildings::tests::region([None; 3], 0)
        };
        let mut p = crate::planet_buildings::tests::planet(Vec::new());
        p.owner = None;
        p.body.regions = vec![region(Some(me)), region(None), region(Some(winner))];
        let orbit = p.orbit;
        let mut s = StarSystem {
            star: crate::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: Fixed::ONE,
                mass: Fixed::ONE,
                radius: Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: vec![p],
            blockaded: Vec::new(),
            old_claims: Vec::new(),
        };
        let at = |s: &StarSystem| present(&[Some(s.clone())])[0].clone();
        assert_eq!(at(&s), [(me, false), (winner, false)]);
        assert_eq!(s.listed_regions(), [(me, 0, 0), (winner, 0, 2)]);

        s.settle_claims(orbit, winner);
        s.planets[0].owner = Some(winner);
        for r in &mut s.planets[0].body.regions {
            r.holder = None;
        }
        assert_eq!(at(&s), [(winner, true), (me, false)]);
        assert_eq!(s.old_claims.len(), 1);
        // What the lost region makes still counts for who lists it.
        assert_eq!(s.listed_regions(), [(me, 0, 0)]);

        // Left empty and settled by the one listed there: its entry goes.
        s.planets[0].owner = None;
        s.settle_claims(orbit, me);
        assert!(s.old_claims.is_empty());
    }

    #[test]
    fn situation_factors() {
        let none = Report::default();
        assert_eq!(situation(&none), Fixed::ZERO);
        let open = Report {
            reach: true,
            empty: 4,
            own_interior: 1,
            ..Report::default()
        };
        // 0.5 × (1 + 0.25 × 4 + 1)
        assert_eq!(
            situation(&open),
            dec("0.5") * (Fixed::ONE + dec("0.25") * f(4) + f(1))
        );
        let home = Report {
            reach: true,
            own_colony: true,
            other_colony: true,
            ..Report::default()
        };
        assert_eq!(situation(&home), dec("1.5"));
        let crowded = Report {
            reach: true,
            enemy_near: true,
            foreign_colonies: 2,
            ..Report::default()
        };
        assert_eq!(
            situation(&crowded),
            dec("0.6") * dec("0.5") * dec("0.3") * dec("0.3")
        );
    }

    #[test]
    fn scout_weights() {
        // A neighbour of a colony, one step from a scout.
        assert_eq!(scout_weight(1, 1), 20 + 45);
        // Far from colonies: the base drops to 5.
        assert_eq!(scout_weight(4, 2), 5 + 30);
        assert_eq!(scout_weight(0, 4), 25 + 16);
        assert_eq!(scout_weight(2, 9), 15 + 5);
        assert_eq!(scout_weight(2, 14), 15);
    }

    #[test]
    fn draw_keeps_the_upper_half() {
        // 10 and 6 take part (threshold 5); 4 never does.
        let entries = [(0, 10), (1, 4), (2, 6)];
        let mut seen = [0; 3];
        for seed in 0..200 {
            let mut rng = GameRng::stream(seed, &[1]);
            seen[draw(&entries, &mut rng).unwrap()] += 1;
        }
        assert_eq!(seen[1], 0);
        assert!(seen[0] > seen[2] && seen[2] > 0);
        assert_eq!(draw::<u8>(&[], &mut GameRng::stream(1, &[1])), None);
        assert_eq!(draw(&[(0, 0)], &mut GameRng::stream(1, &[1])), None);
    }
}
