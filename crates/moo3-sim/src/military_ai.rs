//! The military AI's war plans (plan 5.8): the border policy a computer
//! empire keeps towards every other empire (`0x6378f0`) and the warships
//! it sends to defend its systems (`0x62d5d0`). See
//! `docs/reverse-engineering/ai.md`, "Border policy" and "Defending
//! colonies".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6791a0: Slot 111 clears the ready-ship tallies that slot 112 refills: the port counts afresh.
// - 0x679470: Slot 112 ready ship count for expeditions.
// - 0x6a8ef0: Planet slot 56: its PlanShld (same value).
// - 0x6a91d0: Planet slot 59: MisBase, FireBase, FightBas over its buildings (New Orions' target
//   value).
// - 0x6c2aa0: Sector slot 78: counts ground units in the empire's forces for the reserve shares.
// - 0x6c3100: Sector slot 65: count of colony and outpost ships ready in its task forces (the AI's
//   settling count).
// - 0x49be50: Order 73 (a task force's duty).
// - 0x5b30b0: Order 91: casus belli towards the empire drawn as the enemy.
// - 0x623980: tAIMilitary constructor: its border policy table (+0x1f0) at -1.
// - 0x629e90: The first item a colony can build from its buildable list.
// - 0x62b670: The 0.2-floor lottery over missions 0, 1, 3, 4 for an orbital ship.
// - 0x632470: The least of a system's planets' defences.
// - 0x49ab90: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x49e3f0: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x58f770: How many ships a formation or force size takes.
// - 0x5a0420: How many ships a formation or force size takes.
// - 0x673e80: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x673ef0: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x678f90: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x697ec0: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x6a9320: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x6a9660: Counts the military ministry reads: ships, troops aboard and hull sizes.
// - 0x6a96b0: Counts the military ministry reads: ships, troops aboard and hull sizes.

use std::collections::{BTreeMap, BTreeSet};

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed, ShipId, StarId, TaskForceId};
use moo3_data::rules::fleet::MilitaryBuild;

use crate::command::Command;
use crate::diplomacy::{Diplomacy, Stance};
use crate::fleet::{duty, Design, FleetRules, Fleets, HullKind, Ship, TaskForce};
use crate::state::GameState;

/// A weight that keeps an entry out of the draw.
const NEVER: i64 = -5000;

/// What the military changes about its border policy towards `other`
/// this turn (`0x6378f0`, for a computer empire): the stance to note
/// (order 31) and the new policy (order 32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PolicyChange {
    pub note_stance: Option<u8>,
    pub policy: Option<u8>,
}

/// `0x6378f0` for one other empire. Without a record the policy is "none"
/// already, so nothing changes. When the stance differs from the one the
/// military last saw, it notes the stance and starts again from the
/// stance's `DefaultBorderPolicy`. Then a draw between keeping, raising
/// and lowering the policy (`BorderPolicyModificationPref`), raising
/// only up to the default and lowering only from it, none of it under
/// enforced peace beyond a quiet front, and moved by this empire's
/// casus belli band against the other: the lower the band, the likelier
/// a rise. The list leaves out entries under `floor` of the average, which
/// the original clears to 0 (`0x637970`), so even a weight of 1 has its
/// chance.
pub fn border_policy(
    rules: &MilitaryBuild,
    casus_belli_bars: &[i64],
    diplomacy: &Diplomacy,
    me: EmpireId,
    other: EmpireId,
    floor: Fixed,
    rng: &mut GameRng,
) -> PolicyChange {
    let mut out = PolicyChange::default();
    let Some(r) = diplomacy.relation(me, other) else {
        return out;
    };
    let Some(side) = r.side(me) else {
        return out;
    };
    let stance = r.stance.code();
    let default = rules.border_policy[usize::from(stance)];
    let current = i64::from(side.border_policy);
    let mut policy = current;
    if i16::from(stance) != i16::from(side.seen_stance) {
        out.note_stance = Some(stance);
        policy = default;
    }
    let mut keep = rules.border_shift[0];
    let (mut raise, mut lower) = match policy.cmp(&default) {
        std::cmp::Ordering::Less => (rules.border_shift[1], NEVER),
        std::cmp::Ordering::Equal => (rules.border_shift[1], rules.border_shift[2]),
        std::cmp::Ordering::Greater => (NEVER, rules.border_shift[2]),
    };
    if stance == 0 {
        if policy >= 2 {
            keep = NEVER;
            raise = NEVER;
        } else if policy == 1 {
            raise = NEVER;
        }
    }
    let b = crate::foreign_ai::band(casus_belli_bars, side.casus_belli) as i64;
    match policy {
        0 => {
            raise += 8 - b;
            lower = NEVER;
        }
        1 => {
            raise += 6 - b;
            lower += b - 12;
        }
        2 => {
            raise += 2 - b;
            lower += b - 10;
        }
        3 => {
            raise = NEVER;
            lower += b - 8;
        }
        _ => {}
    }
    let list: Vec<(u8, i64)> = [(0, keep), (1, raise), (2, lower)]
        .into_iter()
        .filter(|&(_, w)| w > 0)
        .collect();
    match crate::ground::weighted_pick(&list, floor, rng) {
        Some(1) => policy += 1,
        Some(2) => policy -= 1,
        _ => {}
    }
    if policy != current {
        out.policy = u8::try_from(policy).ok();
    }
    out
}

/// Ship missions below this are warships (design `+0x48` under 7): their
/// hulls make an empire's strength.
pub(crate) const WARSHIP_MISSIONS: u32 = 7;
/// Most task forces formed for one threat (`DAT_009055d0`).
const MAX_FORMED: usize = 10;
/// How far past the threat a defender may arrive, in turns (`0x62ef00`).
const LATE: i64 = 4;
/// The research fields whose levels scale a foreign task force's
/// strength (`0x922210`).
const TECH_FIELDS: [&str; 3] = ["Energ", "MthCm", "Const"];

/// The hull points of a task force's ships: its strength as the military
/// weighs it (`0x49e2d0`, design `+0x80`).
pub(crate) fn strength(designs: &[Design], ships: &[Ship], tf: &TaskForce) -> Fixed {
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| ships.get(s.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| designs.get(usize::from(s.design)))
        .fold(Fixed::ZERO, |a, d| a + d.combat.defenses.hull)
}

/// One plus an empire's levels in energy, mathematics and construction,
/// or 200 for the New Orions and ids past 31 (`0x631f30`).
pub(crate) fn tech_level(
    state: &GameState,
    rules: &crate::research::ResearchRules,
    id: EmpireId,
) -> Fixed {
    if id.0 == 0 || id.0 >= 32 {
        return Fixed::from_int(200);
    }
    let mut v = 1;
    if let Some(e) = state.empire(id) {
        for field in TECH_FIELDS {
            if let Some(i) = rules.fields.iter().position(|f| f.id == field) {
                v += e.tech.fields.get(i).map_or(0, |f| i64::from(f.level));
            }
        }
    }
    Fixed::from_int(v)
}

/// How much a foreign task force's hull points count (`0x631f30`): the
/// other empire's [`tech_level`] over this one's, halfway back towards 1
/// above 1 and never under 1.
pub fn tech_factor(mine: Fixed, other: Fixed) -> Fixed {
    let v = other.checked_div(mine).unwrap_or(Fixed::ONE);
    if v <= Fixed::ONE {
        Fixed::ONE
    } else {
        v - (v - Fixed::ONE).div_int(2)
    }
}

/// Whole turns to cover `distance` at `speed`, rounded up.
fn turns(distance: Fixed, speed: Fixed) -> i64 {
    crate::projects::ceil(distance.checked_div(speed).unwrap_or(Fixed::ZERO))
}

/// Where a task force is going and in how many turns (`0x49de00`,
/// `0x49cc80`): the last star of its route, else the star of the lane
/// it is on, else where it is.
fn destination(
    costs: &crate::travel::TravelCosts,
    galaxy: &crate::galaxy::Galaxy,
    tf: &TaskForce,
    speed: Fixed,
) -> (StarId, i64) {
    let mut left = Fixed::ZERO;
    let mut at = tf.star;
    if let Some(leg) = tf.travel {
        left += leg.total - leg.progress;
        at = leg.to;
    }
    for &s in &tf.route {
        if s == at {
            continue;
        }
        left += crate::travel::leg_cost(costs, galaxy, at, s).unwrap_or(Fixed::ZERO);
        at = s;
    }
    (at, turns(left, speed).max(0))
}

/// The star of [`destination`] alone (`0x49de00`).
fn heading(tf: &TaskForce) -> StarId {
    tf.route
        .last()
        .copied()
        .or(tf.travel.map(|l| l.to))
        .unwrap_or(tf.star)
}

/// The turns a task force takes to end the lane it is on and go along
/// `path` (`0x49cda0`).
fn path_turns(
    costs: &crate::travel::TravelCosts,
    galaxy: &crate::galaxy::Galaxy,
    f: &Force,
    path: &[StarId],
) -> i64 {
    let mut left = f.lane;
    let mut at = f.next;
    for &s in path {
        left += crate::travel::leg_cost(costs, galaxy, at, s).unwrap_or(Fixed::ZERO);
        at = s;
    }
    turns(left, f.speed)
}

/// One of the empire's warship task forces, as the gather (`0x62e3b0`)
/// places it.
#[derive(Clone)]
struct Force {
    id: TaskForceId,
    /// Where it is, or the star of the lane it is on.
    next: StarId,
    /// What is left of that lane.
    lane: Fixed,
    dest: usize,
    eta: i64,
    strength: Fixed,
    speed: Fixed,
    size: u8,
    sent: bool,
}

/// A task force with room for ground units (an entry of the gather's `E`
/// map).
struct Carrier {
    id: TaskForceId,
    /// Where it is, or the star it reaches next.
    next: StarId,
    /// The ground units it can carry.
    room: i64,
}

/// What [`deploy`] works with for one empire this turn.
struct Plan<'a> {
    state: &'a GameState,
    me: EmpireId,
    races: &'a crate::homeworld::RaceRules,
    fleet_rules: &'a crate::fleet::FleetRules,
    designs: &'a [Design],
    map: crate::settling::Map<'a>,
    /// Hull points of free starship warships, less what new task forces
    /// took (empire `+0x4a0`).
    reserve: Fixed,
    keep: Fixed,
    /// The systems it gathers its fleets at (empire slot `0x334`): where
    /// new task forces form and attacks are reckoned from.
    yards: Vec<usize>,
    /// Ships new task forces took this turn.
    taken: BTreeSet<ShipId>,
    /// By threatened star, one more than the largest size formed or sent to
    /// defend it this turn: none smaller is formed after that, as those have
    /// their duty by then (`0x62fde0`).
    formed: BTreeMap<usize, u8>,
    /// Troop pool units new transports took this turn.
    units_taken: Vec<u32>,
    out: Vec<Command>,
}

impl Plan<'_> {
    /// Send a task force to defend `star` against what is there `at` turns
    /// from now (`0x62ef00`): one no more than twice what is still needed,
    /// that can get there within [`LATE`] turns after that. It gets the duty
    /// and the way there. One on a lane counts from the star it is heading
    /// for (`0x49cbf0`), and the original adds the turns it has left on the
    /// lane twice: once itself (`0x49cc20`) and once with the way
    /// (`0x49cda0`).
    fn try_send(
        &mut self,
        f: &mut Force,
        star: usize,
        at: i64,
        want: Fixed,
        have: &mut Fixed,
    ) -> bool {
        let past = self.state.past.older_landings;
        if f.sent || f.strength.div_int(2) > want - *have || (past && f.lane != Fixed::ZERO) {
            return false;
        }
        let Some(path) = crate::settling::route(&self.map, self.me, f.next.0 as usize, star) else {
            return false;
        };
        let galaxy = &self.state.galaxy;
        let way = path_turns(&self.fleet_rules.travel, galaxy, f, &path);
        if way + turns(f.lane, f.speed) > at + LATE {
            return false;
        }
        let target = StarId(star as u32);
        send(&mut self.out, f.id, duty::DEFEND, target, None, Some(path));
        *have += f.strength;
        f.sent = true;
        if !past {
            self.defended_by(star, f.size);
        }
        true
    }

    /// A task force of `size` now defends `star`: it has its duty at once.
    fn defended_by(&mut self, star: usize, size: u8) {
        let least = self.formed.entry(star).or_default();
        *least = (*least).max(size.saturating_add(1));
    }

    /// One pass of the defense over the threatened systems (`0x62f990`).
    /// Each wants `ratio` times its threat. Short of it, it sends free
    /// task forces, then forms new ones (`0x62fde0`). In mode 1, short of
    /// 1.5 times the threat, it also takes attackers, then the defenders
    /// of the systems after it (`0x630040`). What the system defends
    /// itself with counts as defenders already there, and so do guards
    /// (kind 2). Mode 1 first takes guards from systems under no threat
    /// when short of twice the threat (`0x62ff90`).
    fn defend(
        &mut self,
        order: &[usize],
        ratio: Fixed,
        mode1: bool,
        forces: &mut Forces<'_>,
        rng: &mut GameRng,
    ) {
        for (i, &star) in order.iter().enumerate() {
            let mut threat = Fixed::ZERO;
            let mut have = forces.guards.get(&star).copied().unwrap_or(Fixed::ZERO);
            let mut before = -1;
            let past = self.state.past.older_landings;
            for (&at, &more) in &forces.threats[&star] {
                threat += more;
                // Those that get there with this lot of threats or before.
                for list in [forces.defenders.get(&star), forces.garrisons.get(&star)] {
                    have += list
                        .into_iter()
                        .flatten()
                        .filter(|f| f.eta > before && f.eta <= at && !(past && f.sent))
                        .fold(Fixed::ZERO, |a, f| a + f.strength);
                }
                before = at;
                self.defend_at(order, i, at, threat, ratio, mode1, &mut have, forces, rng);
            }
        }
    }

    /// The defense of one system, the `i`th of `order`, against what is
    /// there `at` turns from now.
    #[allow(clippy::too_many_arguments)]
    fn defend_at(
        &mut self,
        order: &[usize],
        i: usize,
        at: i64,
        threat: Fixed,
        ratio: Fixed,
        mode1: bool,
        have: &mut Fixed,
        forces: &mut Forces<'_>,
        rng: &mut GameRng,
    ) {
        let star = order[i];
        let want = threat * ratio;
        if *have < want {
            let mut sent = None;
            for f in forces.free.iter_mut() {
                if *have >= want {
                    break;
                }
                if self.try_send(f, star, at, want, have) {
                    sent = sent.max(Some(f.size));
                }
            }
            if *have < want {
                // New task forces, at least a size larger than the biggest
                // already defending it, of all it has: not only those the
                // gather looked at.
                let smallest = self
                    .bound(star, duty::DEFEND)
                    .chain(sent)
                    .map(|size| size.saturating_add(1))
                    .chain(self.formed.get(&star).copied())
                    .max()
                    .unwrap_or(0)
                    .min(5);
                if let Some((source, path)) = self.yard_for(star) {
                    let sizes = self.form(
                        star,
                        duty::DEFEND,
                        None,
                        want,
                        have,
                        // The defense keeps nothing back: both calls
                        // pass 0 (`0x62d5d0`).
                        Fixed::ZERO,
                        smallest,
                        source,
                        &path,
                        rng,
                    );
                    if let Some(&s) = sizes.iter().max() {
                        self.defended_by(star, s);
                    }
                }
            }
        }
        if !mode1 {
            return;
        }
        let twice = threat * Fixed::from_int(2);
        for f in forces
            .garrisons
            .iter_mut()
            .filter(|(at, _)| !forces.threats.contains_key(at))
            .flat_map(|(_, l)| l)
        {
            if *have < twice {
                self.try_send(f, star, at, twice, have);
            }
        }
        let short = threat * Fixed::from_ratio(3, 2).unwrap_or(Fixed::ONE);
        for (f, _) in forces.attackers.values_mut().flatten() {
            if *have < short {
                self.try_send(f, star, at, short, have);
            }
        }
        forces.attackers.retain(|_, l| {
            l.retain(|(f, _)| !f.sent);
            !l.is_empty()
        });
        for other in &order[i + 1..] {
            for f in forces.defenders.get_mut(other).into_iter().flatten() {
                if *have < short {
                    self.try_send(f, star, at, short, have);
                }
            }
        }
    }

    /// Troop transports for the systems it attacks (`0x6319c0`). What its
    /// ships can carry (empire slots `0x248`, its task forces, and
    /// `0x24c`, its free ships that are not regrouping) is shared out evenly, over at least four
    /// systems; each system gets what its share is short of the room
    /// already bound there (`bound`, the gather's `E`: what its task forces
    /// can carry by where they are going, full or not).
    fn invasions(&mut self, targets: &BTreeSet<usize>, bound: &BTreeMap<usize, i64>) {
        if targets.is_empty() {
            return;
        }
        let state = self.state;
        let me = self.me;
        let designs = self.designs;
        let ships = &state.fleets.ships;
        let mut total: i64 = state
            .fleets
            .task_forces
            .iter()
            .enumerate()
            .filter(|(_, t)| t.owner == me && t.active())
            .map(|(i, _)| state.fleets.troop_capacity(i, designs))
            .sum();
        total += free_room(designs, ships, me);
        let n = (targets.len() as i64).max(4);
        let share = (Fixed::ONE.div_int(n) * Fixed::from_int(total)).trunc();
        for &star in targets {
            let short = share - bound.get(&star).copied().unwrap_or(0);
            if short > 0 {
                self.invade(star, short);
            }
        }
    }

    /// Transports carrying `need` units to `star`, formed at the nearest
    /// of its yards (`0x631b20`). It aims for an army of `need`: the
    /// smallest formation of experience row 1 that holds it, an army if
    /// none does. When the troop pool cannot fill it or its ships cannot
    /// carry it, it aims for half as many. Each army found goes aboard a
    /// new transport task force with a duty to attack the star (the
    /// empire left open), until `need` is met.
    fn invade(&mut self, star: usize, mut need: i64) {
        let Some((source, path)) = self.yard_for(star) else {
            return;
        };
        let Some(e) = self.state.empire(self.me) else {
            return;
        };
        let ground = &self.races.ground;
        let mut want = need;
        while need > 0 && want > 0 {
            let level = (0..3)
                .find(|&l| {
                    let size = crate::ground::formation_size(ground, 1, l);
                    want <= size || size == 0
                })
                .unwrap_or(3);
            let skip: Vec<u32> = self.units_taken.clone();
            let Some(units) = crate::ground::build_army(ground, &e.troop_pool, &skip, level) else {
                want /= 2;
                continue;
            };
            if units.is_empty() {
                break;
            }
            let ships = &self.state.fleets.ships;
            let mut pool: Vec<ShipId> = ships
                .iter()
                .filter(|s| {
                    s.owner == self.me
                        && !s.gone
                        && s.task_force.is_none()
                        && s.regroup == 0
                        && !self.taken.contains(&s.id)
                        && self
                            .designs
                            .get(usize::from(s.design))
                            .is_some_and(|d| d.kind == HullKind::Star)
                })
                .map(|s| s.id)
                .collect();
            let all = pool.clone();
            let built = crate::fleet::build_transport(
                &self.fleet_rules.task_forces,
                self.state.past.ship_order(),
                self.designs,
                ships,
                &mut pool,
                units.len() as i64,
            );
            if built.is_none() {
                want /= 2;
                continue;
            }
            for id in all.iter().filter(|id| !pool.contains(id)) {
                self.taken.insert(*id);
            }
            need -= units.len() as i64;
            want = want.min(need);
            self.units_taken.extend(&units);
            self.out.push(Command::FormTransport {
                star: source,
                units,
                level: u8::try_from(level).unwrap_or(u8::MAX),
                kind: duty::ATTACK,
                target: StarId(star as u32),
                against: None,
                route: path.clone(),
                name: String::new(),
            });
        }
    }

    /// The sizes of all its task forces with a duty of `kind` going to
    /// `star`, those the gather left out too (`0x62fde0`, `0x630b10`).
    fn bound(&self, star: usize, kind: u8) -> impl Iterator<Item = u8> + '_ {
        let of = move |tf: &&TaskForce| {
            tf.owner == self.me
                && tf.active()
                && tf.duty.is_some_and(|d| d.kind == kind)
                && heading(tf).0 as usize == star
        };
        self.state
            .fleets
            .task_forces
            .iter()
            .filter(of)
            .map(|t| t.size)
    }

    fn hull(&self, s: &Ship) -> Fixed {
        self.designs
            .get(usize::from(s.design))
            .map_or(Fixed::ZERO, |d| d.combat.defenses.hull)
    }

    /// The one of its [`yards`](Plan::yards) with the cheapest known way
    /// to `target`, and that way (empire slot `0x330` over the tree from
    /// them).
    fn yard_for(&self, target: usize) -> Option<(StarId, Vec<StarId>)> {
        crate::settling::Ways::from(&self.map, self.me, &self.yards).to(target)
    }

    /// New task forces for `target`, formed at `source` from the free
    /// starships (`0x62f240`): sizes from Armada down to `smallest`, stopping two
    /// sizes below the first one formed, after [`MAX_FORMED`], or once
    /// `have` reaches `want`. For each size the missions it has designs
    /// for are drawn by `TaskForceRatios`; a mission is dropped when the
    /// ships cannot form it, or when the task force would be stronger
    /// than what is still wanted or than the reserve above `keep` (a
    /// defending detachment is always taken). Each one formed gets its
    /// duty and route, and comes off the reserve.
    #[allow(clippy::too_many_arguments)]
    fn form(
        &mut self,
        target: usize,
        kind: u8,
        against: Option<EmpireId>,
        want: Fixed,
        have: &mut Fixed,
        keep: Fixed,
        smallest: u8,
        source: StarId,
        path: &[StarId],
        rng: &mut GameRng,
    ) -> Vec<u8> {
        // Task force mission, and the ship missions whose designs let it
        // form one (designs by empire slot `0x3f0`).
        const MISSIONS: [(u8, &[u32]); 5] =
            [(0, &[0, 2]), (1, &[1]), (2, &[3]), (3, &[4]), (4, &[6])];
        let ships = &self.state.fleets.ships;
        let mut pool: Vec<ShipId> = ships
            .iter()
            .filter(|s| {
                s.owner == self.me
                    && !s.gone
                    && s.task_force.is_none()
                    && s.regroup == 0
                    && !self.taken.contains(&s.id)
                    && self
                        .designs
                        .get(usize::from(s.design))
                        .is_some_and(|d| d.kind == HullKind::Star)
            })
            .map(|s| s.id)
            .collect();
        let ratios = self.races.military_build.task_force_ratios;
        let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
        let mut sizes = Vec::new();
        let mut first: Option<u8> = None;
        for size in (smallest..=5).rev() {
            if *have >= want || sizes.len() >= MAX_FORMED || first.is_some_and(|f| size + 2 < f) {
                break;
            }
            let mut entries: Vec<(u8, i64)> = MISSIONS
                .iter()
                .filter(|(_, ms)| {
                    self.designs.iter().any(|d| {
                        !d.deleted
                            && !d.obsolete
                            && d.kind == HullKind::Star
                            && ms.contains(&d.mission)
                    })
                })
                .map(|&(m, _)| (m, ratios[usize::from(m)]))
                .collect();
            while *have < want
                && self.reserve > keep
                && !entries.is_empty()
                && sizes.len() < MAX_FORMED
            {
                let Some(m) = crate::ground::weighted_pick(&entries, floor, rng) else {
                    break;
                };
                let mut left = pool.clone();
                let rings = crate::fleet::build(
                    &self.fleet_rules.task_forces,
                    self.state.past.ship_order(),
                    self.designs,
                    ships,
                    &mut left,
                    m,
                    size,
                    crate::fleet::SIZE_SETTINGS,
                );
                let Some(rings) = rings else {
                    entries.retain(|&(x, _)| x != m);
                    continue;
                };
                let s = rings
                    .core
                    .iter()
                    .chain(&rings.escorts)
                    .chain(&rings.pickets)
                    .filter_map(|id| ships.get(id.0 as usize))
                    .fold(Fixed::ZERO, |a, s| a + self.hull(s));
                let always = kind == duty::DEFEND && size == 0;
                if !always && (s > want - *have || s > self.reserve - keep) {
                    entries.retain(|&(x, _)| x != m);
                    continue;
                }
                self.out.push(Command::FormTaskForceFor {
                    star: source,
                    mission: m,
                    size,
                    kind,
                    target: StarId(target as u32),
                    against,
                    route: path.to_vec(),
                });
                for id in pool.iter().filter(|id| !left.contains(id)) {
                    self.taken.insert(*id);
                }
                pool = left;
                first.get_or_insert(size);
                sizes.push(size);
                *have += s;
                self.reserve -= s;
            }
        }
        sizes
    }

    /// The stars of each other empire it may attack: the other's
    /// threatened ones ([`crate::frontier`]) where it has a planet, and
    /// that this one has explored or whose owner it is in contact with
    /// (`0x631e10`; empire slot `0x2f0` of the other empire against this
    /// one's slot `0x324`, a set each star's turn fills, `0x6d4c83`).
    /// Never the New Orions.
    fn known_stars(&self) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); 32];
        for (star, system) in self.state.galaxy.systems.iter().enumerate() {
            let Some(system) = system else { continue };
            let explored = self.state.fog.is_explored(self.me, StarId(star as u32));
            for p in &system.planets {
                if let Some(o) = p.owner {
                    let i = o.0 as usize;
                    let open = self.state.empire(o).is_some_and(|e| {
                        let set = &e.threatened_stars;
                        set.binary_search(&StarId(star as u32)).is_ok()
                    });
                    if !open {
                        continue;
                    }
                    let known = explored
                        || self
                            .state
                            .diplomacy
                            .relation(self.me, o)
                            .is_some_and(|r| r.contact > 0);
                    if known && o != self.me && o.0 != 0 && i < 32 && out[i].last() != Some(&star) {
                        out[i].push(star);
                    }
                }
            }
        }
        out
    }

    /// The empire to attack and one of its systems (`0x630d20`).
    /// `reach` is the steps to each star from where the attack starts;
    /// `targeted` the stars it already attacks, left out unless `again`.
    fn pick_target(
        &self,
        known: &[Vec<usize>],
        targeted: &BTreeSet<usize>,
        mask: u32,
        reach: &[Option<u32>],
        again: bool,
        rng: &mut GameRng,
    ) -> Option<(usize, EmpireId)> {
        let state = self.state;
        let me = self.me;
        let bars = &self.races.diplomacy.casus_belli;
        let band = |a: EmpireId, b: EmpireId| -> Option<i64> {
            let side = state.diplomacy.relation(a, b)?.side(a)?;
            Some(crate::foreign_ai::band(bars, side.casus_belli) as i64)
        };
        let usable = |star: usize| {
            (again || !targeted.contains(&star)) && reach.get(star).copied().flatten().is_some()
        };
        let trait_diplo = |id: EmpireId| -> i64 {
            let Some(e) = state.empire(id) else { return 0 };
            let Some(info) = self.races.race_for(e.id, e.race) else {
                return 0;
            };
            info.modifiers(&e.effects())
                .level(crate::modifiers::Tag::new("RceDiplo"))
                .unwrap_or(Fixed::ZERO)
                .round()
        };
        let parties = state.parties(self.races);
        let species = |id: EmpireId| parties.iter().find(|p| p.id == id).map(|p| p.species);
        let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
        let shared: &[StarId] = state.empire(me).map_or(&[], |e| &e.shared_stars);
        let met: &[StarId] = state.empire(me).map_or(&[], |e| &e.met_stars);
        let mut entries: Vec<(u32, i64)> = Vec::new();
        for i in 0..32u32 {
            let other = EmpireId(i);
            if other == me || !state.empire(other).is_some_and(|e| e.alive) {
                continue;
            }
            if !known[i as usize].iter().any(|&s| usable(s)) {
                continue;
            }
            let relation = state.diplomacy.relation(me, other);
            let policy = relation
                .and_then(|r| r.side(me))
                .map_or(crate::diplomacy::NO_POLICY, |s| s.border_policy);
            if !state.diplomacy.hostile(me, other) || policy == crate::diplomacy::QUIET_FRONT {
                continue;
            }
            let (mine, theirs, stance) = match (band(me, other), band(other, me), relation) {
                (Some(a), Some(b), Some(r)) => (a, b, i16::from(r.stance.code())),
                _ => (trait_diplo(me) * 5, trait_diplo(other) * 5, -1),
            };
            let mut w = Fixed::from_int(400 - 10 * mine - 10 * theirs);
            match stance {
                1 => w = w.div_int(4),
                3 => w = w * Fixed::from_int(2),
                -1 => {
                    let x = match (species(me), species(other)) {
                        (Some(a), Some(b)) => self
                            .races
                            .diplomacy
                            .species
                            .get(a)
                            .and_then(|c| c.get(b))
                            .copied()
                            .unwrap_or(0),
                        _ => 0,
                    }
                    .clamp(-200, 200);
                    w = w * (Fixed::ONE + Fixed::from_int(x).div_int(-300));
                }
                _ => {}
            }
            match policy {
                1 => w = w.div_int(2),
                3 => w = w * Fixed::from_int(2),
                _ => {}
            }
            let human = state
                .empire(other)
                .is_some_and(|e| state.plays_as_person(e));
            let difficulty = self.races.difficulty as i64;
            if human && difficulty > 1 {
                w = w * Fixed::from_int(difficulty);
            }
            if mask & (1 << i) != 0 {
                w = w * Fixed::from_int(2);
            }
            // One of the stars it could attack is a system they share, or
            // else one met inside this empire's border.
            let any = |set: &[StarId]| {
                let mut stars = known[i as usize].iter();
                stars.any(|&s| usable(s) && set.contains(&StarId(s as u32)))
            };
            if any(shared) {
                w = w * Fixed::from_int(3);
            } else if any(met) {
                w = (w * Fixed::from_int(3)).div_int(2);
            }
            entries.push((i, w.round()));
        }
        let pick = crate::ground::plain_pick(&entries, floor, rng)?;
        let other = EmpireId(pick);
        let weight = entries.iter().find(|e| e.0 == pick).map_or(0, |e| e.1);
        let at_war = state
            .diplomacy
            .relation(me, other)
            .is_some_and(|r| r.stance == Stance::War);
        if !at_war {
            let b = band(me, other);
            if b.is_some_and(|b| b > 10) {
                return None;
            }
            if b.map_or(true, |b| b > 4) {
                // Second thoughts: going ahead against 2000 for holding off.
                let go = crate::ground::plain_pick(&[(true, weight), (false, 2000)], floor, rng);
                if go != Some(true) {
                    return None;
                }
            }
        }
        // One of its systems, all alike: the original works out a weight
        // from each one's distance but then adds the empire's weight.
        // With a system they share in reach, only such systems count, even
        // when all of those are under attack already; else the same for
        // those met inside this empire's border.
        let reached = |s: usize| reach.get(s).copied().flatten().is_some();
        let any = |set: &[StarId]| {
            let mut stars = known[pick as usize].iter();
            stars.any(|&s| reached(s) && set.contains(&StarId(s as u32)))
        };
        let only = [shared, met].into_iter().find(|set| any(set));
        let stars: Vec<(usize, i64)> = known[pick as usize]
            .iter()
            .filter(|&&s| usable(s) && only.map_or(true, |o| o.contains(&StarId(s as u32))))
            .map(|&s| (s, weight))
            .collect();
        let star = crate::ground::plain_pick(&stars, floor, rng)?;
        Some((star, other))
    }
}

/// What the defence's order reads of a threatened system (`0x62d4a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Threatened {
    star: usize,
    capital: bool,
    /// A Mobilization Center of the empire's (system slot 27).
    centre: bool,
    /// More than two star lanes and wormholes (star slot 21, over 2).
    crossing: bool,
    /// Its planets' values times their regions, added up (system slot 111).
    value: u64,
}

impl Threatened {
    fn new(
        state: &GameState,
        values: &crate::planet_value::Valuer<'_>,
        yards: &[usize],
        me: EmpireId,
        star: usize,
    ) -> Threatened {
        let g = &state.galaxy;
        let id = StarId(star as u32);
        let lanes = g.lanes.iter().map(|l| (l.from, l.to));
        let holes = g.wormholes.iter().map(|w| (w.a, w.b));
        let links = lanes.chain(holes).filter(|&(a, b)| a == id || b == id);
        let planets = g.systems.get(star).into_iter().flatten();
        Threatened {
            star,
            capital: state.empire(me).is_some_and(|e| e.home == Some(id)),
            centre: yards.contains(&star),
            crossing: links.count() > 2,
            value: planets
                .flat_map(|s| &s.planets)
                .filter(|p| p.owner == Some(me))
                .map(|p| u64::from(values.kept(star, p)) * p.body.regions.len() as u64)
                .sum(),
        }
    }

    /// Whether it goes before `other`. Kept from the original: of two that
    /// differ in a deployment centre (or else in being a crossing), each is
    /// said to go before the other, so the one looked at later does.
    fn before(&self, other: &Threatened) -> bool {
        if self.capital || other.capital {
            return self.capital;
        }
        self.centre != other.centre || self.crossing != other.crossing || self.value > other.value
    }
}

/// Sorts as the original does lists of up to 20 (`0x63b920`): each place in
/// turn swaps with the last of the rest that goes before the best so far.
/// (It sorts longer lists another way, whose pivots hang on the sorts made
/// since the program started; no empire is threatened at so many systems.)
fn defence_order(list: &mut [Threatened]) {
    for i in 0..list.len() {
        let mut best = i;
        for j in i + 1..list.len() {
            if list[j].before(&list[best]) {
                best = j;
            }
        }
        list.swap(i, best);
    }
}

/// The warship deployment of a computer empire this turn (military slot
/// 10, `0x62d5d0`). See `docs/reverse-engineering/ai.md`, "Defending
/// colonies" and "Attacks".
///
/// Every task force of an empire it may fight that sits at, or is heading
/// for, a star where it has a planet is a threat: its hull points scaled by
/// [`tech_factor`]. Under enforced peace only once the peace has run out.
/// Its own warship task forces defend a threatened system, attack an
/// empire, or are free. Defenders a system can spare and attackers whose
/// target is gone or no longer to be fought go free (`0x62eae0`,
/// `0x6302b0`). For each threatened system, in [`defence_order`], it wants
/// `ratio` times the threat: what it has (reserve, free task forces,
/// defenders) over all the threats, from 1.5 to 3. It sends free task
/// forces that are at a star, can get there within 4 turns and are not
/// more than twice what it still needs (`0x62ef00`), then forms new ones
/// at its capital (`0x62fde0`, `0x62f240`). The New Orions stop
/// there. Others, with a reserve above what they keep and at most four
/// systems under attack, pick an empire and one of its systems and spend
/// the reserve above what they keep on new task forces for it
/// (`0x630b10`); then every free task force is sent against a system
/// picked the same way from where it is (`0x630560`).
pub fn deploy(
    state: &GameState,
    me: EmpireId,
    earlier: &[Command],
    rng: &mut GameRng,
) -> Vec<Command> {
    let (Some(races), Some(fleet_rules), Some(e)) = (
        state.races.as_deref(),
        state.fleet_rules.as_deref(),
        state.empire(me),
    ) else {
        return Vec::new();
    };
    let ships = &state.fleets.ships;
    let galaxy = &state.galaxy;
    let costs = &fleet_rules.travel;
    let designs = e.designs.as_slice();
    let designs_of = |id: EmpireId| state.empire(id).map_or(&[][..], |e| e.designs.as_slice());
    let planet_of = |star: usize, owner: EmpireId| {
        galaxy.systems.get(star).is_some_and(|s| {
            s.as_ref()
                .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(owner)))
        })
    };
    // The threats at its systems (the gather's `F` map and `+0x2c` sum),
    // from the task forces it sees (`0x631dd0`).
    let sees = crate::sight::seen_by(state, me);
    let mine = tech_level(state, &races.research, me);
    let mut threats: Threats = BTreeMap::new();
    for tf in &state.fleets.task_forces {
        if tf.owner == me || !tf.active() {
            continue;
        }
        let fights = match state.diplomacy.relation(me, tf.owner) {
            Some(r) if r.stance == Stance::EnforcedPeace => r.peace_turns <= 0,
            _ => state.diplomacy.hostile(me, tf.owner),
        };
        let star = tf.travel.as_ref().map_or(tf.star, |l| l.to).0 as usize;
        if !fights || !planet_of(star, me) || !sees(tf) {
            continue;
        }
        let factor = tech_factor(mine, tech_level(state, &races.research, tf.owner));
        let s = strength(designs_of(tf.owner), ships, tf) * factor;
        let at = if state.past.older_landings {
            0
        } else {
            let speed = crate::travel::speed(designs_of(tf.owner), ships, tf);
            let left = tf.travel.map_or(Fixed::ZERO, |l| l.total - l.progress);
            turns(left, speed).max(0)
        };
        *threats
            .entry(star)
            .or_default()
            .entry(at)
            .or_insert(Fixed::ZERO) += s;
    }
    let threat: Fixed = threats
        .values()
        .flat_map(|l| l.values())
        .fold(Fixed::ZERO, |a, &v| a + v);
    // Its own task forces, of any mission: defenders bound for a threatened
    // system (`B`), attackers by target (`D`, and the mask of the
    // empires they attack), and the free ones (`A`).
    let mut defenders: BTreeMap<usize, Vec<Force>> = BTreeMap::new();
    let mut attackers: BTreeMap<usize, Vec<(Force, Option<EmpireId>)>> = BTreeMap::new();
    let mut mask: u32 = 0;
    let mut free: Vec<Force> = Vec::new();
    let mut garrisons: BTreeMap<usize, Vec<Force>> = BTreeMap::new();
    let mut deployed_free = Fixed::ZERO;
    let mut deployed_defending = Fixed::ZERO;
    for tf in state.fleets.listed() {
        // Only those on the military's list are looked at: its own made
        // since its last orders ([`crate::fleet::TaskForce::fresh`]).
        // One that got away from a battle is left out (`+0x2c`).
        if tf.owner != me
            || !tf.fresh
            || !tf.active()
            || tf.blocked
            || tf.colonize.is_some()
            || troop_room(designs, ships, tf) > 0
            || settlers(designs, ships, tf)
        {
            continue;
        }
        let speed = crate::travel::speed(designs, ships, tf);
        let (dest, eta) = destination(costs, galaxy, tf, speed);
        let f = Force {
            id: tf.id,
            next: tf.travel.map_or(tf.star, |l| l.to),
            lane: tf.travel.map_or(Fixed::ZERO, |l| l.total - l.progress),
            dest: dest.0 as usize,
            eta,
            strength: strength(designs, ships, tf),
            speed,
            size: tf.size,
            sent: false,
        };
        match tf.duty {
            Some(d) if d.kind == duty::DEFEND && threats.contains_key(&f.dest) => {
                deployed_defending += f.strength;
                defenders.entry(f.dest).or_default().push(f);
            }
            Some(d) if d.kind == duty::ATTACK => {
                if let Some(a) = d.against.filter(|a| a.0 < 32) {
                    mask |= 1 << a.0;
                }
                attackers.entry(f.dest).or_default().push((f, d.against));
            }
            // Guards defend the system they are in (the gather's `C`).
            Some(d) if d.kind == duty::GUARD => garrisons.entry(f.dest).or_default().push(f),
            // Explorers (kind 0) are not the military's to send.
            Some(d) if d.kind != duty::DEFEND && d.kind != duty::FREE => {}
            _ => {
                deployed_free += f.strength;
                free.push(f);
            }
        }
    }
    // Its task forces with room for troops, with units aboard or not and
    // whatever their duty, by where they are going (`E`). It counts the
    // room (`0x49e3f0`), not the units.
    let mut carriers: BTreeMap<usize, Vec<Carrier>> = BTreeMap::new();
    for tf in state.fleets.listed() {
        let room = troop_room(designs, ships, tf);
        if tf.owner != me || !tf.fresh || !tf.active() || tf.blocked || room == 0 {
            continue;
        }
        let speed = crate::travel::speed(designs, ships, tf);
        let (dest, _) = destination(costs, galaxy, tf, speed);
        carriers.entry(dest.0 as usize).or_default().push(Carrier {
            id: tf.id,
            next: tf.travel.map_or(tf.star, |l| l.to),
            room,
        });
    }
    // What each threatened system defends itself with (`0x632260`). It
    // counts as guards there from the start (the gather's `C` map).
    let guards: BTreeMap<usize, Fixed> = threats
        .keys()
        .map(|&star| (star, system_guard(state, me, star)))
        .collect();
    let guarding: Fixed = guards.values().fold(Fixed::ZERO, |a, &v| a + v);
    let yards = gathering_systems(state, me);
    // The threatened systems, in the order they are looked after.
    let mut order: Vec<usize> = threats.keys().copied().collect();
    if order.len() > 1 {
        let values = crate::planet_value::Valuer::new(state);
        let mut list: Vec<Threatened> = order
            .iter()
            .map(|&star| Threatened::new(state, &values, &yards, me, star))
            .collect();
        defence_order(&mut list);
        order = list.iter().map(|t| t.star).collect();
    }
    // Defenders a system can spare go free (`0x62eae0`).
    for &star in &order {
        let Some(list) = defenders.get_mut(&star) else {
            continue;
        };
        // The least it has to spare on any turn threats get there.
        let guard = guards.get(&star).copied().unwrap_or(Fixed::ZERO);
        let mut threat = Fixed::ZERO;
        let mut spare = Fixed::MAX;
        for (&at, &more) in &threats[&star] {
            threat += more;
            let there = garrisons.get(&star).map_or(Fixed::ZERO, |l| arrived(l, at));
            spare = spare.min(arrived(list, at) + guard + there - threat);
        }
        if spare <= Fixed::ZERO {
            continue;
        }
        list.sort_by_key(|f| f.eta);
        let mut stay = Vec::new();
        for f in list.drain(..) {
            if f.strength <= spare {
                spare -= f.strength;
                free.push(f);
            } else {
                stay.push(f);
            }
        }
        *list = stay;
    }
    // Attackers whose target holds no system of an empire it fights go
    // free (`0x6302b0`).
    for (&star, list) in attackers.iter_mut() {
        list.retain(|(f, against)| {
            let valid = against.is_some_and(|a| {
                state.diplomacy.hostile(me, a)
                    && state
                        .diplomacy
                        .relation(me, a)
                        .and_then(|r| r.side(me))
                        .map_or(crate::diplomacy::NO_POLICY, |s| s.border_policy)
                        != crate::diplomacy::QUIET_FRONT
                    && planet_of(star, a)
            });
            if !valid {
                free.push(f.clone());
            }
            valid
        });
    }
    attackers.retain(|_, l| !l.is_empty());
    free.sort_by_key(|f| (f.dest, f.eta));
    // The reserve, and what it keeps back (`0x62d5d0`). Only starships:
    // system ships never leave their system.
    let warship = |s: &Ship| {
        designs
            .get(usize::from(s.design))
            .is_some_and(|d| d.mission < WARSHIP_MISSIONS && d.kind == HullKind::Star)
    };
    let hull = |s: &Ship| {
        designs
            .get(usize::from(s.design))
            .map_or(Fixed::ZERO, |d| d.combat.defenses.hull)
    };
    let mut reserve = Fixed::ZERO;
    let mut deployed = Fixed::ZERO;
    for s in ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && warship(s) && !state.fleets.away(s))
    {
        if s.task_force.is_some() {
            deployed += hull(s);
        } else {
            reserve += hull(s);
        }
    }
    let total = reserve + deployed;
    let share = races.military_build.reserve_size[usize::from(e.war_footing.min(4))].div_int(100);
    let keep = total
        - Fixed::from_int(
            total
                .checked_div(Fixed::ONE + share)
                .unwrap_or(Fixed::ZERO)
                .trunc(),
        );
    let links = crate::settling::links(galaxy, &state.travel_costs());
    let mut plan = Plan {
        state,
        me,
        races,
        fleet_rules,
        designs,
        map: crate::settling::Map {
            systems: &galaxy.systems,
            links: &links,
            fog: &state.fog,
            diplomacy: &state.diplomacy,
            home: e.home,
            inside: None,
            unexplored: crate::settling::Unexplored::Never,
        },
        reserve,
        keep,
        yards,
        // Ships its orders so far this turn put in task forces (a colony
        // ship sent to settle, a scout): they are not free when its new
        // task forces form.
        taken: already_taken(state, me, fleet_rules, designs, earlier),
        formed: BTreeMap::new(),
        units_taken: Vec::new(),
        out: Vec::new(),
    };
    // Defense (`0x62f990` mode 1).
    if threat > Fixed::ZERO {
        let low = Fixed::from_ratio(3, 2).unwrap_or(Fixed::ONE);
        let high = Fixed::from_int(3);
        let ratio = (reserve + guarding + deployed_defending + deployed_free)
            .checked_div(threat)
            .unwrap_or(high)
            .clamp(low, high);
        let mut forces = Forces {
            free: &mut free,
            defenders: &mut defenders,
            guards: &guards,
            threats: &threats,
            garrisons: &mut garrisons,
            attackers: &mut attackers,
        };
        plan.defend(&order, ratio, true, &mut forces, rng);
    }
    // The New Orions only defend; then every task force of theirs with
    // nothing to do, or that got away from a battle, is disbanded (order
    // 79), its ships going back to the reserve.
    if me.0 == 0 {
        for tf in state.fleets.task_forces.iter().filter(|tf| {
            tf.owner == me
                && tf.active()
                && (tf.blocked
                    || (tf.duty.is_none()
                        && tf.colonize.is_none()
                        && tf.troops.is_empty()
                        && !settlers(designs, ships, tf)))
        }) {
            if !plan.out.iter().any(|c| sends(c, tf.id)) {
                plan.out
                    .push(Command::DisbandTaskForce { task_force: tf.id });
            }
        }
        return plan.out;
    }
    let known = plan.known_stars();
    let mut targeted: BTreeSet<usize> = attackers.keys().copied().collect();
    // A new attack (`0x630b10`): the reserve above what it keeps, at
    // most four systems under attack already.
    if plan.reserve > plan.keep && attackers.len() <= 3 {
        let reach = crate::settling::hops(&plan.map, me, &plan.yards);
        if let Some((star, against)) = plan.pick_target(&known, &targeted, mask, &reach, false, rng)
        {
            if let Some((source, path)) = plan.yard_for(star) {
                let smallest = plan
                    .bound(star, duty::ATTACK)
                    .map(|size| size.saturating_add(1))
                    .fold(1, u8::max)
                    .min(5);
                let want = plan.reserve - plan.keep;
                let mut have = Fixed::ZERO;
                plan.form(
                    star,
                    duty::ATTACK,
                    Some(against),
                    want,
                    &mut have,
                    plan.keep,
                    smallest,
                    source,
                    &path,
                    rng,
                );
            }
        }
    }
    // Every free task force goes on the attack, by where it is going
    // (`0x630560`).
    // A group all sent to defend is still one (`0x62ff90` leaves its place
    // on the list): a target is drawn for it, which only its transports take.
    let own_star = state.past.transports_by_own_star;
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, f) in free.iter().enumerate() {
        if !f.sent {
            groups.entry(f.dest).or_default().push(i);
        } else if !own_star {
            groups.entry(f.dest).or_default();
        }
    }
    let last_group = groups.keys().next_back().copied();
    // Room aboard the transports at the star they are to attack, in 1.3.
    let mut there: BTreeMap<usize, i64> = BTreeMap::new();
    for (star, list) in groups {
        let reach = crate::settling::hops(&plan.map, me, &[star]);
        let Some((target, against)) = plan.pick_target(&known, &targeted, mask, &reach, true, rng)
        else {
            continue;
        };
        let mut sent = false;
        for i in list {
            let f = &mut free[i];
            let path = if star == target {
                None
            } else {
                match crate::settling::route(&plan.map, me, f.next.0 as usize, target) {
                    Some(p) => Some(p),
                    None => continue,
                }
            };
            send(
                &mut plan.out,
                f.id,
                duty::ATTACK,
                StarId(target as u32),
                Some(against),
                path,
            );
            f.sent = true;
            sent = true;
        }
        if sent {
            targeted.insert(target);
        } else if own_star {
            continue;
        }
        // The transports bound for the same star go along, against the
        // same empire. Where the target is that star, they only get the
        // duty; the original then drops them from its count of the
        // troops bound there, so more are sent after them. Not in 1.3.
        let list = carriers.remove(&star).unwrap_or_default();
        let mut stay = Vec::new();
        for c in list {
            let path = if star == target {
                None
            } else {
                match crate::settling::route(&plan.map, me, c.next.0 as usize, target) {
                    Some(p) => Some(p),
                    None => {
                        stay.push(c);
                        continue;
                    }
                }
            };
            send(
                &mut plan.out,
                c.id,
                duty::ATTACK,
                StarId(target as u32),
                Some(against),
                path,
            );
            if star != target {
                carriers.entry(target).or_default().push(c);
            } else if state.counts_settlers() {
                *there.entry(star).or_default() += c.room;
            }
        }
        if !stay.is_empty() {
            carriers.entry(star).or_default().extend(stay);
        }
    }
    // Then transports going where nothing of its attacks should be disbanded
    // (order 79), their ships back to the reserve and the units to the pool.
    // The original looks for the wrong star: the last group's above, for every
    // transport (`0x630a50`, original bug 232). So all are kept or all go
    // home. With no group it reads what was left on its stack, taken here for
    // a star it does not attack.
    let last_group = last_group.is_some_and(|star| targeted.contains(&star));
    carriers.retain(|star, list| {
        let keep = if own_star {
            targeted.contains(star)
        } else {
            last_group
        };
        if !keep {
            for c in list.iter() {
                plan.out
                    .push(Command::DisbandTaskForce { task_force: c.id });
            }
        }
        keep
    });
    // Troops for the systems under attack (`0x6319c0`).
    let mut bound = there;
    for (&star, list) in &carriers {
        *bound.entry(star).or_default() += list.iter().map(|c| c.room).sum::<i64>();
    }
    plan.invasions(&targeted, &bound);
    // The defense again, for three times each threat (`0x62f990` mode
    // 0).
    if threat > Fixed::ZERO {
        let mut forces = Forces {
            free: &mut free,
            defenders: &mut defenders,
            guards: &guards,
            threats: &threats,
            garrisons: &mut garrisons,
            attackers: &mut attackers,
        };
        plan.defend(&order, Fixed::from_int(3), false, &mut forces, rng);
    }
    // Free task forces sent nowhere are disbanded (order 79). The
    // original gives the order before the last defense, which may still
    // send them; the port leaves those it sends.
    let mut gone = BTreeSet::new();
    for f in free.iter().filter(|f| !f.sent) {
        if gone.insert(f.id.0) {
            plan.out
                .push(Command::DisbandTaskForce { task_force: f.id });
        }
    }
    // Last, every task force that got away from a battle is disbanded
    // too, whatever it is: its ships go back to the reserve.
    for tf in &state.fleets.task_forces {
        if tf.owner == me && tf.active() && tf.blocked && gone.insert(tf.id.0) {
            plan.out
                .push(Command::DisbandTaskForce { task_force: tf.id });
        }
    }
    plan.out
}

/// Hull points of the task forces in `list` that are there `at` turns from
/// now.
fn arrived(list: &[Force], at: i64) -> Fixed {
    list.iter()
        .filter(|f| f.eta <= at)
        .fold(Fixed::ZERO, |a, f| a + f.strength)
}

/// By star, the strength of the threats there by the turns they take to get
/// there (the gather's `F` map).
type Threats = BTreeMap<usize, BTreeMap<i64, Fixed>>;

/// The empire's warship task forces as the deployment sorts them: free,
/// defending each threatened system (with those sent this turn), and
/// attacking each star.
struct Forces<'a> {
    threats: &'a Threats,
    free: &'a mut Vec<Force>,
    defenders: &'a mut BTreeMap<usize, Vec<Force>>,
    /// What each threatened system defends itself with
    /// ([`system_guard`]).
    guards: &'a BTreeMap<usize, Fixed>,
    /// Task forces that guard the system they are in ([`duty::GUARD`]).
    garrisons: &'a mut BTreeMap<usize, Vec<Force>>,
    attackers: &'a mut BTreeMap<usize, Vec<(Force, Option<EmpireId>)>>,
}

/// Order 73 for a task force, then its new route (order 64), if any.
/// A computer empire's war footing (`0x61e300`, in the AI's slot 9 after
/// the border policies): 1 (`0x684fb0`), plus one for every other
/// empire it keeps total war with (border policy 2 or 3, `0x5be080`),
/// less one for every one it keeps a quiet front with, between 0 and 4
/// (`0x92187c`, `0x921880`). Order 22 sets it when it changes.
///
/// The same step sets the empire's oppression to at most what its
/// species expects under its government (`0x684fc0`), which is where the
/// port keeps it, so that part gives no order.
/// The oppression a computer empire sets (`0x61e300`, before the war
/// footing): the planets' unrest (slot `0x2c4`) gives a count `k`, and the
/// level is `min(expected, clamp(expected + max(k, 2), 0, 10))` with
/// `expected` what its species expects under its government
/// (`Oppressometer`). As `max(k, 2)` is never negative this is the
/// expected level, at most 10, whatever the planets; the count is left
/// out. Sent as order 7 when it differs.
pub fn oppression(state: &GameState, me: EmpireId) -> Option<Command> {
    let e = state.empire(me)?;
    let races = state.races.as_ref()?;
    let info = races.race_for(e.id, e.race)?;
    let expected =
        crate::government::expected_oppression(&races.government, info.race.species, e.government);
    let level = expected.min(10);
    let level = u8::try_from(level.max(0)).unwrap_or(0);
    (i64::from(level) != e.oppression).then_some(Command::SetOppression { level })
}

pub fn war_footing(state: &GameState, me: EmpireId) -> Option<Command> {
    let e = state.empire(me)?;
    let mut level: i64 = 1;
    for other in state.empires.iter().filter(|o| o.id != me) {
        let policy = state
            .diplomacy
            .relation(me, other.id)
            .and_then(|r| r.side(me))
            .map_or(crate::diplomacy::NO_POLICY, |s| s.border_policy);
        match policy {
            0 => level -= 1,
            2 | 3 => level += 1,
            _ => {}
        }
    }
    let level = u8::try_from(level.clamp(0, 4)).unwrap_or(0);
    (level != e.war_footing).then_some(Command::SetWarFooting { level })
}

/// Whether `tf` carries colony ships: the colony step (military slot 9,
/// before the deployment) gives those their target, so the deployment
/// never finds them free.
fn settlers(designs: &[Design], ships: &[Ship], tf: &crate::fleet::TaskForce) -> bool {
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| ships.get(s.0 as usize))
        .any(|s| {
            designs
                .get(usize::from(s.design))
                .is_some_and(|d| d.colony_pods > 0)
        })
}

/// The ground units `tf`'s ships can carry (`0x49e3f0`).
fn troop_room(designs: &[Design], ships: &[Ship], tf: &crate::fleet::TaskForce) -> i64 {
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| ships.get(s.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| designs.get(usize::from(s.design)))
        .map(|d| d.troop_capacity)
        .sum()
}

/// The ground units `me`'s free ships can carry (empire slot `0x24c`,
/// `0x673e80`). Ships still regrouping are left out.
fn free_room(designs: &[Design], ships: &[Ship], me: EmpireId) -> i64 {
    ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && s.task_force.is_none() && s.regroup == 0)
        .filter_map(|s| designs.get(usize::from(s.design)))
        .filter(|d| d.kind == HullKind::Star)
        .map(|d| d.troop_capacity)
        .sum()
}

/// Whether `c` gives `task_force` a duty.
fn sends(c: &Command, task_force: TaskForceId) -> bool {
    matches!(c, Command::SetDuty { task_force: t, .. } if *t == task_force)
}

fn send(
    out: &mut Vec<Command>,
    task_force: TaskForceId,
    kind: u8,
    target: StarId,
    against: Option<EmpireId>,
    path: Option<Vec<StarId>>,
) {
    out.push(Command::SetDuty {
        task_force,
        kind,
        target,
        against,
    });
    if let Some(path) = path {
        out.push(Command::AddWaypoint {
            task_force,
            star: None,
        });
        for s in path {
            out.push(Command::AddWaypoint {
                task_force,
                star: Some(s),
            });
        }
    }
}

/// A ground force's strength (`0x59e160`): each unit's `Strength` times
/// the hits it has left over its full `Hits` (`0x59f2b0`), added up.
/// `gear` is its empire's ground equipment.
pub fn force_strength(
    rules: &moo3_data::rules::GroundRules,
    f: &crate::ground::GroundForce,
    gear: Option<&crate::ground::Gear>,
) -> i64 {
    use moo3_data::rules::ground::stat;
    f.units
        .iter()
        .map(|u| {
            let strength = crate::ground::base_stat(rules, &u.rows, gear, stat::STRENGTH);
            let hits = crate::ground::base_stat(rules, &u.rows, gear, stat::HITS);
            let left = u.hits_left(rules, gear);
            // Unsigned in the original.
            match (u64::try_from(strength * left), u64::try_from(hits)) {
                (Ok(a), Ok(b)) if b > 0 => i64::try_from(a / b).unwrap_or(i64::MAX),
                _ => 0,
            }
        })
        .sum()
}

/// What the troops on a planet say about invading it (`0x637560`): the
/// owner's strength there, the other empire found there first (`me` as
/// soon as one of my forces is found) with its strength, and whether no
/// force of mine or of an empire I have a treaty with is there.
pub(crate) fn troops_on(
    rules: &moo3_data::rules::GroundRules,
    diplomacy: &Diplomacy,
    planet: &crate::system::Planet,
    me: EmpireId,
    gear: &[(EmpireId, crate::ground::Gear)],
) -> (i64, Option<EmpireId>, i64, bool) {
    let (mut held, mut other, mut theirs, mut alone) = (0, None, 0, true);
    for f in &planet.troops {
        let its = crate::ground::gear_of(gear, f.empire);
        let s = force_strength(rules, f, its.as_ref());
        if Some(f.empire) == planet.owner {
            held += s;
        } else if Some(f.empire) == other {
            theirs += s;
        } else if f.empire == me {
            other = Some(me);
            alone = false;
            theirs = s;
        } else {
            // `0x5be1d0`: a treaty in force with the force's empire.
            if diplomacy
                .relation(me, f.empire)
                .is_some_and(|r| r.stance == Stance::Treaty && r.treaty.is_some())
            {
                alone = false;
            }
            if other.is_none() {
                other = Some(f.empire);
                theirs = s;
            }
        }
    }
    (held, other, theirs, alone)
}

/// The New Orions' attack task forces at their target star with none of the
/// marked empire's planets left there: they break up. What a strike does to a
/// planet follows the battle it won ([`crate::bombardment::phase`]).
///
/// Until network protocol 111 ([`crate::PastRules::strikes_at_target_only`])
/// this was their whole branch of `0x637080`. The original runs it after a
/// battle at a planet, for their task forces there. The port runs it
/// after the turn's space battles for the stars where the New Orions
/// fought (`only`), and from their AI each turn for their attack task
/// forces that are not moving and are at their target star (`None`). At a planet
/// with defence bases (the owner's base designs at the star) or at their own, nothing. Otherwise, when they
/// are at war with the empire they were sent against (`0x5bdfb0` gives
/// 3), or the planet is that empire's, every task force there bombards it
/// at level 4 (`0x637720`). At the target planet a
/// `tClearOrionSmackdownEvent` follows: when the planet is still the
/// marked empire's, that empire's punishments are cleared (its slot 110,
/// the new order `EndSmackdown`), and the task forces break up (order 79,
/// after the bombardment). Only the planet they were sent at
/// ([`TaskForce::strike_orbit`]) is looked at, as the original's battle is
/// at that planet; for task forces without one (loaded from a save) any
/// planet of that empire at the star is the target. With none left there
/// the task forces just break up.
pub(crate) fn smackdown_arrival(
    state: &GameState,
    me: EmpireId,
    only: Option<&[StarId]>,
) -> Vec<Command> {
    let mut out = Vec::new();
    let mut stars: BTreeMap<(StarId, Option<EmpireId>), Vec<&TaskForce>> = BTreeMap::new();
    for tf in &state.fleets.task_forces {
        let Some(d) = tf.duty.as_ref() else {
            continue;
        };
        if tf.owner == me
            && tf.active()
            && tf.travel.is_none()
            && d.kind == duty::ATTACK
            && d.target == tf.star
            && only.map_or(true, |s| s.contains(&tf.star))
        {
            stars.entry((tf.star, d.against)).or_default().push(tf);
        }
    }
    for ((star, against), tfs) in stars {
        let Some(system) = state
            .galaxy
            .systems
            .get(star.0 as usize)
            .and_then(|s| s.as_ref())
        else {
            continue;
        };
        let at_war = against.is_some_and(|a| {
            state
                .diplomacy
                .relation(me, a)
                .is_some_and(|r| r.stance == Stance::War)
        });
        // The planet they were sent at, when known: the battle there is the
        // one that brings them to it.
        let aimed = tfs.iter().find_map(|tf| tf.strike_orbit);
        let mut hit = false;
        // What they do to it follows the battle they win there
        // ([`crate::bombardment::phase`]).
        let planets = match state.past.strikes_at_target_only {
            true => &system.planets[..],
            false => &[],
        };
        for planet in planets {
            if aimed.is_some_and(|o| o != planet.orbit) {
                continue;
            }
            let Some(owner) = planet.owner.filter(|&o| o != me) else {
                continue;
            };
            let bases = state.fleets.ships.iter().any(|s| {
                s.owner == owner
                    && !s.gone
                    && s.guards(star, planet.orbit)
                    && state
                        .empire(owner)
                        .and_then(|e| e.designs.get(usize::from(s.design)))
                        .is_some_and(|d| d.kind == HullKind::Orbital)
            });
            if bases {
                continue;
            }
            let target = Some(owner) == against;
            if at_war || target {
                for tf in &tfs {
                    out.push(Command::Bombard {
                        task_force: tf.id,
                        star,
                        orbit: planet.orbit,
                        level: crate::ground::FULL_BOMBARDMENT,
                    });
                }
            }
            if target && !hit {
                hit = true;
                out.push(Command::EndSmackdown { target: owner });
            }
        }
        let left = system
            .planets
            .iter()
            .any(|p| p.owner.is_some() && p.owner == against);
        if hit || !left {
            for tf in &tfs {
                out.push(Command::DisbandTaskForce { task_force: tf.id });
            }
        }
    }
    out
}

/// How exposed the star is to other empires (`0x697aa0`, before the
/// planet's value): 2 when another empire has a system there, else 1
/// when a linked star has two empires' systems or another empire's, else
/// 0.
fn exposure(
    galaxy: &crate::galaxy::Galaxy,
    links: &[Vec<usize>],
    star: usize,
    me: EmpireId,
) -> u64 {
    let owners = |s: usize| -> Vec<EmpireId> {
        let mut v: Vec<EmpireId> = Vec::new();
        if let Some(Some(system)) = galaxy.systems.get(s) {
            for o in system.planets.iter().filter_map(|p| p.owner) {
                if !v.contains(&o) {
                    v.push(o);
                }
            }
        }
        v
    };
    if owners(star).len() >= 2 {
        return 2;
    }
    let near = links.get(star).map_or(&[][..], |l| l.as_slice());
    let exposed = near.iter().any(|&n| {
        let o = owners(n);
        o.len() >= 2 || (o.len() == 1 && o[0] != me)
    });
    u64::from(exposed)
}

/// A planet the garrison step may send troops to (an entry of the
/// military's lists at `+0x2b0`, `+0x2bc` and `+0x2c8`, made by
/// `0x628440` and `0x6284f0`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Post {
    pub star: StarId,
    pub orbit: u8,
    /// `1` for the threat list, else `0` (`+4`): which army builder mode
    /// fills it.
    pub level: u8,
    /// The defence it wants (`+8`).
    pub want: Fixed,
    /// Three for each of the owner's units on it (`+0x18`), raised as
    /// troops are sent.
    pub troops: i64,
    /// Its planetary shields and orbiting ships (`+0x1c`).
    pub shield: i64,
}

impl moo3_core::hash::StableHash for Post {
    fn stable_hash(&self, h: &mut moo3_core::hash::StateHasher) {
        h.value(&self.star);
        h.u8(self.orbit);
        h.u8(self.level);
        h.value(&self.want);
        h.i64(self.troops);
        h.i64(self.shield);
    }
}

/// The margin over a planet's wanted defence (`"0.3"`, `0x9235e5`).
fn garrison_margin() -> Fixed {
    Fixed::parse_decimal("0.3").unwrap_or(Fixed::ZERO)
}

/// Garrisons (`0x628ad0`, part of the military's slot 10): troops from
/// the empire's pool are formed into forces on its planets that need
/// them. `taken` are the pool units already given out this turn (the
/// transports formed by [`deploy`]), which count as deployed.
///
/// **Which planets** (`0x64f240`, the end of each planet governor's run).
/// For each of the empire's planets, in star and orbit order:
///
/// * its defence `D` is three for each of the owner's units on it, plus
///   the smaller of that and its shields (its `PltScAbi` modifiers,
///   truncated, plus a quarter of the hull sizes of the owner's bases
///   at the star) (planet slot 28, `0x697df0`);
/// * the threat `a` is [`exposure`] times its value
///   ([`crate::planet_value`]) times its regions, over 100 (`0x697aa0`,
///   planet slot 0x464);
/// * the unrest want `b` is its population times its `PolitSec`
///   modifiers plus 15% of the empire's oppression plus a quarter of its
///   slave oppression (`0x697c00`); `c` is `b x 1.3`.
///
/// When `a > D` it goes on the threat list; when `b > D` on the second
/// list, else when `c > D` on the third.
///
/// **How many** troops: of the pool's ready units and the deployed ones
/// (in forces anywhere), the deployed should be the total over one plus
/// the reserve ratio (`ReserveSize`, at peace as the war footing is not
/// ported); the shortfall `u` is shared out: 30% (`75u/100` less the
/// others) to the threat list, 25% (`45u/100` less the first) to the
/// second, 20% (`20u/100`) to the third, the rest staying in reserve.
///
/// **The draw.** One plain weighted list (floor 0.2 of the average)
/// across all three lists. The threat list's planets go in first with
/// weight `3v/50 + 1` (`v` the planet's value); while the list has
/// entries and the threat share is above 0, one is drawn and taken out:
///
/// 1. `x` is `(want - troops - shield) / 3` and `y` the same for `want x
///    1.3`, both rounded up; the planet asks for `min(y, share)` units;
/// 2. a force is built: the smallest formation of experience row 1
///    (division, corps) that holds that many, else an army, from the
///    pool by the army builder in mode 2 for the threat list, mode 0 for
///    the others (`0x628560`), and goes on the planet; when none can be
///    built the step stops drawing;
/// 3. the share loses the force's units (a share below 0 is taken from
///    the next one); when `x` is still above the force's units the planet
///    is counted three for each and goes back in with weight `2v/50 + 1`,
///    else when the force has more units than `y` the owner's forces on
///    the planet with no more units than the excess are broken up, in
///    order, the excess shrinking by each (`0x628680`, order 78).
///
/// Then the second list goes in (weight `2v/50 + 1`, back in with
/// `v/50 + 1`) and the draw goes on while its share is above 0, then the
/// third (`v/50 + 1` both). A planet left from an earlier list can still
/// be drawn.
///
/// The lists keep every entry ever added, each with the numbers of its
/// turn ([`crate::empire::Empire::posts`]): the original empties them only
/// when the military object goes (bug 101). A planet the empire has lost
/// since can be drawn too; the builder then refuses it (`0x591970`), which
/// stops that list's drawing. The turn's new entries and the troops sent
/// come back in one [`Command::KeepPosts`]. Planet modifiers are the
/// race's, the empire's and the planet's events'. A fourth list the
/// original reads at the end is never filled.
pub fn garrison(state: &GameState, me: EmpireId, taken: &[u32], rng: &mut GameRng) -> Vec<Command> {
    let mut out = Vec::new();
    let (Some(races), Some(e)) = (state.races.as_deref(), state.empire(me)) else {
        return out;
    };
    let ground = &races.ground;
    let Some(info) = races.race_for(e.id, e.race) else {
        return out;
    };
    let effects = e.effects();
    let galaxy = &state.galaxy;
    let links = crate::settling::neighbours(galaxy);
    let values = crate::planet_value::Valuer::new(state);
    let tag = crate::modifiers::Tag::new;
    let margin = garrison_margin();
    let mut lists: [Vec<Post>; 3] = e.posts.clone();
    let kept = [0, 1, 2].map(|i: usize| lists[i].len());
    let mut sent: Vec<(u8, u32, u32)> = Vec::new();
    let mut deployed: i64 = taken.len() as i64;
    for tf in &state.fleets.task_forces {
        if tf.owner == me && tf.active() {
            deployed += tf
                .troops
                .iter()
                .filter(|f| f.empire == me)
                .map(|f| f.units.len() as i64)
                .sum::<i64>();
        }
    }
    let mut planets: Vec<(usize, &crate::system::Planet)> = Vec::new();
    for (star, system) in galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        for p in &system.planets {
            deployed += p
                .troops
                .iter()
                .filter(|f| f.empire == me)
                .map(|f| f.units.len() as i64)
                .sum::<i64>();
            if p.owner == Some(me) {
                planets.push((star, p));
            }
        }
    }
    // The hull sizes of the empire's orbital ships at each star, added up
    // in one pass over the ships.
    let mut orbital_hulls = crate::fleet::Stations::default();
    for s in state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone)
    {
        if let Some(d) = e
            .designs
            .get(usize::from(s.design))
            .filter(|d| d.kind == HullKind::Orbital)
        {
            orbital_hulls.add(s, d.hull_size);
        }
    }
    for (star, p) in planets {
        let mut mods = info.modifiers(&effects);
        mods.0.extend(p.event_effects.iter().copied());
        mods.0.extend(crate::specials::planet_effects(p));
        let units: i64 = p
            .troops
            .iter()
            .filter(|f| f.empire == me)
            .map(|f| f.units.len() as i64)
            .sum();
        let troops = 3 * units;
        let shield = mods.add(tag("PltScAbi")).trunc()
            + orbital_hulls.at(me, StarId(star as u32), p.orbit) / 4;
        let defence = Fixed::from_int(troops + troops.min(shield));
        let value = u64::from(values.kept(star, p));
        let threat =
            exposure(galaxy, &links, star, me) * (value * p.body.regions.len() as u64 / 100);
        let threat = Fixed::from_int(i64::try_from(threat).unwrap_or(i64::MAX));
        let people = p
            .body
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a + r.population);
        let unrest = Fixed::from_int(e.oppression * 15).div_int(100)
            + Fixed::from_int(e.slave_oppression).div_int(4);
        let calm = people * (mods.add(tag("PolitSec")) + unrest);
        let post = |level: u8, want: Fixed| Post {
            star: StarId(star as u32),
            orbit: p.orbit,
            level,
            want,
            troops,
            shield,
        };
        if threat > defence {
            lists[2].push(post(1, threat));
        }
        let wide = calm * (Fixed::ONE + margin);
        if calm > defence {
            lists[1].push(post(0, calm));
        } else if wide > defence {
            // It asks for the plain want: the margin only lets it in.
            lists[0].push(post(0, calm));
        }
    }
    // The lists hold a planet once for every turn it asked, so each value
    // is kept.
    let known = std::cell::RefCell::new(std::collections::BTreeMap::<(u32, u8), u64>::new());
    let value_of = |post: &Post| -> u64 {
        let key = (post.star.0, post.orbit);
        if let Some(&v) = known.borrow().get(&key) {
            return v;
        }
        let value = galaxy
            .systems
            .get(post.star.0 as usize)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.planets.iter().find(|p| p.orbit == post.orbit))
            .map_or(0, |p| u64::from(values.kept(post.star.0 as usize, p)));
        known.borrow_mut().insert(key, value);
        value
    };
    let ours = |post: &Post| {
        galaxy
            .systems
            .get(post.star.0 as usize)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.planets.iter().find(|p| p.orbit == post.orbit))
            .is_some_and(|p| p.owner == Some(me))
    };
    let new: Vec<(u8, Post)> = (0..3)
        .flat_map(|i| {
            let added = lists[i][kept[i]..].iter();
            added.map(move |p| (i as u8, p.clone()))
        })
        .collect();
    // The shares.
    let ready = e
        .troop_pool
        .iter()
        .flatten()
        .filter(|u| u.regroup == 0)
        .count() as i64
        - taken.len() as i64;
    let ratio = races.military_build.reserve_size[usize::from(e.war_footing.min(4))].div_int(100);
    let total = Fixed::from_int(ready + deployed)
        .checked_div(Fixed::ONE + ratio)
        .unwrap_or(Fixed::ZERO)
        .trunc();
    let u = total - deployed;
    let mut low = u * 20 / 100;
    let mut mid = u * 45 / 100 - low;
    let mut high = u * 75 / 100 - (low + mid);
    let mut skip: Vec<u32> = taken.to_vec();
    let mut breaking: BTreeSet<(StarId, u8, usize)> = BTreeSet::new();
    let mut lottery: Vec<((usize, usize), i64)> = Vec::new();
    let weight = |v: u64, k: u64| i64::try_from(v * k / 50 + 1).unwrap_or(i64::MAX);
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    for (list, again) in [(2usize, 2u64), (1, 1), (0, 1)] {
        let first = [1u64, 2, 3][list];
        for (i, post) in lists[list].iter().enumerate() {
            lottery.push(((list, i), weight(value_of(post), first)));
        }
        loop {
            let share = [low, mid, high][list];
            if lottery.is_empty() || share <= 0 {
                break;
            }
            let Some(key) = crate::ground::plain_pick(&lottery, floor, rng) else {
                break;
            };
            if let Some(pos) = lottery.iter().position(|(k, _)| *k == key) {
                lottery.remove(pos);
            }
            let post = lists[key.0][key.1].clone();
            if !ours(&post) {
                break;
            }
            let have = Fixed::from_int(post.troops + post.shield);
            let x = crate::projects::ceil((post.want - have).div_int(3));
            let y = crate::projects::ceil((post.want * (Fixed::ONE + margin) - have).div_int(3));
            let n = y.min(share);
            // `0x628560`.
            let level = (0..2)
                .find(|&l| crate::ground::formation_size(ground, 1, l) >= n)
                .unwrap_or(2);
            let mode = if post.level == 1 { 2 } else { 0 };
            let Some(units) =
                crate::ground::build_army_in(ground, &e.troop_pool, &skip, level, mode)
            else {
                break;
            };
            if units.is_empty() {
                break;
            }
            let m = units.len() as i64;
            skip.extend(&units);
            out.push(Command::GarrisonTroops {
                star: post.star,
                orbit: post.orbit,
                units,
                level: u8::try_from(level).unwrap_or(u8::MAX),
                name: String::new(),
            });
            match list {
                2 => high -= m,
                1 => mid -= m,
                _ => low -= m,
            }
            if x - m >= 1 {
                lists[key.0][key.1].troops += 3 * m;
                sent.push((
                    key.0 as u8,
                    u32::try_from(key.1).unwrap_or(u32::MAX),
                    u32::try_from(3 * m).unwrap_or(0),
                ));
                lottery.push((key, weight(value_of(&post), again)));
            } else if y - m < 0 {
                let mut excess = m - y;
                let planet = galaxy
                    .systems
                    .get(post.star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == post.orbit));
                let forces = planet.map_or(&[][..], |p| p.troops.as_slice());
                for (i, f) in forces.iter().enumerate() {
                    if excess <= 0 {
                        break;
                    }
                    let size = f.units.len() as i64;
                    if f.empire != me || size > excess {
                        continue;
                    }
                    excess -= size;
                    if !f.breaking && breaking.insert((post.star, post.orbit, i)) {
                        out.push(Command::BreakUpForce {
                            star: post.star,
                            orbit: post.orbit,
                            force: u16::try_from(i).unwrap_or(u16::MAX),
                        });
                    }
                }
            }
            if list == 2 && high < 0 {
                mid += high;
                high = 0;
            }
            if list >= 1 && mid < 0 {
                low += mid;
                mid = 0;
            }
        }
    }
    if !new.is_empty() || !sent.is_empty() {
        out.push(Command::KeepPosts { new, sent });
    }
    out
}

/// Bounds on the size an expedition is formed at (`DAT_00923864` and
/// `DAT_00923860`).
const EXPEDITION_SIZES: (u8, u8) = (1, 5);

/// How many Antaran expeditions a computer empire wants out (`0x653f90`):
/// 1, or with the Antaran win on the artifacts it holds less those nobody
/// has yet, plus 7, doubled when conquest is off; doubled again when it
/// holds four and one is left. `None` when no artifact is left.
pub fn expeditions_wanted(held: i64, left: i64, victories: [bool; 3]) -> Option<i64> {
    if left == 0 {
        return None;
    }
    let mut want = 1;
    if victories[crate::victory::kind::ANTARAN as usize] {
        want = held - left + 7;
        if !victories[crate::victory::kind::CONQUEST as usize] {
            want *= 2;
        }
    }
    if held == 4 && left == 1 {
        want *= 2;
    }
    Some(want)
}

/// The size of the expedition (`0x653f90`): half of `want`, held to 1 to
/// 5, then smaller while three task forces of that size's most ships
/// (`ShipNumbers` `MaxShip`, 0 past the table) would take all `free`
/// ships; `None` when even the smallest would.
pub fn expedition_size(
    rules: &moo3_data::rules::fleet::TaskForceRules,
    want: i64,
    free: i64,
) -> Option<u8> {
    let (low, high) = EXPEDITION_SIZES;
    let half = want / 2;
    let mut n = half.clamp(i64::from(low), i64::from(high)) as u8;
    let max = |n: u8| {
        rules
            .sizes
            .get(usize::from(n))
            .map_or(0, |s| i64::from(s.max))
    };
    while max(n) * 3 >= free && n > 1 {
        n -= 1;
    }
    (max(n) * 3 < free).then_some(n)
}

/// A computer empire's Antaran expedition (`0x653f90`, run after its
/// ministries, then `0x62d0a0`). When it has fewer expeditions out than
/// it wants ([`expeditions_wanted`]) and enough ready warships
/// ([`expedition_size`]), it forms one task force and sends it: from
/// the size down to 0, task force missions by how many ready ships of
/// theirs it has (most first, a later mission first on a tie; long range
/// counts long range and planet destroyer ships), the first the free
/// ships can form.
///
/// The original's builder takes the empire's whole reserve; the port's
/// task forces form at a star, so it uses the star where the empire has
/// the most ready free starships (the lowest on a tie). Ready warships
/// are its free starships of ship missions below 7 out of the delay box
/// (empire `+0x498` and `+0x4c8`, slot 112). The original counts them
/// again just before (slot 112), after the military's new task forces
/// have taken theirs; the port forms the task forces of `earlier`, the
/// empire's orders so far this turn, on a copy of the fleets first.
///
/// The New Orions send none: `0x653f90` returns at once for slot 0.
pub fn expedition(state: &GameState, me: EmpireId, earlier: &[Command]) -> Option<Command> {
    if me == crate::empire::NEW_ORIONS && !state.past.orions_explore {
        return None;
    }
    let rules = state.fleet_rules.as_deref()?;
    let e = state.empire(me)?;
    let designs = e.designs.as_slice();
    let left = state.antarans.claimed.iter().filter(|c| !**c).count() as i64;
    let held = state
        .antarans
        .holders
        .iter()
        .filter(|l| l.contains(&me))
        .count() as i64;
    let want = expeditions_wanted(held, left, state.victory.enabled)?;
    let out = state
        .antarans
        .expeditions
        .iter()
        .filter(|x| x.empire == me)
        .count() as i64;
    if want - out <= 0 {
        return None;
    }
    let fleets = fleets_after(state, me, rules, designs, earlier);
    // Those just marked to be scrapped no longer count.
    let marked = |s: &Ship| {
        let marks = |c: &Command| matches!(c, Command::ScrapShips { ships, on: true } if ships.contains(&s.id));
        earlier.iter().any(marks)
    };
    let ready = ready_warships(&fleets, me, designs);
    let ready = ready.filter(|s| !marked(s)).count() as i64;
    if ready == 0 {
        return None;
    }
    let size = expedition_size(&rules.task_forces, want, ready)?;
    build_expedition((rules, state.past.ship_order()), &fleets, designs, me, size)
}

/// The Victory screen's DEPLOY EXPEDITION: a person's expedition of the
/// `size` picked (a row of `ShipNumbers`) or the largest below it its
/// ships can form. The original's button calls the computer empires' own
/// builder (`0x62d0a0`); see [`expedition`].
pub fn expedition_of_size(
    state: &GameState,
    me: EmpireId,
    size: u8,
    earlier: &[Command],
) -> Option<Command> {
    let rules = state.fleet_rules.as_deref()?;
    let designs = state.empire(me)?.designs.as_slice();
    let fleets = fleets_after(state, me, rules, designs, earlier);
    build_expedition((rules, state.past.ship_order()), &fleets, designs, me, size)
}

/// An empire's free starships of ship missions below 7, out of the delay
/// box.
fn ready_warships<'a>(
    fleets: &'a Fleets,
    me: EmpireId,
    designs: &'a [Design],
) -> impl Iterator<Item = &'a Ship> {
    fleets.ships.iter().filter(move |s| {
        s.owner == me
            && !s.gone
            && s.task_force.is_none()
            && s.regroup == 0
            && designs
                .get(usize::from(s.design))
                .is_some_and(|d| d.kind == HullKind::Star && d.mission < WARSHIP_MISSIONS)
    })
}

/// The New Orions scrap what they have in reserve past the most their
/// difficulty allows (`0x639640`, `MaxOrionReserves`): one ship for each
/// ready warship too many, ships of their oldest designs first, and of one
/// design the last on their list. The designs they began the game with are
/// spared; the original forgets which those are once a save is loaded, which
/// is not followed (`docs/original-bugs.md`). Ships its new task forces take
/// this turn count, may be marked too, and then are kept.
pub fn spare_reserves(state: &GameState, me: EmpireId) -> Option<Command> {
    if me != crate::empire::NEW_ORIONS || state.past.orions_keep_all {
        return None;
    }
    let races = state.races.as_deref()?;
    let most = *races.military_build.orion_reserves.get(races.difficulty)?;
    let e = state.empire(me)?;
    let race = &races.race_for(e.id, e.race)?.race;
    let rules = state.fleet_rules.as_deref()?;
    let first = rules.start_rows(Some(race.species), Some(race.race));
    let first: Vec<&str> = first
        .iter()
        .filter_map(|r| Some(r.design.as_ref()?.name.as_str()))
        .collect();
    let ships = past_reserves(&state.fleets, me, e.designs.as_slice(), &first, most);
    (!ships.is_empty()).then_some(Command::ScrapShips { ships, on: true })
}

/// The ships of [`spare_reserves`]: `most` is how many ready warships are
/// kept, 0 for all, and ships of the designs named in `first` are spared.
fn past_reserves(
    fleets: &Fleets,
    me: EmpireId,
    designs: &[Design],
    first: &[&str],
    most: i64,
) -> Vec<ShipId> {
    let ready = ready_warships(fleets, me, designs).count() as i64;
    if most <= 0 || ready <= most {
        return Vec::new();
    }
    let mut spare: Vec<&Ship> = fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && s.task_force.is_none())
        .filter(|s| {
            let d = designs.get(usize::from(s.design));
            d.is_some_and(|d| d.kind == HullKind::Star && !first.contains(&d.name.as_str()))
        })
        .collect();
    spare.sort_by_key(|s| (s.design, std::cmp::Reverse(s.id)));
    let over = usize::try_from(ready - most).unwrap_or(0);
    spare.iter().take(over).map(|s| s.id).collect()
}

/// `0x62d0a0`: one task force for an expedition, `size` or below.
fn build_expedition(
    (rules, order): (&FleetRules, crate::fleet::ShipOrder),
    fleets: &Fleets,
    designs: &[Design],
    me: EmpireId,
    size: u8,
) -> Option<Command> {
    let mut by_mission = [0i64; WARSHIP_MISSIONS as usize];
    let mut at: BTreeMap<StarId, i64> = BTreeMap::new();
    for s in ready_warships(fleets, me, designs) {
        if let Some(d) = designs.get(usize::from(s.design)) {
            by_mission[d.mission as usize] += 1;
        }
        *at.entry(s.star).or_default() += 1;
    }
    let counts = [
        (0u8, by_mission[0] + by_mission[2]),
        (1, by_mission[1]),
        (2, by_mission[3]),
        (3, by_mission[4]),
        (4, by_mission[6]),
    ];
    let mut missions: Vec<(u8, i64)> = counts.into_iter().filter(|&(_, n)| n > 0).collect();
    missions.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    let star = at
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(s, _)| *s)?;
    let pool = crate::fleet::free_ships(fleets, me, designs);
    for n in (0..=size).rev() {
        for &(m, _) in &missions {
            let mut left = pool.clone();
            if crate::fleet::build(
                &rules.task_forces,
                order,
                designs,
                &fleets.ships,
                &mut left,
                m,
                n,
                crate::fleet::SIZE_SETTINGS,
            )
            .is_some()
            {
                return Some(Command::FormExpedition {
                    star,
                    mission: m,
                    size: n,
                });
            }
        }
    }
    None
}

/// `me`'s ships that its orders so far this turn (`earlier`) put in task
/// forces.
fn already_taken(
    state: &GameState,
    me: EmpireId,
    rules: &crate::fleet::FleetRules,
    designs: &[Design],
    earlier: &[Command],
) -> BTreeSet<ShipId> {
    let after = fleets_after(state, me, rules, designs, earlier);
    after
        .ships
        .iter()
        .zip(&state.fleets.ships)
        .filter(|(a, b)| a.owner == me && a.task_force.is_some() && b.task_force.is_none())
        .map(|(a, _)| a.id)
        .collect()
}

/// The fleets once `me`'s orders so far this turn (`earlier`) have formed
/// their task forces: the original's builders work on the reserve as the
/// military left it.
pub fn fleets_after(
    state: &GameState,
    me: EmpireId,
    rules: &crate::fleet::FleetRules,
    designs: &[Design],
    earlier: &[Command],
) -> crate::fleet::Fleets {
    let mut fleets = state.fleets.clone();
    for c in earlier {
        let tf = &rules.task_forces;
        match c {
            Command::FormTaskForce {
                star,
                mission,
                size,
            }
            | Command::FormTaskForceFor {
                star,
                mission,
                size,
                ..
            }
            | Command::FormExpedition {
                star,
                mission,
                size,
            } => {
                crate::fleet::form_task_force(
                    tf,
                    state.past.ship_order(),
                    &mut fleets,
                    me,
                    designs,
                    *star,
                    *mission,
                    *size,
                    0,
                    None,
                );
            }
            Command::FormTransport { star, units, .. } => {
                crate::fleet::form_transport(
                    tf,
                    state.past.ship_order(),
                    &mut fleets,
                    me,
                    designs,
                    *star,
                    units.len() as i64,
                );
            }
            Command::FormChosenTaskForce {
                star,
                mission,
                size,
                name,
                rings,
                army,
            } => {
                let troops = army.as_ref().map(|a| a.units.len() as i64);
                // An order the turn would refuse takes no ships here.
                let _ = crate::fleet::form_chosen(
                    tf,
                    &mut fleets,
                    me,
                    designs,
                    *star,
                    *mission,
                    *size,
                    name.clone(),
                    rings,
                    troops,
                );
            }
            Command::FormColonyTaskForce { ship, star, .. } => {
                let star = star.or(state.empire(me).and_then(|e| e.home));
                let star = star.unwrap_or(StarId(0));
                crate::fleet::form_colony_task_force(tf, &mut fleets, me, designs, *ship, star);
            }
            _ => {}
        }
    }
    fleets
}

/// The original's turn number (game `+10`) is the port's plus one: a
/// computer empire chooses an enemy from turn 11 (`0x654120`).
const FIGHT_FROM_TURN: u32 = 11;
/// Before turn 100 the choice of no one weighs `100 - turn` more.
const FIGHT_EARLY_TURNS: u32 = 100;

/// A computer empire chooses an empire to fight (`0x654120`, after its
/// Antaran expedition), from the original's turn 11 and only with the
/// conquest win on:
///
/// 1. No one weighs `wars² x 10 + rng[1, 21)` on the AI stream, `wars`
///    being the empires at war with it that it is in contact with
///    (`0x5bdd60`), plus `100 - turn` before turn 100.
/// 2. With no target it chooses again. With one whose slot is empty it
///    orders none and stops. Otherwise it chooses again on a roll of 1 in
///    `rng[1, 51)`.
/// 3. With fewer than two wars, or no artifact left, each other empire it
///    has a relation with weighs a third of minus its casus belli towards
///    it, plus 20 x its place in the power ranking, plus 20 for a person,
///    plus, for an empire still alive, by the artifacts it holds that
///    this one does not (`c`): with the Antaran win off `5c`; on, when
///    they would make this one's five, 200 and a new choice (unless it is
///    the target already: then the target stays and no one else is
///    weighed), else `10c`. Only an empire whose artifacts would complete
///    the five is entered, with its weight truncated, when above 0: the
///    original computes the rest and drops it (a bug kept, see
///    `docs/original-bugs.md`).
/// 4. No one is entered last, and a new choice draws from the squared
///    list ([`crate::ground::weighted_pick`], floor 0.2). An empire drawn
///    takes its weight off this one's casus belli towards it, halved
///    (towards zero) when they are at war already (order 91); the choice,
///    an empire or no one, is noted with order 92.
pub fn fight_target(state: &GameState, me: EmpireId, rng: &mut GameRng) -> Vec<Command> {
    let mut out = Vec::new();
    let turn = state.turn + 1;
    let Some(e) = state.empire(me) else {
        return out;
    };
    if turn < FIGHT_FROM_TURN || !state.victory.enabled[crate::victory::kind::CONQUEST as usize] {
        return out;
    }
    let d = &state.diplomacy;
    let wars: Vec<EmpireId> = state
        .empires
        .iter()
        .filter(|o| o.id != me)
        .filter(|o| {
            d.relation(me, o.id)
                .is_some_and(|r| r.contact != 0 && r.stance == Stance::War)
        })
        .map(|o| o.id)
        .collect();
    let n = wars.len() as i64;
    let mut none = n * n * 10 + rng.range_i64(1, 21);
    if turn < FIGHT_EARLY_TURNS {
        none += i64::from(FIGHT_EARLY_TURNS - turn);
    }
    let target = e.fight;
    let mut choose = target.is_none();
    if let Some(t) = target {
        if state.empire(t).is_none() {
            out.push(Command::SetFightTarget { empire: None });
            return out;
        }
        if rng.range_i64(1, 51) == 1 {
            choose = true;
        }
    }
    let artifacts = &state.antarans;
    let left = artifacts.claimed.iter().filter(|c| !**c).count();
    let holds = |x: EmpireId| -> Vec<usize> {
        (0..artifacts.holders.len())
            .filter(|&k| artifacts.holders[k].contains(&x))
            .collect()
    };
    let mine = holds(me);
    let antaran = state.victory.enabled[crate::victory::kind::ANTARAN as usize];
    let ranks = crate::events::rank(&state.events.power);
    let mut entries: Vec<(Option<EmpireId>, i64)> = Vec::new();
    if wars.len() < 2 || left == 0 {
        for o in state.empires.iter().filter(|o| o.id != me) {
            let Some(side) = d.relation(me, o.id).and_then(|r| r.side(me)) else {
                continue;
            };
            let mut w = Fixed::from_int(-i64::from(side.casus_belli)).div_int(3);
            if let Some(&place) = ranks.get(o.id.0 as usize) {
                w += Fixed::from_int(i64::from(place) * 20);
            }
            if o.controller == crate::empire::Controller::Human {
                w += Fixed::from_int(20);
            }
            let mut completes = false;
            if o.alive {
                let c = holds(o.id).iter().filter(|k| !mine.contains(k)).count() as i64;
                if !antaran {
                    w += Fixed::from_int(c * 5);
                } else if mine.len() as i64 + c == crate::antarans::ARTIFACTS as i64 {
                    if target == Some(o.id) {
                        choose = false;
                        break;
                    }
                    w += Fixed::from_int(200);
                    choose = true;
                    completes = true;
                } else if c != 0 {
                    w += Fixed::from_int(c * 10);
                }
            }
            if w > Fixed::ZERO && completes {
                entries.push((Some(o.id), w.trunc()));
            }
        }
    }
    entries.push((None, none));
    if !choose {
        return out;
    }
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let pick = crate::ground::weighted_pick(&entries, floor, rng).flatten();
    if let Some(p) = pick {
        let w = entries
            .iter()
            .find(|(x, _)| *x == Some(p))
            .map_or(0, |&(_, w)| w);
        let mut value = -w;
        if wars.contains(&p) {
            value /= 2;
        }
        out.push(Command::AddCasusBelli {
            toward: p,
            value: i32::try_from(value).unwrap_or(i32::MIN),
        });
    }
    out.push(Command::SetFightTarget { empire: pick });
    out
}

/// The New Orions punish no more often than every this many turns
/// (`0x638630` waits for slot 108 to reach 5).
const SMACKDOWN_WAIT: i64 = 5;
/// The least a strike force aims for (`0x6f4500` with 100).
const SMACKDOWN_FLOOR: i64 = 100;

/// The capacity of the largest hull `owner` can build (`0x49f540` names
/// `  Hull00` to `  Hull13` for slot 225's 1 to 14; `0x55d6d0` reads its
/// `ShpCpcty`), 0 when there is none.
fn largest_hull_capacity(state: &GameState, owner: EmpireId) -> Fixed {
    let (Some(races), Some(e)) = (state.races.as_deref(), state.empire(owner)) else {
        return Fixed::ZERO;
    };
    let n = e.tech.max_hull(&races.research);
    if !(1..=14).contains(&n) {
        return Fixed::ZERO;
    }
    let id = crate::modifiers::Tag::new(&format!("Hull{:02}", n - 1));
    let capacity = crate::modifiers::Tag::new("ShpCpcty");
    crate::planet_buildings::values(&races.research, id)
        .iter()
        .find(|v| v.tag == capacity)
        .map_or(Fixed::ZERO, |v| v.value)
}

/// The Mobilization Center (planet slot 27, `0x6a3770`).
const MOBILIZATION_CENTER: &str = "MoblCent";

/// The systems an empire gathers its fleets at (empire slot 205,
/// `0x67c810`): the stars of its planets with a Mobilization Center,
/// which its capital counts as having (planet slot 274, `0x6a33a0`), in
/// star order, each once.
pub fn gathering_systems(state: &GameState, me: EmpireId) -> Vec<usize> {
    let Some(e) = state.empire(me) else {
        return Vec::new();
    };
    let capital = e.home.zip(e.capital).map(|(h, o)| (h.0 as usize, o));
    let centre = crate::modifiers::Tag::new(MOBILIZATION_CENTER);
    state
        .galaxy
        .systems
        .iter()
        .enumerate()
        .filter(|(star, s)| {
            s.iter().flat_map(|s| &s.planets).any(|p| {
                p.owner == Some(me)
                    && (capital == Some((*star, p.orbit)) || p.buildings.contains(&centre))
            })
        })
        .map(|(star, _)| star)
        .collect()
}

/// What `me`'s system at `star` defends itself with (`0x632260` in its
/// mode 0): the hull points of its system ships there of the warship
/// missions, and the defences of the least defended of its planets
/// there ([`planet_defences`]). The original starts that least from the
/// largest number it can hold, which a system without planets would
/// add; an empire's system always has one.
pub fn system_guard(state: &GameState, me: EmpireId, star: usize) -> Fixed {
    let Some(e) = state.empire(me) else {
        return Fixed::ZERO;
    };
    let ships = state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && s.star.0 as usize == star)
        .filter_map(|s| e.designs.get(usize::from(s.design)))
        .filter(|d| d.kind == HullKind::System && d.mission < WARSHIP_MISSIONS)
        .fold(Fixed::ZERO, |a, d| a + d.combat.defenses.hull);
    let weakest = state
        .galaxy
        .systems
        .get(star)
        .and_then(|s| s.as_ref())
        .into_iter()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(me))
        .map(|p| planet_defences(state, StarId(star as u32), p))
        .min()
        .unwrap_or(Fixed::ZERO);
    ships + weakest
}

/// What a planet's own defences count for in a strike (planet slots 59
/// with every base and 56): its missile, direct fire and fighter bases
/// (planet slot 373 over its buildings' ` MisBase`, `FireBase` and
/// `FightBas`) and its planetary shields (`PlanShld`), each `5 x` the
/// capacity of its owner's largest hull; and the hull points of its orbital
/// ships (slot 61, `0x6a96b0`, over the planet's own ships at `+0x194`).
pub(crate) fn planet_defences(
    state: &GameState,
    star: StarId,
    planet: &crate::system::Planet,
) -> Fixed {
    planet_defences_with(state, star, planet, None)
}

/// The hull points of every planet's orbital ships, as raw fixed-point
/// numbers: for [`planet_defences_with`] over many planets.
pub(crate) fn orbital_hulls(state: &GameState) -> crate::fleet::Stations {
    let mut out = crate::fleet::Stations::default();
    for s in state.fleets.ships.iter().filter(|s| !s.gone) {
        if let Some(hull) = orbital_hull(state, s) {
            out.add(s, hull.raw());
        }
    }
    out
}

fn orbital_hull(state: &GameState, ship: &Ship) -> Option<Fixed> {
    let design = state.design(ship.owner, ship.design)?;
    (design.kind == HullKind::Orbital).then_some(design.combat.defenses.hull)
}

/// [`planet_defences`], with [`orbital_hulls`] when they are at hand.
pub(crate) fn planet_defences_with(
    state: &GameState,
    star: StarId,
    planet: &crate::system::Planet,
    orbitals: Option<&crate::fleet::Stations>,
) -> Fixed {
    let Some(races) = state.races.as_deref() else {
        return Fixed::ZERO;
    };
    let sum = |tag: &str| {
        let t = crate::modifiers::Tag::new(tag);
        planet
            .buildings
            .iter()
            .flat_map(|&b| crate::planet_buildings::values(&races.research, b))
            .filter(|v| v.tag == t)
            .fold(Fixed::ZERO, |a, v| a + v.value)
            .trunc()
    };
    let bases = sum("MisBase") + sum("FireBase") + sum("FightBas");
    let shields = sum("PlanShld");
    let per = planet.owner.map_or(Fixed::ZERO, |o| {
        largest_hull_capacity(state, o) * Fixed::from_int(5)
    });
    let ships = match (planet.owner, orbitals) {
        _ if state.past.older_scheduler_rows => Fixed::ZERO,
        (None, _) => Fixed::ZERO,
        (Some(o), Some(all)) => Fixed::from_raw(all.at(o, star, planet.orbit)),
        (Some(o), None) => {
            let ships = state.fleets.ships.iter();
            ships
                .filter(|s| !s.gone && s.owner == o && s.guards(star, planet.orbit))
                .filter_map(|s| orbital_hull(state, s))
                .fold(Fixed::ZERO, |a, h| a + h)
        }
    };
    [bases, shields]
        .iter()
        .filter(|&&n| n > 0)
        .fold(ships, |a, &n| a + Fixed::from_int(n) * per)
}

/// The New Orions punish the empire they marked (`0x638630`, the last of
/// their AI's steps, slot 0 only), once their turns since the last
/// punishment reach [`SMACKDOWN_WAIT`]. `earlier` are their orders so far
/// this turn: a mark among them counts (the original marks at once), and
/// the task forces they formed are no longer free.
///
/// 1. A planet of the marked empire is drawn from the squared list
///    ([`crate::ground::weighted_pick`], floor 0.2), each weighing its
///    people times 10, rounded (planet slot `0x4c`), entered from the
///    last of its planets to the first.
/// 2. The strike aims for the planet's defences ([`planet_defences`]),
///    the hulls of the ships at its star outside task forces (star slots
///    `0x15c`, `0x14c`) and of the marked empire's task forces there
///    (`0x49e340`), at least [`SMACKDOWN_FLOOR`], times `1.5 x (n + 1)`,
///    `n` being how often that empire was punished (its slot 108).
/// 3. From size 5 down to 0, missions drawn by `TaskForceRatios` (as for
///    a defense) form task forces from the free starships at their
///    capital's star; a mission is dropped when they cannot form it. Each
///    gets the attack duty against the marked empire at the planet's
///    star, with the way there (orders 73 and 64), until the strike has
///    what it aims for or [`MAX_FORMED`] are formed. One stronger than
///    twice what is still wanted ends that size, unless it is a
///    detachment (size 0).
/// 4. When it has what it aims for, it orders the punishment
///    (`PunishEmpire`); otherwise the task forces are broken up again
///    (`0x49c1a0`): in the port none is ordered.
pub fn smackdown(
    state: &GameState,
    me: EmpireId,
    earlier: &[Command],
    rng: &mut GameRng,
) -> Vec<Command> {
    let mut out = Vec::new();
    if me != crate::empire::NEW_ORIONS {
        return out;
    }
    let (Some(rules), Some(races), Some(e)) = (
        state.fleet_rules.as_deref(),
        state.races.as_deref(),
        state.empire(me),
    ) else {
        return out;
    };
    let marked = earlier
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::MarkSmackdown { target } => Some(*target),
            _ => None,
        })
        .or(e.smackdown);
    let Some(target) = marked.filter(|t| t.0 != 0 && t.0 < 32) else {
        return out;
    };
    let Some(victim) = state.empire(target).filter(|v| v.alive) else {
        return out;
    };
    if e.smackdowns < SMACKDOWN_WAIT {
        return out;
    }
    let galaxy = &state.galaxy;
    let planet_at = |(star, orbit): (StarId, u8)| {
        galaxy
            .systems
            .get(star.0 as usize)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
    };
    let entries: Vec<((StarId, u8), i64)> = state
        .planets_of(target)
        .into_iter()
        .rev()
        .filter_map(|at| {
            let p = planet_at(at)?;
            let people = p
                .body
                .regions
                .iter()
                .fold(Fixed::ZERO, |a, r| a + r.population);
            Some((at, (people * Fixed::from_int(10)).round()))
        })
        .collect();
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let Some(at) = crate::ground::weighted_pick(&entries, floor, rng) else {
        return out;
    };
    let Some(planet) = planet_at(at) else {
        return out;
    };
    let star = at.0;
    let fleets = fleets_after(state, me, rules, &e.designs, earlier);
    let hull_of = |s: &Ship| {
        state
            .empire(s.owner)
            .and_then(|o| o.designs.get(usize::from(s.design)))
            .map_or(Fixed::ZERO, |d| d.combat.defenses.hull)
    };
    // On a copy of the ships, but no orbital comes or goes in between.
    let mut goal = planet_defences(state, star, planet);
    for s in fleets
        .ships
        .iter()
        .filter(|s| s.star == star && !s.gone && s.task_force.is_none())
        .filter(|s| !crate::battle::in_reserve(state, s))
        .filter(|s| state.past.older_scheduler_rows || orbital_hull(state, s).is_none())
    {
        goal += hull_of(s);
    }
    for tf in fleets
        .task_forces
        .iter()
        .filter(|tf| tf.owner == target && tf.active() && tf.star == star)
    {
        goal += strength(&victim.designs, &fleets.ships, tf);
    }
    if goal < Fixed::from_int(SMACKDOWN_FLOOR) {
        goal = Fixed::from_int(SMACKDOWN_FLOOR);
    }
    let times =
        Fixed::from_ratio(3, 2).unwrap_or(Fixed::ONE) * Fixed::from_int(victim.smackdowns + 1);
    goal = goal * times;
    let Some(home) = e.home else {
        return out;
    };
    let links = crate::settling::links(galaxy, &state.travel_costs());
    // Along any lane, known or not (`0x6d3f40` with flags 4), and off the
    // lanes only where none leads there.
    let (from, to) = (home.0 as usize, star.0 as usize);
    let route = crate::settling::any_route(&links, from, to)
        .or_else(|| crate::travel::fewest_links(&crate::settling::neighbours(galaxy), from, to))
        .unwrap_or_default();
    const MISSIONS: [(u8, &[u32]); 5] = [(0, &[0, 2]), (1, &[1]), (2, &[3]), (3, &[4]), (4, &[6])];
    let designs = e.designs.as_slice();
    let ratios = races.military_build.task_force_ratios;
    let mut pool = crate::fleet::free_ships(&fleets, me, designs);
    let mut have = Fixed::ZERO;
    let mut formed = 0usize;
    for size in (0..=5u8).rev() {
        if have >= goal || formed >= MAX_FORMED {
            break;
        }
        let mut entries: Vec<(u8, i64)> = MISSIONS
            .iter()
            .filter(|(_, ms)| {
                designs.iter().any(|d| {
                    !d.deleted && !d.obsolete && d.kind == HullKind::Star && ms.contains(&d.mission)
                })
            })
            .map(|&(m, _)| (m, ratios[usize::from(m)]))
            .collect();
        while have < goal && !entries.is_empty() && formed < MAX_FORMED {
            let Some(m) = crate::ground::plain_pick(&entries, floor, rng) else {
                break;
            };
            if pool.is_empty() {
                break;
            }
            let mut left = pool.clone();
            let Some(rings) = crate::fleet::build(
                &rules.task_forces,
                state.past.ship_order(),
                designs,
                &fleets.ships,
                &mut left,
                m,
                size,
                crate::fleet::SIZE_SETTINGS,
            ) else {
                entries.retain(|&(x, _)| x != m);
                continue;
            };
            let s = rings
                .core
                .iter()
                .chain(&rings.escorts)
                .chain(&rings.pickets)
                .filter_map(|id| fleets.ships.get(id.0 as usize))
                .fold(Fixed::ZERO, |a, s| a + hull_of(s));
            if size > 0 && s > (goal - have) * Fixed::from_int(2) {
                break;
            }
            out.push(Command::FormTaskForceFor {
                star: home,
                mission: m,
                size,
                kind: duty::ATTACK,
                target: star,
                against: Some(target),
                route: route.clone(),
            });
            pool = left;
            have += s;
            formed += 1;
        }
    }
    // Short of its aim, the strike is still sent: its task forces already
    // have their orders, and the order to break up (79) takes effect at
    // the sectors' turn, after they have moved and fought.
    if formed > 0 {
        out.push(Command::AimSmackdown {
            target,
            orbit: at.1,
            call_off: have < goal,
        });
    }
    if have < goal {
        return out;
    }
    out.push(Command::PunishEmpire { target });
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_new_orions_scrap_their_oldest_designs_past_the_limit() {
        use super::*;
        let design = |name: &str, kind, mission| Design {
            data: None,
            name: name.into(),
            kind,
            mission,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 3,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let star = HullKind::Star;
        let designs = [
            design("First", star, 1),
            design("Guard", HullKind::System, 1),
            design("Old", star, 2),
            design("New", star, 2),
        ];
        let me = crate::empire::NEW_ORIONS;
        // Two of the first design, a system ship, three old (the last in a
        // task force) and two new: six are ready.
        let ships = [0, 3, 2, 1, 2, 0, 3, 2];
        let ships = ships.iter().zip(0u32..).map(|(&design, id)| Ship {
            id: ShipId(id),
            owner: me,
            design,
            star: StarId(0),
            task_force: (id == 7).then_some(TaskForceId(0)),
            gone: false,
            regroup: 0,
            settle: None,
            orbit: None,
            people: None,
        });
        let fleets = Fleets {
            ships: ships.collect(),
            ..Fleets::default()
        };
        let gone = |first: &[&str], most| -> Vec<u32> {
            let ships = past_reserves(&fleets, me, &designs, first, most);
            ships.iter().map(|s| s.0).collect()
        };
        assert!(gone(&["First"], 6).is_empty());
        assert!(gone(&["First"], 0).is_empty(), "no limit");
        assert_eq!(gone(&["First"], 5), [4]);
        assert_eq!(gone(&["First"], 3), [4, 2, 6]);
        // The first designs stay however many are too many.
        assert_eq!(gone(&["First"], 1), [4, 2, 6, 1]);
    }

    #[test]
    fn regrouping_ships_carry_no_troops() {
        use super::*;
        let design = Design {
            data: None,
            name: String::new(),
            kind: HullKind::Star,
            mission: 7,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 4,
            hull_size: 3,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let me = EmpireId(1);
        let ship = |id, owner, regroup, task_force| Ship {
            id: ShipId(id),
            owner,
            design: 0,
            star: StarId(0),
            task_force,
            gone: false,
            regroup,
            settle: None,
            orbit: None,
            people: None,
        };
        let ships = [
            ship(0, me, 0, None),
            ship(1, me, 3, None),
            ship(2, me, 0, Some(TaskForceId(0))),
            ship(3, EmpireId(2), 0, None),
        ];
        assert_eq!(free_room(&[design], &ships, me), 4);
    }

    /// What a system in danger is worth is its planets' kept values, each
    /// times its regions.
    #[test]
    fn a_threatened_system_counts_by_the_kept_values() {
        use crate::planet_value::tests::{colonies, now, planet, ME};
        for anew in [false, true] {
            let (s, at) = colonies([700, 300], anew);
            let worth = if anew { now(&s, at[0]) } else { 700 };
            let values = crate::planet_value::Valuer::new(&s);
            let star = at[0].0 .0 as usize;
            let t = super::Threatened::new(&s, &values, &[], ME, star);
            let regions = planet(&s, at[0]).body.regions.len() as u64;
            assert_eq!(t.value, u64::from(worth) * regions);
        }
    }

    #[test]
    fn threatened_systems_are_defended_in_the_originals_order() {
        let at = |star, value| super::Threatened {
            star,
            capital: false,
            centre: false,
            crossing: false,
            value,
        };
        let order = |mut list: Vec<super::Threatened>| {
            super::defence_order(&mut list);
            list.iter().map(|t| t.star).collect::<Vec<_>>()
        };
        // By value, the capital first.
        let mut home = at(4, 1);
        home.capital = true;
        assert_eq!(
            order(vec![at(1, 5), at(2, 9), at(3, 7), home]),
            [4, 2, 3, 1]
        );
        // A deployment centre goes before the others only when it is looked
        // at after them: the original says each of the two goes first.
        let mut centre = at(9, 1);
        centre.centre = true;
        assert_eq!(order(vec![at(1, 5), at(2, 9), centre]), [9, 2, 1]);
        assert_eq!(order(vec![centre, at(1, 5)]), [1, 9]);
        let mut crossing = at(8, 1);
        crossing.crossing = true;
        assert_eq!(order(vec![crossing, at(1, 5)]), [1, 8]);
    }

    use super::*;

    #[test]
    fn foreign_strength_counts_more_with_better_tech() {
        let f = Fixed::from_int;
        assert_eq!(tech_factor(f(10), f(10)), Fixed::ONE);
        assert_eq!(tech_factor(f(10), f(5)), Fixed::ONE);
        // Twice the levels: 2, halfway back to 1.
        assert_eq!(tech_factor(f(5), f(10)), Fixed::from_ratio(3, 2).unwrap());
        // The New Orions count 200: (200 / 4 + 1) / 2.
        assert_eq!(tech_factor(f(4), f(200)), Fixed::from_ratio(51, 2).unwrap());
    }

    #[test]
    fn expeditions_wanted_follow_the_artifacts_and_wins() {
        // Nothing left: none.
        assert_eq!(expeditions_wanted(2, 0, [true; 3]), None);
        // The Antaran win off: one, or two when holding four of five.
        assert_eq!(expeditions_wanted(0, 3, [true, false, true]), Some(1));
        assert_eq!(expeditions_wanted(4, 1, [true, false, true]), Some(2));
        // On: held - left + 7, doubled without conquest.
        assert_eq!(expeditions_wanted(1, 3, [true; 3]), Some(5));
        assert_eq!(expeditions_wanted(1, 3, [false, true, true]), Some(10));
        assert_eq!(expeditions_wanted(4, 1, [true; 3]), Some(20));
    }

    #[test]
    fn an_expedition_leaves_three_times_its_ships_behind() {
        use moo3_data::rules::fleet::{TaskForceRules, TaskForceSize};
        let size = |max| TaskForceSize {
            name: String::new(),
            min: 1,
            max,
            pickets: 0,
            escorts: 0,
            mission: 1,
        };
        let rules = TaskForceRules {
            sizes: vec![size(1), size(3), size(6), size(9)],
            missions: Vec::new(),
            ships: Vec::new(),
        };
        // Half of 8 is 4, past the table's last size (3): MaxShip 0 there.
        assert_eq!(expedition_size(&rules, 8, 1), Some(4));
        // Half of 6 is 3: 9 x 3 = 27 needs more than 27 ships.
        assert_eq!(expedition_size(&rules, 6, 28), Some(3));
        assert_eq!(expedition_size(&rules, 6, 27), Some(2));
        assert_eq!(expedition_size(&rules, 6, 10), Some(1));
        // Never below size 1, so 9 ships or fewer send none.
        assert_eq!(expedition_size(&rules, 6, 9), None);
        // Half of 1 is 0, held up to 1.
        assert_eq!(expedition_size(&rules, 1, 10), Some(1));
    }

    #[test]
    fn turns_round_up() {
        let f = Fixed::from_int;
        assert_eq!(turns(f(10), f(4)), 3);
        assert_eq!(turns(f(8), f(4)), 2);
        assert_eq!(turns(Fixed::ZERO, f(4)), 0);
    }
    use crate::diplomacy::{Relation, Side, Stance};
    use moo3_core::Fixed;

    fn rules() -> MilitaryBuild {
        MilitaryBuild {
            border_policy: [1, 0, 1, 2],
            border_shift: [8, 7, 3],
            ..Default::default()
        }
    }

    fn diplomacy(stance: Stance, seen: i8, policy: u8, casus_belli: i32) -> Diplomacy {
        let side = Side {
            seen_stance: seen,
            border_policy: policy,
            casus_belli,
            ..Side::default()
        };
        let mut d = Diplomacy::default();
        d.relations.push(Relation {
            empires: (EmpireId(1), EmpireId(2)),
            stance,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: [side, Side::default()],
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        });
        d
    }

    // Seventeen bands; a casus belli of 0 falls in band 8.
    const BARS: [i64; 17] = [
        -175, -150, -125, -100, -75, -50, -25, -1, 0, 25, 50, 75, 100, 125, 150, 175, 200,
    ];

    #[test]
    fn a_new_stance_starts_from_the_default() {
        let d = diplomacy(Stance::War, 2, 0, 0);
        let mut rng = GameRng::new(1);
        let c = border_policy(
            &rules(),
            &BARS,
            &d,
            EmpireId(1),
            EmpireId(2),
            Fixed::ZERO,
            &mut rng,
        );
        assert_eq!(c.note_stance, Some(3));
        // From total war: keep 8, raise 7 + 2 - 8, lower 3 + 8 - 10, so
        // mostly it stays at 2, ordered over the 0 it had.
        assert!(matches!(c.policy, Some(1..=3)), "{c:?}");
        // No record: nothing.
        let c = border_policy(
            &rules(),
            &BARS,
            &d,
            EmpireId(1),
            EmpireId(3),
            Fixed::ZERO,
            &mut rng,
        );
        assert_eq!(c, PolicyChange::default());
    }

    #[test]
    fn enforced_peace_holds_a_quiet_or_defensive_front() {
        let mut rng = GameRng::new(2);
        for _ in 0..50 {
            // Defensive under enforced peace: keep or lower, never raise.
            let d = diplomacy(Stance::EnforcedPeace, 0, 1, 0);
            let c = border_policy(
                &rules(),
                &BARS,
                &d,
                EmpireId(1),
                EmpireId(2),
                Fixed::ZERO,
                &mut rng,
            );
            assert_eq!(c.note_stance, None);
            assert!(matches!(c.policy, None | Some(0)), "{c:?}");
        }
        // Total war under enforced peace can only come down (with a
        // casus belli high enough to lower it at all: band 9).
        let d = diplomacy(Stance::EnforcedPeace, 0, 2, 50);
        let c = border_policy(
            &rules(),
            &BARS,
            &d,
            EmpireId(1),
            EmpireId(2),
            Fixed::ZERO,
            &mut rng,
        );
        assert_eq!(c.policy, Some(1));
    }

    #[test]
    fn a_low_casus_belli_raises_the_policy() {
        let mut rng = GameRng::new(3);
        let mut up = [0; 2];
        for (i, cb) in [-200, 200].into_iter().enumerate() {
            for _ in 0..200 {
                let d = diplomacy(Stance::Neutral, 2, 1, cb);
                let c = border_policy(
                    &rules(),
                    &BARS,
                    &d,
                    EmpireId(1),
                    EmpireId(2),
                    Fixed::ZERO,
                    &mut rng,
                );
                if c.policy == Some(2) {
                    up[i] += 1;
                }
            }
        }
        // Band 0: raise at 13 against keep 8; band 16: raise never.
        assert!(up[0] > 100, "{up:?}");
        assert_eq!(up[1], 0);
    }

    /// At war the policy may go one above its default, total war: a holy
    /// war (3), when the casus belli is 0 or lower (band 8 or less).
    #[test]
    fn a_holy_war_comes_from_total_war_at_a_low_casus_belli() {
        use crate::diplomacy::{HOLY_WAR_FRONT, TOTAL_WAR_FRONT};
        let mut rng = GameRng::new(4);
        let mut holy = |stance, seen, cb| {
            (0..200)
                .filter(|_| {
                    let d = diplomacy(stance, seen, TOTAL_WAR_FRONT, cb);
                    let c = border_policy(
                        &rules(),
                        &BARS,
                        &d,
                        EmpireId(1),
                        EmpireId(2),
                        Fixed::ZERO,
                        &mut rng,
                    );
                    c.policy == Some(HOLY_WAR_FRONT)
                })
                .count()
        };
        assert!(holy(Stance::War, 3, -200) > 60);
        assert_eq!(holy(Stance::War, 3, 50), 0);
        // Not at war, total war is above the default already.
        assert_eq!(holy(Stance::Neutral, 2, -200), 0);
        // It never goes higher.
        for _ in 0..200 {
            let d = diplomacy(Stance::War, 3, HOLY_WAR_FRONT, -200);
            let c = border_policy(
                &rules(),
                &BARS,
                &d,
                EmpireId(1),
                EmpireId(2),
                Fixed::ZERO,
                &mut rng,
            );
            assert_eq!(c.policy, None);
        }
    }

    /// Total war without a war comes down now and then: keep 8 against lower
    /// 1, 64 to 1 as weights are squared. A floor of 0.2 of the average
    /// leaves it out for good.
    #[test]
    fn the_smallest_chance_to_relax_a_border_comes_up() {
        use crate::diplomacy::TOTAL_WAR_FRONT;
        let relaxed = |floor| {
            let mut rng = GameRng::new(5);
            (0..6500)
                .filter(|_| {
                    let d = diplomacy(Stance::Neutral, 2, TOTAL_WAR_FRONT, 10);
                    let two = EmpireId(2);
                    let c = border_policy(&rules(), &BARS, &d, EmpireId(1), two, floor, &mut rng);
                    c.policy == Some(1)
                })
                .count()
        };
        let n = relaxed(Fixed::ZERO);
        assert!((60..=140).contains(&n), "{n}");
        assert_eq!(relaxed(Fixed::from_ratio(1, 5).unwrap()), 0);
    }
}
