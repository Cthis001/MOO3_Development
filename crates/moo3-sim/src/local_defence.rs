//! A computer empire's local defence (`0x629fd0`, pass 152; see
//! `docs/reverse-engineering/ai.md`, "Local defence"): before the
//! ship-ordering draw, each colony with room in its ship queue may order
//! an orbital or system ship for its own system.
//!
//! The empire's border and threatened stars come from how far its lanes
//! lead out of its own systems ([`crate::frontier`]).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x559f20: The empire's known technologies with a value.
// - 0x696c30: Planet slot 208: queues the MoblCent building.
// - 0x6a3790: Planet slot 373: its missile, fire and fighter bases.
// - 0x6a8fe0: Planet shields of a planet (PlanShld).

use crate::building::{design_near, hull_range};
use crate::command::Command;
use crate::fleet::{Design, HullKind};
use crate::modifiers::Tag;
use crate::projects::AppRule;
use crate::state::GameState;
use crate::system::Planet;
use moo3_core::{EmpireId, Fixed, GameRng, StarId};

/// The ships at a star above which a system defence may give up before
/// ordering a system ship (`0x9055d0`).
const SHIPS_BEFORE_GIVING_UP: i64 = 10;

/// The rank among the colonies (over their number) past which a
/// threatened colony tries again (`"0.8"` at `0x922567`).
fn least_defended() -> Fixed {
    Fixed::from_ratio(4, 5).unwrap_or(Fixed::ONE)
}

/// The weights of `0x62b850`'s system ship lottery, as the original passes
/// them: each a byte (bug 27 in `docs/original-bugs.md`). `counts` are the
/// system's ships by mission.
pub fn system_ship_weights(counts: &[i64; 10]) -> Vec<(u32, i64)> {
    let c = counts[0] + counts[1] + counts[3] + counts[4];
    let t = c + counts[5] + counts[6] + 1;
    let byte = |v: i64| v.rem_euclid(256);
    let mut out: Vec<(u32, i64)> = [0u32, 1, 3, 4]
        .iter()
        .map(|&m| (m, byte(1000 - counts[m as usize] * 1000 / t)))
        .collect();
    if c > 5 {
        out.push((5, byte(1000 - counts[5] * 1000 / t)));
    }
    if c > 10 {
        out.push((6, byte(1000 - counts[6] * 1000 / (t * 2))));
    }
    out.retain(|&(_, w)| w != 0);
    out
}

/// A design of `kind` for `mission` (`0x62b400(mission, kind)`): a size
/// drawn evenly from the mission's range, then the nearest design.
fn pick_design(
    designs: &[Design],
    mission: u32,
    kind: HullKind,
    max_hull: i64,
    rng: &mut GameRng,
) -> Option<u16> {
    let size = match hull_range(mission, max_hull) {
        Some((lo, hi)) => {
            let sizes: Vec<(i64, i64)> = (lo..=hi).map(|s| (s, 1)).collect();
            crate::ground::weighted_pick(&sizes, floor(), rng).unwrap_or(-1)
        }
        None => -1,
    };
    design_near(designs, mission, kind, size)
}

fn floor() -> Fixed {
    Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO)
}

/// Draw and remove one key of a 0.2-floor lottery (`0x62b670` and
/// `0x62b850` clear their lists' "squared" flag).
fn draw(entries: &mut Vec<(u32, i64)>, rng: &mut GameRng) -> Option<u32> {
    let k = crate::ground::plain_pick(entries, floor(), rng)?;
    if let Some(i) = entries.iter().position(|&(m, _)| m == k) {
        entries.remove(i);
    }
    Some(k)
}

/// The base codes a planetary defence looks for (`0x929eb8`; the last two
/// of its eight are empty).
const BASE_CODES: [&str; 6] = [
    "ShipYard", "FireBase", " MisBase", "SpcSupFB", " ReconFB", "AnFlotFB",
];

/// The deployment centre (`MoblCent`, planet slot 208).
const DEPLOYMENT_CENTRE: &str = "MoblCent";

/// A planetary defence (planet slot 209, `0x696de0`) from `offers`, the
/// military-queue buildings the planet can build, in map order. `have`
/// gives the planet's count of a base code (planet slot 373).
pub fn planetary_defence(
    offers: &[&AppRule],
    have: impl Fn(Tag) -> Fixed,
    rng: &mut GameRng,
) -> Option<Tag> {
    let plan_def = Tag::new(" PlanDef");
    let shield = Tag::new("PlanShld");
    let candidates: Vec<&AppRule> = offers
        .iter()
        .copied()
        .filter(|a| a.values.iter().any(|e| e.tag == plan_def))
        .collect();
    let shields: Vec<&AppRule> = candidates
        .iter()
        .copied()
        .filter(|a| a.values.iter().any(|e| e.tag == shield))
        .collect();
    let drawn = if shields.is_empty() {
        None
    } else {
        let i = rng.range_i64(0, shields.len() as i64);
        usize::try_from(i)
            .ok()
            .and_then(|i| shields.get(i))
            .map(|a| Tag::new(&a.id))
    };
    if candidates.is_empty() {
        return drawn;
    }
    let codes: Vec<Tag> = BASE_CODES.iter().map(|c| Tag::new(c)).collect();
    // Per code the building with the largest ` PlanDef` (the later on a
    // tie), and the same for buildings with no code.
    let mut slots: Vec<(Option<Tag>, Fixed)> = vec![(None, Fixed::ZERO); codes.len()];
    let mut no_code: (Option<Tag>, Fixed) = (None, Fixed::ZERO);
    for a in &candidates {
        let (mut coded, mut valued) = (false, false);
        let mut value = Fixed::ZERO;
        for e in &a.values {
            for (u, code) in codes.iter().enumerate() {
                if e.tag == *code {
                    coded = true;
                }
                if e.tag == plan_def {
                    valued = true;
                    value = e.value;
                }
                if coded && valued {
                    if slots[u].1 <= value {
                        slots[u] = (Some(Tag::new(&a.id)), value);
                    }
                    break;
                }
            }
            if coded && valued {
                break;
            }
        }
        if !coded && no_code.1 <= value {
            no_code = (Some(Tag::new(&a.id)), value);
        }
    }
    // The original looks for the building of the highest value whose code
    // the planet has none of, but starts from a -1 that becomes 4294967295
    // on the way (`0x6f4960`), so it never finds one. What is left: the
    // drawn shield, or of the codes the planet has none of the one with the
    // highest value (the later on a tie), unless the building with no code
    // is worth as much (original bug 161).
    if drawn.is_some() {
        return drawn;
    }
    let mut missing: Option<usize> = None;
    for (u, code) in codes.iter().enumerate() {
        if have(*code) == Fixed::ZERO && missing.map_or(true, |m| slots[u].1 >= slots[m].1) {
            missing = Some(u);
        }
    }
    let coded = missing.map_or((None, Fixed::ZERO), |m| slots[m]);
    if no_code.0.is_some() && no_code.1 >= coded.1 {
        no_code.0
    } else {
        coded.0
    }
}

/// The buildings `p` can add to its military queue, in map order
/// ([`GameState::building_offers`]).
fn security_offers<'a>(
    state: &GameState,
    me: EmpireId,
    rules: &'a crate::homeworld::RaceRules,
    known: &std::collections::BTreeSet<&str>,
    star: usize,
    p: &Planet,
) -> Vec<&'a AppRule> {
    let queue = crate::planet_buildings::Queue::Military;
    state.offers_among(me, &rules.research, known, star, p, queue)
}

/// A shipyard module in place of a ship too large for the planet `p` of
/// `star` (planet slot 206, `0x695f30`): `None` when the planet
/// already builds the empire's largest hull (`max_hull`) or has no
/// building to add to its military queue; else the cheapest module it can
/// build, or nothing when there is none (the ship is given up all the
/// same).
pub(crate) fn shipyard_module(
    state: &GameState,
    me: EmpireId,
    known: &std::collections::BTreeSet<&str>,
    max_hull: i64,
    star: usize,
    p: &Planet,
) -> Option<Option<Command>> {
    let rules = state.races.as_deref()?;
    if max_hull <= crate::planet_buildings::max_hull(&rules.research, p) {
        return None;
    }
    let offers = security_offers(state, me, rules, known, star, p);
    if offers.is_empty() {
        return None;
    }
    let cheapest = offers
        .iter()
        .filter(|a| a.hull_bld > 0 && !p.buildings.contains(&Tag::new(&a.id)))
        .min_by_key(|a| a.cost.map_or(i64::MAX, Fixed::round));
    Some(cheapest.map(|a| build(star, p, Tag::new(&a.id))))
}

/// Order a building in the military queue, at the place the queue's
/// length gives (the original passes it as the position).
fn build(star: usize, p: &Planet, tech: Tag) -> Command {
    Command::BuildBuilding {
        star: StarId(star as u32),
        orbit: p.orbit,
        tech,
        at: u8::try_from(p.ship_queue.len()).unwrap_or(u8::MAX),
    }
}

/// What the colonies' local defence reads of the empire, worked out once.
struct Ctx<'a> {
    me: EmpireId,
    rules: &'a crate::homeworld::RaceRules,
    known: std::collections::BTreeSet<&'a str>,
    designs: &'a [Design],
    max_hull: i64,
    /// Steps from the capital's star along known links, up to 11.
    jumps: Vec<Option<u32>>,
    home: Option<usize>,
    systems: i64,
    /// The empire's orbital ships at each planet.
    orbitals: crate::fleet::Stations,
    /// Its system ships at each star by mission (missions 0 to 9).
    system_ships: Vec<[i64; 10]>,
    /// Its system colony ships at each star.
    settlers: Vec<usize>,
    /// The planets its task forces are on their way to settle.
    targets: std::collections::BTreeSet<(StarId, u8)>,
}

impl Ctx<'_> {
    fn system_ship_count(&self, star: usize) -> i64 {
        self.system_ships.get(star).map_or(0, |m| m.iter().sum())
    }

    /// Queue items of class 6 (`0x62b2d0`): orbital ships, system ships
    /// without colony or outpost pods, and buildings (`0x58d7d0` gives 11
    /// for anything but a ground unit).
    fn class6(&self, p: &Planet) -> usize {
        p.ship_queue
            .iter()
            .filter(|i| {
                if i.building.is_some() {
                    return true;
                }
                if i.troop {
                    return false;
                }
                self.designs
                    .get(usize::from(i.design))
                    .is_some_and(|d| match d.kind {
                        HullKind::Orbital => true,
                        HullKind::System => d.colony_pods == 0 && d.outpost_pods == 0,
                        HullKind::Star => false,
                    })
            })
            .count()
    }

    fn offers(&self, state: &GameState, star: usize, p: &Planet) -> Vec<&AppRule> {
        security_offers(state, self.me, self.rules, &self.known, star, p)
    }

    /// A deployment centre (`0x62b000`, planet slot 208).
    fn deployment_centre(&self, state: &GameState, star: usize, p: &Planet) -> Option<Command> {
        if p.ship_queue.len() > 2 || self.class6(p) > 1 {
            return None;
        }
        let id = Tag::new(DEPLOYMENT_CENTRE);
        self.offers(state, star, p)
            .iter()
            .any(|a| Tag::new(&a.id) == id)
            .then(|| build(star, p, id))
    }

    /// Order `design` at the planet, or a shipyard module when its hull is
    /// too large there ([`Ctx::module`]).
    fn order(
        &self,
        state: &GameState,
        star: usize,
        p: &Planet,
        design: Option<u16>,
    ) -> Option<Option<Command>> {
        let d = design?;
        let size = self.designs.get(usize::from(d))?.hull_size;
        if size > crate::planet_buildings::max_hull(&self.rules.research, p) {
            return shipyard_module(state, self.me, &self.known, self.max_hull, star, p);
        }
        Some(Some(Command::BuildShips {
            star: StarId(star as u32),
            orbit: p.orbit,
            design: d,
            count: 1,
        }))
    }

    /// How many planets at `star` a system colony ship could settle
    /// (system slot 132, `0x6dbfe0`): nobody's, scanned, with a region
    /// where nobody lives; or one a task force is on its way to settle.
    fn open_planets(&self, state: &GameState, star: usize) -> usize {
        let planets = state.galaxy.systems.get(star).into_iter().flatten();
        planets
            .flat_map(|s| &s.planets)
            .filter(|p| {
                let open = p.owner.is_none()
                    && crate::fog::scan(p, self.me) >= crate::fog::Scan::Surface
                    && p.body.regions.iter().any(|r| {
                        r.holder.map_or(true, |h| h == self.me) && r.population <= Fixed::ZERO
                    });
                open || self.targets.contains(&(StarId(star as u32), p.orbit))
            })
            .count()
    }

    /// The empire's system colony ships at `star`, built or in its
    /// planets' queues (system slot 131, `0x6dbea0`).
    fn settling_ships(&self, state: &GameState, star: usize, ordered: &Ordered) -> usize {
        let settler = |design: u16| {
            self.designs
                .get(usize::from(design))
                .is_some_and(|d| d.kind == HullKind::System && d.colony_pods > 0)
        };
        let built = self.settlers.get(star).copied().unwrap_or(0);
        let planets = state.galaxy.systems.get(star).into_iter().flatten();
        let queued = planets
            .flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(self.me))
            .flat_map(|p| &p.ship_queue)
            .chain(ordered.at(star))
            .filter(|i| i.building.is_none() && !i.troop && settler(i.design));
        built + queued.count()
    }

    /// A system colony ship (`0x62b090`): mission 8, with at most two
    /// items in the queue and at most one of them a colony or outpost
    /// ship.
    fn system_colony_ship(
        &self,
        state: &GameState,
        star: usize,
        p: &Planet,
        rng: &mut GameRng,
    ) -> Option<Option<Command>> {
        let pods = p.ship_queue.iter().filter(|i| {
            i.building.is_none()
                && !i.troop
                && self
                    .designs
                    .get(usize::from(i.design))
                    .is_some_and(|d| d.colony_pods > 0 || d.outpost_pods > 0)
        });
        if p.ship_queue.len() > 2 || pods.count() > 1 {
            return None;
        }
        let d = pick_design(self.designs, 8, HullKind::System, self.max_hull, rng);
        self.order(state, star, p, d)
    }

    /// A system defence (`0x62a880`).
    fn system_defence(
        &self,
        state: &GameState,
        b: &moo3_data::rules::fleet::MilitaryBuild,
        star: usize,
        p: &Planet,
        rng: &mut GameRng,
    ) -> Option<Option<Command>> {
        if p.ship_queue.len() > 2 || self.class6(p) > 1 {
            return None;
        }
        let mine: Vec<&Planet> = state
            .galaxy
            .systems
            .get(star)
            .and_then(|s| s.as_ref())
            .map(|s| {
                s.planets
                    .iter()
                    .filter(|q| q.owner == Some(self.me))
                    .collect()
            })
            .unwrap_or_default();
        let ships = self.system_ship_count(star);
        let row = if mine.len() == 1 {
            0
        } else {
            let at = moo3_core::StarId(star as u32);
            let of = |q: &Planet| crate::military_ai::planet_defences(state, at, q);
            let own = of(p);
            let better = mine.iter().any(|q| q.orbit != p.orbit && of(q) > own);
            if better {
                2
            } else {
                1
            }
        };
        let r = b.planetary_defense[row];
        let chance = ((r.multiplier * Fixed::from_int(ships)).round() + r.base).min(r.cap);
        if rng.range_i64(0, 100) < chance {
            let offers = self.offers(state, star, p);
            let have = |code: Tag| -> Fixed {
                p.buildings
                    .iter()
                    .flat_map(|&b| crate::planet_buildings::values(&self.rules.research, b))
                    .filter(|v| v.tag == code)
                    .fold(Fixed::ZERO, |a, v| a + v.value)
            };
            if let Some(tech) = planetary_defence(&offers, have, rng) {
                return Some(Some(build(star, p, tech)));
            }
            let room = 3 * p.moons.len() as i64 + 3;
            let at = StarId(star as u32);
            if self.orbitals.at(self.me, at, p.orbit) < room {
                let mut missions = vec![(0, 1), (1, 1), (3, 1), (4, 1)];
                let m = match draw(&mut missions, rng) {
                    Some(0) => 2,
                    Some(m) => m,
                    None => 2,
                };
                let own = crate::planet_buildings::max_hull(&self.rules.research, p);
                let d = design_near(self.designs, m, HullKind::Orbital, own);
                if let Some(c) = self.order(state, star, p, d) {
                    return Some(c);
                }
            }
        }
        if ships > SHIPS_BEFORE_GIVING_UP {
            let give_up = ((ships - SHIPS_BEFORE_GIVING_UP) * 5).min(95);
            if rng.range_i64(0, 100) < give_up {
                return None;
            }
        }
        let counts = self.system_ships.get(star).copied().unwrap_or([0; 10]);
        let mut lottery = system_ship_weights(&counts);
        let design = loop {
            let m = draw(&mut lottery, rng)?;
            if m == 0 {
                if let Some(d) = pick_design(self.designs, 2, HullKind::System, self.max_hull, rng)
                {
                    break d;
                }
            }
            if let Some(d) = pick_design(self.designs, m, HullKind::System, self.max_hull, rng) {
                break d;
            }
        };
        self.order(state, star, p, Some(design))
    }
}

/// What an empire has ordered so far this turn into its planets' military
/// queues, by star and orbit. The original's orders take effect at once,
/// so each step sees the queues as the one before left them (none of the
/// queues in its saves holds more than three items, or a building twice).
#[derive(Debug, Clone, Default)]
pub struct Ordered(std::collections::BTreeMap<(usize, u8), Vec<crate::shipyard::BuildItem>>);

impl Ordered {
    /// Take note of `me`'s order `c`; other orders than a ship, a ground
    /// unit or a building are passed over.
    pub fn add(&mut self, state: &GameState, me: EmpireId, c: &Command) {
        let (star, orbit, item) = match c {
            Command::BuildShips {
                star,
                orbit,
                design,
                count,
            } => (star, orbit, state.ship_item(me, *design, *count).ok()),
            Command::RecruitTroops {
                star,
                orbit,
                kind,
                count,
            } => {
                let item = state.races.as_deref().and_then(|r| {
                    let mods = state.empire_modifiers(me);
                    let tag = Tag::new("mBuildAU");
                    let kind = usize::from(*kind);
                    let (add, mul) = (mods.add(tag), mods.mul(tag));
                    crate::ground::recruit_order(&r.research, kind, *count, add, mul)
                });
                (star, orbit, item)
            }
            Command::BuildBuilding {
                star, orbit, tech, ..
            } => {
                let item = state.building_item(me, *star, *orbit, *tech);
                (star, orbit, item.ok().map(|(i, _)| i))
            }
            _ => return,
        };
        let at = (star.0 as usize, *orbit);
        self.0.entry(at).or_default().extend(item);
    }

    /// The planet `p` of `star` with its orders in its military queue.
    pub fn applied(&self, star: usize, p: &Planet) -> Planet {
        let mut p = p.clone();
        let more = self.0.get(&(star, p.orbit)).into_iter().flatten();
        p.ship_queue.extend(more.cloned());
        p
    }

    fn at(&self, star: usize) -> impl Iterator<Item = &crate::shipyard::BuildItem> {
        self.0.range((star, 0)..=(star, u8::MAX)).flat_map(|e| e.1)
    }
}

/// The original's sort (`0x639e80`, most first): up to 20 items by picking
/// the most of the rest and swapping it into place (`0x63b990`), which can
/// move a tie past another. Longer lists go through a quicksort whose
/// pivots follow a counter every sort in the game moves on; the port keeps
/// their ties in order.
pub(crate) fn most_first<T, K: Ord>(items: &mut [T], key: impl Fn(&T) -> K) {
    if items.len() > 20 {
        items.sort_by_cached_key(|i| std::cmp::Reverse(key(i)));
        return;
    }
    for at in 0..items.len() {
        let mut most = at;
        for next in at + 1..items.len() {
            if key(&items[next]) > key(&items[most]) {
                most = next;
            }
        }
        items.swap(at, most);
    }
}

/// An empire's colonies, the most defended first (planet slot 305), from
/// the order it came to have their systems in (empire slot `0x2d4`). The
/// newest are thus the last of those with no defence.
pub(crate) fn colonies_by_defence(state: &GameState, me: EmpireId) -> Vec<(usize, &Planet)> {
    let mut colonies = Vec::new();
    let orbitals = crate::military_ai::orbital_hulls(state);
    for star in state.system_order(me).iter().map(|s| s.0 as usize) {
        let s = state.galaxy.systems.get(star).and_then(Option::as_ref);
        for p in s.iter().flat_map(|s| &s.planets) {
            if p.owner == Some(me) {
                let at = moo3_core::StarId(star as u32);
                let d = crate::military_ai::planet_defences_with(state, at, p, Some(&orbitals));
                colonies.push((d, star, p));
            }
        }
    }
    most_first(&mut colonies, |c| c.0);
    colonies.into_iter().map(|(_, star, p)| (star, p)).collect()
}

/// The local defence of `me`'s colonies (`0x629fd0` for each colony with
/// fewer than three items in its ship queue, from `0x6297a0`). `max_hull`
/// is the largest hull the empire can build. The orders go before the ship-ordering draw's.
pub fn local_defence(
    state: &GameState,
    me: EmpireId,
    max_hull: i64,
    ordered: &mut Ordered,
    rng: &mut GameRng,
) -> Vec<Command> {
    let mut out = Vec::new();
    let (Some(rules), Some(e)) = (state.races.as_deref(), state.empire(me)) else {
        return out;
    };
    let b = &rules.military_build;
    let person = e.controller == crate::empire::Controller::Human;
    let n = state.galaxy.stars.len();
    let colonies = colonies_by_defence(state, me);
    let systems = state.system_order(me).len() as i64;
    if colonies.is_empty() {
        return out;
    }
    let mut orbitals = crate::fleet::Stations::default();
    let mut system_ships = vec![[0i64; 10]; n];
    let mut settlers = vec![0; n];
    for s in state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone)
    {
        let (Some(d), Some(at)) = (
            e.designs.get(usize::from(s.design)),
            usize::try_from(s.star.0).ok().filter(|&i| i < n),
        ) else {
            continue;
        };
        match d.kind {
            HullKind::Orbital => orbitals.add(s, 1),
            HullKind::System => {
                if let Some(c) = system_ships[at].get_mut(d.mission as usize) {
                    *c += 1;
                }
                settlers[at] += usize::from(d.colony_pods > 0);
            }
            HullKind::Star => {}
        }
    }
    let forces = state.fleets.task_forces.iter();
    let forces = forces.filter(|t| t.owner == me && t.active());
    let targets = forces.filter_map(|t| t.colonize).collect();
    let links = crate::settling::links(&state.galaxy, &state.travel_costs());
    let map = crate::settling::Map {
        systems: &state.galaxy.systems,
        links: &links,
        fog: &state.fog,
        diplomacy: &state.diplomacy,
        home: e.home,
        inside: None,
        unexplored: crate::settling::Unexplored::Never,
    };
    let home = e.home.map(|h| h.0 as usize);
    // From the systems it gathers its fleets at (empire slot 205): its
    // capital's and those with a deployment centre already.
    let jumps = crate::settling::hops(&map, me, &crate::military_ai::gathering_systems(state, me));
    let ctx = Ctx {
        me,
        rules,
        known: e.tech.known_ids(&rules.research),
        designs: &e.designs,
        max_hull,
        jumps,
        home,
        systems,
        orbitals,
        system_ships,
        settlers,
        targets,
    };
    let total = colonies.len() as i64;
    let ld = b.local_defense;
    for (rank, &(star, p)) in colonies.iter().enumerate() {
        // A person's colony with the viceroy off or a repeating military
        // queue is passed over, keeping its place in the order
        // (`0x6297a0`).
        // The planet with the orders so far in its queue.
        let mut here = ordered.applied(star, p);
        if here.ship_queue.len() >= 3 || (person && (p.viceroy_off || p.repeat)) {
            continue;
        }
        let r = Fixed::from_int(rank as i64).div_int(total);
        let border = e.border_stars.contains(&StarId(star as u32));
        let threatened = e.threatened_stars.contains(&StarId(star as u32));
        let at_home = ctx.home == Some(star);
        let first = state
            .galaxy
            .systems
            .get(star)
            .and_then(|s| s.as_ref())
            .and_then(|s| crate::ai::main_planet(state.empire(me)?, star, s))
            == Some(p.orbit);
        let mut count = here.ship_queue.len();
        let mut order_one = |here: &mut Planet, ordered: &mut Ordered, c: Option<Command>| {
            if let Some(c) = c {
                ordered.add(state, me, &c);
                *here = ordered.applied(star, p);
                out.push(c);
            }
        };
        while count <= 2 {
            count += 1;
            let mut l = ld[0];
            if border {
                l += ld[1];
            }
            if threatened {
                l += ld[2];
            }
            if at_home {
                l += ld[3];
            }
            if ctx.systems < ld[4] && ld[4] > 0 {
                l = l * ctx.systems / ld[4];
            }
            if rng.range_i64(0, 100) < l {
                if let Some(c) = ctx.system_defence(state, b, star, &here, rng) {
                    order_one(&mut here, ordered, c);
                    continue;
                }
            }
            let mut centre = false;
            if first && !at_home {
                let dc = b.deployment_center;
                let hops = ctx
                    .jumps
                    .get(star)
                    .copied()
                    .flatten()
                    .filter(|&h| h <= 11)
                    .map_or(0, i64::from);
                let mut d = dc.base + dc.per_jump * hops;
                if border {
                    d = (Fixed::from_int(d) * dc.border).round();
                }
                d = d.min(dc.cap);
                centre = d > 0;
                if rng.range_i64(0, 100) < d {
                    if let Some(c) = ctx.deployment_centre(state, star, &here) {
                        order_one(&mut here, ordered, Some(c));
                        continue;
                    }
                }
            }
            if threatened && r > least_defended() {
                if let Some(c) = ctx.system_defence(state, b, star, &here, rng) {
                    order_one(&mut here, ordered, c);
                    continue;
                }
                if centre {
                    if let Some(c) = ctx.deployment_centre(state, star, &here) {
                        order_one(&mut here, ordered, Some(c));
                        continue;
                    }
                }
            }
            // With planets left to settle here, perhaps a colony ship for
            // them.
            if ctx.settling_ships(state, star, ordered) < ctx.open_planets(state, star)
                && rng.range_i64(0, 100) < b.system_colony_ship
            {
                if let Some(c) = ctx.system_colony_ship(state, star, &here, rng) {
                    order_one(&mut here, ordered, c);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::{Combine, Entry};

    fn app(id: &str, values: &[(&str, i64)]) -> AppRule {
        AppRule {
            gear: Default::default(),
            named: Vec::new(),
            weapon: None,
            id: id.into(),
            keep: false,
            hidden: false,
            antaran_x: false,
            requires: Vec::new(),
            effects: Vec::new(),
            cost: None,
            min_turns: None,
            hull_bld: 0,
            class: "PlanSecu".into(),
            values: values
                .iter()
                .map(|&(t, v)| Entry {
                    tag: Tag::new(t),
                    op: Combine::Add,
                    value: Fixed::from_int(v),
                })
                .collect(),
            building: Default::default(),
        }
    }

    #[test]
    fn a_planetary_defence_fills_a_missing_base_first() {
        let beams = app("BeamA", &[(" PlanDef", 5), ("FireBase", 1)]);
        let missiles = app("MissA", &[(" PlanDef", 3), (" MisBase", 1)]);
        let shield = app("ShldA", &[(" PlanDef", 3)]);
        let offers = vec![&beams, &missiles, &shield];
        let mut rng = GameRng::new(1);
        let none = |_: Tag| Fixed::ZERO;
        // Both bases missing: the higher value.
        assert_eq!(
            planetary_defence(&offers, none, &mut rng),
            Some(Tag::new("BeamA"))
        );
        // Beams built: the shield, worth as much as the missiles.
        let beams_built = |t: Tag| {
            if t == Tag::new("FireBase") {
                Fixed::ONE
            } else {
                Fixed::ZERO
            }
        };
        assert_eq!(
            planetary_defence(&offers, beams_built, &mut rng),
            Some(Tag::new("ShldA"))
        );
        // Without the shield, the missiles.
        assert_eq!(
            planetary_defence(&offers[..2], beams_built, &mut rng),
            Some(Tag::new("MissA"))
        );
        // Every base built: the building with no code.
        let all = |_: Tag| Fixed::ONE;
        assert_eq!(
            planetary_defence(&offers, all, &mut rng),
            Some(Tag::new("ShldA"))
        );
        // Without a ` PlanDef` value, nothing.
        let other = app("Other", &[("FireBase", 1)]);
        assert_eq!(planetary_defence(&[&other], none, &mut rng), None);
    }

    #[test]
    fn the_sort_swaps_ties_past_each_other() {
        let keys = [0, 0, 5, 0];
        let mut order = vec![0, 1, 2, 3];
        most_first(&mut order, |&i: &usize| keys[i]);
        assert_eq!(order, [2, 1, 0, 3]);
    }

    #[test]
    fn system_ship_weights_are_bytes() {
        // No ships: every mission gets 1000, passed as the byte 232.
        let w = system_ship_weights(&[0; 10]);
        assert_eq!(w, vec![(0, 232), (1, 232), (3, 232), (4, 232)]);
        // Missions 0 and 1 hold 4 of 9 + 1: 1000 - 400 = 600 → 88.
        let mut c = [0; 10];
        c[0] = 4;
        c[1] = 4;
        c[3] = 1;
        let w = system_ship_weights(&c);
        assert_eq!(w[0], (0, 88));
        assert_eq!(w[2], (3, (1000 - 100) % 256));
        assert_eq!(w.len(), 5, "mission 5 joins past 5 ships");
    }

    #[test]
    fn a_zero_byte_leaves_a_mission_out() {
        // 29 of 124 ships + 1: 29000 / 125 = 232, 1000 - 232 = 768, a
        // multiple of 256.
        let mut c = [0; 10];
        c[0] = 29;
        c[5] = 95;
        let w = system_ship_weights(&c);
        assert!(!w.iter().any(|&(m, _)| m == 0));
        assert!(w.contains(&(1, 232)));
        // Mission 6 takes twice the total: 8000 / 76 = 105 → 895 → 127.
        let mut c = [0; 10];
        c[0] = 29;
        c[6] = 8;
        let w = system_ship_weights(&c);
        assert!(w.contains(&(0, 237)));
        assert!(w.contains(&(6, 127)));
    }
}
