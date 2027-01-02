//! The missions of a space battle's two sides (pass 209): the combat
//! scheduler's actions. See `docs/reverse-engineering/combat-and-columns.md`,
//! "Battle missions".
//!
//! Finding a battle (`0x4d0a50`) works out which missions each side may
//! take ([`open`]) and gives each side the computer's choice ([`choose`],
//! `0x634c50`, then [`settle`]). In a battle with a person in it the
//! missions are then paired ([`pair`], `tCombatSchedulerActions` kind 1),
//! which can call the fight off or let one side win without it. Every
//! battle is then set up from them ([`setup`], `0x46b480`): whether it is
//! fought at a planet, and which sides hold the planets.

use moo3_core::rng::OriginalRng;
use moo3_core::{EmpireId, Fixed, GameRng, StarId};

use crate::diplomacy::{Stance, NO_POLICY};
use crate::empire::NEW_ORIONS;
use crate::fleet::{duty, HullKind};
use crate::GameState;

/// Attack a planet of the enemy (`SCHACT00`).
pub const ASSAULT: u8 = 0;
/// Fight the enemy's ships away from the planets (`SCHACT01`).
pub const INTERCEPT: u8 = 1;
/// Stay by the enemy's planets without attacking them (`SCHACT02`).
pub const BLOCKADE: u8 = 2;
/// Stand by its own planets (`SCHACT03`).
pub const DEFEND: u8 = 3;
/// Stay where it is (`SCHACT04`).
pub const HOLD: u8 = 4;
/// None of them is open (`0x634b40`'s 5).
pub const NONE: u8 = 5;

/// Which of the five missions a side may take, by code.
pub type Open = [bool; 5];

/// The empire the Antarans and the Guardian fight as.
const MONSTERS: EmpireId = crate::guardian::GUARDIAN;

/// The most a planet's entry weighed in the target draw until network protocol
/// 100, so that the squares could not overflow. The original's do
/// ([`crate::ground::wrapped_pick_by`]).
const MOST_WEIGHT: i64 = 100_000_000;

/// The dice a side's choice is made with.
pub enum Dice {
    /// The original's own (`0x634c50`): the same turn, star and empires
    /// always give the same choice.
    Original(OriginalRng),
    /// The game's, as until network protocol 49.
    Game(GameRng),
}

impl Dice {
    /// The original's dice for the battle at `star` between empires whose
    /// slots add up to `slots`. The turn's number has gone up by the time
    /// battles are found, and the port counts turns from 0.
    pub fn of_battle(turn: u32, star: StarId, slots: u8) -> Dice {
        let star = match star.0 as u8 {
            0 => 0xff,
            s => s,
        };
        let turn = turn.wrapping_add(2) as u8;
        Dice::Original(OriginalRng::seeded(turn, star, slots))
    }

    /// A number in `[0, n)`.
    fn roll(&mut self, n: i64) -> i64 {
        match self {
            Dice::Original(d) => d.range_i64(0, n),
            Dice::Game(rng) => rng.range_i64(0, n),
        }
    }
}

/// The missions each side may take (`0x4d0a50`), from whether each side
/// has planets in the system that count and whether it has a task force
/// there. Both intercept when both have task forces. A side with planets
/// may defend them, and the other may then assault them if it has task
/// forces. A side without planets may blockade the other's, or hold its
/// position when neither has any.
pub fn open(planets: [bool; 2], fleets: [bool; 2]) -> [Open; 2] {
    let mut out = [[false; 5]; 2];
    if fleets[0] && fleets[1] {
        out[0][usize::from(INTERCEPT)] = true;
        out[1][usize::from(INTERCEPT)] = true;
    }
    for me in 0..2 {
        let them = 1 - me;
        if planets[me] {
            out[me][usize::from(DEFEND)] = true;
            if fleets[them] {
                out[them][usize::from(ASSAULT)] = true;
            }
        } else if planets[them] {
            out[me][usize::from(BLOCKADE)] = true;
        } else {
            out[me][usize::from(HOLD)] = true;
        }
    }
    out
}

/// The first open mission in the order a code asks for (`0x634b40`):
/// code 0 tries Assault, Intercept, Blockade, Defend and Hold; code 1
/// Intercept, Blockade, Defend, Hold and Assault; code 2 Blockade,
/// Defend, Hold, Intercept and Assault. [`NONE`] when none is open, and
/// for any other code.
pub fn prefer(code: u8, open: &Open) -> u8 {
    let order: [u8; 5] = match code {
        0 => [ASSAULT, INTERCEPT, BLOCKADE, DEFEND, HOLD],
        1 => [INTERCEPT, BLOCKADE, DEFEND, HOLD, ASSAULT],
        2 => [BLOCKADE, DEFEND, HOLD, INTERCEPT, ASSAULT],
        _ => return NONE,
    };
    order
        .into_iter()
        .find(|&m| open[usize::from(m)])
        .unwrap_or(NONE)
}

/// The mission finding a battle gives a side from the computer's choice
/// (`0x4d0a50`), and the planet it aims at.
///
/// A choice that is not open becomes Intercept when Assault is not open
/// either or Intercept is, even when Intercept is not open (bug 76).
/// Otherwise it, and an Assault with no planet, becomes the first open of
/// Intercept, Blockade, Defend and Hold, or Assault when none is.
pub fn settle(code: u8, planet: Option<usize>, open: &Open) -> (u8, Option<usize>) {
    let is_open = |m: u8| open.get(usize::from(m)).copied().unwrap_or(false);
    let rest = || {
        [BLOCKADE, DEFEND, HOLD]
            .into_iter()
            .find(|&m| is_open(m))
            .unwrap_or(ASSAULT)
    };
    if !is_open(code) {
        if !is_open(ASSAULT) || is_open(INTERCEPT) {
            return (INTERCEPT, None);
        }
        return (rest(), None);
    }
    match (code, planet) {
        (ASSAULT, Some(p)) => (ASSAULT, Some(p)),
        (ASSAULT, None) if is_open(INTERCEPT) => (INTERCEPT, None),
        (ASSAULT, None) => (rest(), None),
        (m, _) => (m, None),
    }
}

/// What pairing the two missions does with the battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pairing {
    /// It is fought.
    Fight,
    /// It is called off (`+0x182`).
    NoFight,
}

/// Pairs the two sides' missions in a battle with a person in it
/// (`tCombatSchedulerActions` kind 1). `targets` are the planets each
/// side aims at; `planets` the system's planets that count, in order,
/// with the side each belongs to. `coin` is the roll of `[0, 100)` the
/// original makes when both assault.
///
/// A side that assaults with no planet first takes the first planet of
/// the other side. Both assaulting: the roll, below 50, makes side 0
/// defend; else side 1. Then the table in the docs: an Intercept, a
/// Blockade or a Defend against a Defend calls the fight off, as does
/// Hold against Hold. Returns the battle's planet as it stands after the
/// table (`+0x20`), which decides whether a side wins without a fight.
pub fn pair(
    missions: &mut [u8; 2],
    targets: &mut [Option<usize>; 2],
    planets: &[(usize, usize)],
    coin: impl FnOnce() -> i64,
) -> (Pairing, Option<usize>) {
    let mut at = None;
    for &(p, side) in planets {
        if missions[0] == ASSAULT && targets[0].is_none() && side == 1 {
            targets[0] = Some(p);
            at = Some(p);
            break;
        }
        if missions[1] == ASSAULT && targets[1].is_none() && side == 0 {
            targets[1] = Some(p);
            at = Some(p);
            break;
        }
    }
    let pairing = match (missions[0], missions[1]) {
        (ASSAULT, ASSAULT) => {
            if coin() < 50 {
                missions[0] = DEFEND;
                at = targets[1];
            } else {
                missions[1] = DEFEND;
                at = targets[0];
            }
            Pairing::Fight
        }
        (ASSAULT, INTERCEPT | DEFEND) => {
            at = targets[0];
            Pairing::Fight
        }
        (INTERCEPT | DEFEND, ASSAULT) => {
            at = targets[1];
            Pairing::Fight
        }
        (INTERCEPT, INTERCEPT | BLOCKADE | HOLD) | (BLOCKADE | HOLD, INTERCEPT) => {
            at = None;
            Pairing::Fight
        }
        (INTERCEPT | BLOCKADE | DEFEND, DEFEND) | (DEFEND, INTERCEPT | BLOCKADE) | (HOLD, HOLD) => {
            Pairing::NoFight
        }
        _ => Pairing::Fight,
    };
    (pairing, at)
}

/// Sets a battle up from its missions (`0x46b480`): the planet it is
/// fought at, which is the target of the side that assaults. When both
/// assault, the roll (`[0, 100)`, `coin`), below 50, makes side 1 defend;
/// else side 0. The side that does not assault is then marked as
/// defending if it was assaulting too. With no planet no planet fights.
pub fn setup(
    missions: &mut [u8; 2],
    targets: [Option<usize>; 2],
    coin: impl FnOnce() -> i64,
) -> Option<usize> {
    if missions[0] == ASSAULT && missions[1] == ASSAULT {
        if coin() < 50 {
            missions[1] = DEFEND;
        } else {
            missions[0] = DEFEND;
        }
    }
    if missions[0] == ASSAULT {
        if missions[1] == ASSAULT {
            missions[1] = DEFEND;
        }
        targets[0]
    } else if missions[1] == ASSAULT {
        targets[1]
    } else {
        None
    }
}

/// What came of a battle's missions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// It was fought, at the planet if there is one.
    Fought(Option<usize>),
    /// The missions called it off.
    CalledOff,
    /// This side took the planet without a fight.
    Won(usize, usize),
}

/// How a battle was set up. The combat scheduler shows those with a person
/// in them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scheduled {
    pub star: StarId,
    /// The main empire of each side.
    pub empires: [EmpireId; 2],
    /// Every empire of each side, the main one first.
    pub sides: [Vec<EmpireId>; 2],
    /// How many ships each side has there.
    pub ships: [usize; 2],
    /// The strength the scheduler shows (`0x471710`), for each empire of
    /// each side in the order of `sides`: its ships and system ships, and for the owner of a planet under assault
    /// the planet itself and its orbital ships. Counted before any of the
    /// star's battles, so a later one has the ships an earlier one cost.
    pub strength: [Vec<usize>; 2],
    /// The same counted again once the battle is over, without the ships lost
    /// and the task forces that got away, in this battle or one before it.
    pub left: [Vec<usize>; 2],
    /// The same as the battle is about to start, by the missions the sides go
    /// in with: what the strength becomes as a player comes back from SYSTEM
    /// VIEW (`0x47f2ad`). No other choice counts it again. In a game of version
    /// 1.3 it goes by the planet the battle is at, as `left` does, and the
    /// scheduler shows it from the start.
    pub recount: [Vec<usize>; 2],
    /// The missions each side may take.
    pub open: [Open; 2],
    /// The computer's mission for each side.
    pub computer: [u8; 2],
    /// The missions the sides went in with: a person's choice where they
    /// made one.
    pub missions: [u8; 2],
    /// The planet each side goes for if its mission is Assault Planet, by its
    /// place in the system's list: the computer's, or the one a person
    /// chose. With none it is the other side's first.
    pub targets: [Option<usize>; 2],
    pub came: Came,
    /// A person is in it, so the combat scheduler shows it.
    pub person: bool,
    /// The battles at the star that must be over before this one starts, by
    /// their main empires: those before it that a task force of this one is
    /// in too (`0x472820`). The scheduler shows it as waiting till then.
    pub waits: Vec<[EmpireId; 2]>,
    /// The task forces each side has in the battle, at most ten with its
    /// system ships ([`crate::battle::MOST_TASK_FORCES`]). Only they bombard and
    /// land afterwards ([`crate::bombardment::phase`]).
    pub forces: [Vec<u32>; 2],
}

impl Scheduled {
    /// The strength shown for a whole side.
    pub fn strength_of(&self, side: usize) -> usize {
        self.strength[side].iter().sum()
    }

    /// The side an empire is on.
    pub fn side_of(&self, empire: EmpireId) -> Option<usize> {
        (0..2).find(|&i| self.sides[i].contains(&empire))
    }
}

/// One side of a battle, as the computer's choice sees it.
#[derive(Debug, Clone, Default)]
pub struct Side {
    pub empires: Vec<EmpireId>,
    /// Its task forces in the battle (indices into the task force list),
    /// in order.
    pub task_forces: Vec<usize>,
    /// Its planets in the system that count (indices into the system's
    /// planets), in order.
    pub planets: Vec<usize>,
}

/// The hull points (design `+0x80`) of a task force's ships, all of them
/// or only the warships (design `+0x48` below 7): `0x49b9c0` and
/// `0x49b8c0`.
fn task_force_hull(state: &GameState, tf: usize, all: bool) -> Fixed {
    let Some(tf) = state.fleets.task_forces.get(tf) else {
        return Fixed::ZERO;
    };
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| state.fleets.ships.get(s.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| state.design(s.owner, s.design))
        .filter(|d| all || d.mission < crate::military_ai::WARSHIP_MISSIONS)
        .fold(Fixed::ZERO, |a, d| a + d.combat.defenses.hull)
}

/// How much an empire's hull points count in a battle against `them`: its technology
/// factor as each of those sees it ([`crate::military_ai::tech_factor`], `0x631f30`), on
/// average. The original means to do this, but asks each of them about itself, so there the
/// factor is always 1 (bug 77); a game of 1.3 asks about the ships' owner.
fn lead(state: &GameState, owner: EmpireId, them: &[EmpireId]) -> Fixed {
    let Some(races) = state.races.as_deref().filter(|_| state.weighs_battles()) else {
        return Fixed::ONE;
    };
    if them.is_empty() {
        return Fixed::ONE;
    }
    let level = |e| crate::military_ai::tech_level(state, &races.research, e);
    let own = level(owner);
    let all = them.iter().fold(Fixed::ZERO, |a, &e| {
        a + crate::military_ai::tech_factor(level(e), own)
    });
    all.div_int(them.len() as i64)
}

/// A side's strength against `them` (`0x632550` plus `0x6326e0`): the hull points of its
/// task forces in the battle and of its system ships at the star, the
/// warships only or every ship, each empire's times its [`lead`]. Orbital ships count
/// with their planet ([`target`]). The ships outside task
/// forces are the empire's system ships there (system slot `0x14c`): an
/// orbital is in its planet's own list and counts only for that planet
/// ([`stations`]).
pub fn strength(state: &GameState, star: StarId, (side, them): (&Side, &Side), all: bool) -> Fixed {
    let leads = side.empires.iter();
    let leads: Vec<_> = leads.map(|&e| (e, lead(state, e, &them.empires))).collect();
    let lead_of = |owner: EmpireId| {
        let its = leads.iter().find(|(e, _)| *e == owner);
        its.map_or(Fixed::ONE, |l| l.1)
    };
    let fleets = side.task_forces.iter().fold(Fixed::ZERO, |a, &t| {
        let owner = state.fleets.task_forces.get(t).map(|t| t.owner);
        a + task_force_hull(state, t, all) * owner.map_or(Fixed::ONE, lead_of)
    });
    let local = state
        .fleets
        .ships
        .iter()
        .filter(|s| !s.gone && s.star == star && s.task_force.is_none())
        .filter(|s| !crate::battle::in_reserve(state, s))
        .filter(|s| side.empires.contains(&s.owner))
        .filter_map(|s| Some((s.owner, state.design(s.owner, s.design)?)))
        .filter(|(_, d)| d.kind != HullKind::Orbital || state.past.stations_guard_all)
        .filter(|(_, d)| all || d.mission < crate::military_ai::WARSHIP_MISSIONS)
        .fold(Fixed::ZERO, |a, (owner, d)| {
            a + d.combat.defenses.hull * lead_of(owner)
        });
    fleets + local
}

/// The hull points of the orbitals at a planet (planet slot `0xf4`,
/// `0x6a96b0`, over its own list `+0x194`).
fn stations(state: &GameState, star: StarId, planet: &crate::system::Planet) -> Fixed {
    state
        .fleets
        .ships
        .iter()
        .filter(|s| !s.gone && Some(s.owner) == planet.owner && s.guards(star, planet.orbit))
        .filter_map(|s| state.design(s.owner, s.design))
        .filter(|d| d.kind == HullKind::Orbital)
        .fold(Fixed::ZERO, |a, d| a + d.combat.defenses.hull)
}

/// The highest border policy (`0x5be080`) any empire of `me` has towards
/// any of `them`, leaving out [`NO_POLICY`]; that when all are.
fn border_policy(state: &GameState, me: &[EmpireId], them: &[EmpireId]) -> u8 {
    let mut best = NO_POLICY;
    for &a in me {
        for &b in them {
            let p = state
                .diplomacy
                .relation(a, b)
                .and_then(|r| r.side(a))
                .map_or(NO_POLICY, |s| s.border_policy);
            if p != NO_POLICY && (best == NO_POLICY || p > best) {
                best = p;
            }
        }
    }
    best
}

fn at_war(state: &GameState, a: EmpireId, b: EmpireId) -> bool {
    state
        .diplomacy
        .relation(a, b)
        .is_some_and(|r| r.stance == Stance::War)
}

/// The planet the side would assault (`0x636880`) and whether it is one
/// it has the advantage over. For each of the enemy's planets in the
/// system, with `v` its value as its last turn left it
/// ([`crate::classes::Standing::worth`]) times its regions (`0x6a6ce0`), at least
/// 100, its defence is its defences (`planet_defences` and its [`stations`]) times
/// the average technology factor of its owner against the side's empires, plus the
/// enemy's strength `e`, and `r` the side's strength `m` over that (2
/// when it is not above 0). When `r` is above the advantage needed, the
/// planet goes in the first list with weight `ceil(v x (r - need))`;
/// else in the second with `ceil(v x r)`, at least 1. Both are squared
/// lists with a floor of 0.2 of the average, whose squares run over
/// ([`crate::ground::wrapped_pick_by`]); a draw from the first gives
/// an advantage, else one from the second gives a planet only.
fn target(
    state: &GameState,
    star: StarId,
    (me, them): (&Side, &Side),
    need: Fixed,
    (m, e): (Fixed, Fixed),
    dice: &mut Dice,
) -> (Option<usize>, bool) {
    let Some(system) = state
        .galaxy
        .systems
        .get(star.0 as usize)
        .and_then(|s| s.as_ref())
    else {
        return (None, false);
    };
    let research = state.races.as_deref().map(|r| &r.research);
    let mut ahead: Vec<(usize, i64)> = Vec::new();
    let mut behind: Vec<(usize, i64)> = Vec::new();
    // Each empire's planets here in the order it came to have them.
    let of = |owner: EmpireId| -> Vec<usize> {
        if state.past.older_landings {
            return them.planets.clone();
        }
        let held = state.planet_order(owner);
        let here = held.into_iter().find(|(s, _)| *s == star);
        here.into_iter()
            .flat_map(|(_, orbits)| orbits)
            .filter_map(|o| system.planets.iter().position(|p| p.orbit == o))
            .filter(|p| them.planets.contains(p))
            .collect()
    };
    let values = crate::planet_value::Valuer::new(state);
    for &owner in &them.empires {
        for p in of(owner) {
            let Some(planet) = system.planets.get(p) else {
                continue;
            };
            if planet.owner != Some(owner) {
                continue;
            }
            let regions = i64::try_from(planet.body.regions.len()).unwrap_or(0);
            let worth = planet.standing.worth;
            let worth = worth.unwrap_or_else(|| values.value(star.0 as usize, planet).total());
            let value = i64::from(worth);
            let v = (value * regions).max(100);
            let factor = match research {
                Some(rules) if !me.empires.is_empty() => {
                    let sum = me.empires.iter().fold(Fixed::ZERO, |a, &mine| {
                        a + crate::military_ai::tech_factor(
                            crate::military_ai::tech_level(state, rules, mine),
                            crate::military_ai::tech_level(state, rules, owner),
                        )
                    });
                    sum.div_int(me.empires.len() as i64)
                }
                _ => Fixed::ONE,
            };
            let mut own = crate::military_ai::planet_defences(state, star, planet);
            // Protocol 101 had them count here alone.
            if state.past.older_scheduler_rows && !state.past.stations_guard_all {
                own += stations(state, star, planet);
            }
            let defence = own * factor + e;
            let r = if defence > Fixed::ZERO {
                m.checked_div(defence).unwrap_or(Fixed::from_int(2))
            } else {
                Fixed::from_int(2)
            };
            let over = r - need;
            if over > Fixed::ZERO {
                let w = crate::projects::ceil(Fixed::from_int(v) * over);
                ahead.push((p, w));
            } else {
                let w = crate::projects::ceil(Fixed::from_int(v) * r).max(1);
                behind.push((p, w));
            }
        }
    }
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let found = !ahead.is_empty();
    let list = if found { ahead } else { behind };
    let picked = if state.past.stations_guard_all {
        let list: Vec<_> = list.iter().map(|&(p, w)| (p, w.min(MOST_WEIGHT))).collect();
        crate::ground::weighted_pick_by(&list, floor, |n| dice.roll(n))
    } else {
        let list: Vec<_> = list.iter().map(|&(p, w)| (p, w as i32)).collect();
        crate::ground::wrapped_pick_by(&list, floor, |n| dice.roll(n))
    };
    (picked, found)
}

/// The computer's choice of mission for side `me` against `them`
/// (`0x634c50`): a mission, already turned into an open one by
/// [`prefer`] ([`NONE`] when none is), and the planet it aims at. See
/// the docs for the steps.
pub fn choose(
    state: &GameState,
    star: StarId,
    (me, them): (&Side, &Side),
    open: &Open,
    dice: &mut Dice,
) -> (u8, Option<usize>) {
    let ours = me.planets.len();
    let theirs = them.planets.len();
    if me.empires.contains(&MONSTERS) {
        return (prefer(INTERCEPT, open), None);
    }
    let m = strength(state, star, (me, them), false);
    let e = strength(state, star, (them, me), true);
    let advantage = |policy: u8| {
        state.races.as_deref().map_or(Fixed::ONE, |r| {
            r.military_build.advantage_needed[usize::from(ours > 0)]
                .get(usize::from(policy))
                .copied()
                .unwrap_or(Fixed::ONE)
        })
    };
    if me.empires.contains(&NEW_ORIONS) {
        return new_orions(state, star, (me, them), open, (m, e), dice);
    }
    if theirs == 0 && them.empires.contains(&NEW_ORIONS) {
        return (prefer(BLOCKADE, open), None);
    }
    // When the enemy has planets here, the original clears the duty of
    // any of the side's task forces sent to explore this star, until one
    // with another duty; the port's task forces have no exploring duty.
    if m <= Fixed::ZERO {
        return (prefer(BLOCKADE, open), None);
    }
    let policy = border_policy(state, &me.empires, &them.empires);
    if policy == crate::diplomacy::QUIET_FRONT {
        return (prefer(BLOCKADE, open), None);
    }
    let need = advantage(policy);
    // In 1.3 a person's own gifts are no targets, and a side with nothing else here
    // is left in peace.
    let given = state.given_by(star, me, them);
    if !given.is_empty() && given.len() == theirs {
        return (prefer(BLOCKADE, open), None);
    }
    let others = Side {
        planets: them
            .planets
            .iter()
            .copied()
            .filter(|p| !given.contains(p))
            .collect(),
        ..them.clone()
    };
    let (planet, found) = target(state, star, (me, &others), need, (m, e), dice);
    if policy == crate::diplomacy::DEFENSIVE_FRONT && ours == 0 {
        let sent = me.task_forces.iter().any(|&t| {
            state
                .fleets
                .task_forces
                .get(t)
                .and_then(|tf| tf.duty.as_ref())
                .is_some_and(|d| {
                    d.kind == duty::ATTACK
                        && d.target == star
                        && d.against.is_some_and(|a| them.empires.contains(&a))
                })
        });
        let code = match (sent, found) {
            (true, true) => ASSAULT,
            (true, false) => INTERCEPT,
            (false, _) => BLOCKADE,
        };
        return (prefer(code, open), planet);
    }
    // A holy war.
    if policy == crate::diplomacy::HOLY_WAR_FRONT {
        let code = if ours == 0 || found {
            ASSAULT
        } else {
            BLOCKADE
        };
        return (prefer(code, open), planet);
    }
    if policy == NO_POLICY {
        let d = diplomatic_modifier(state, &me.empires);
        if holds_back(d, state.past.older_scheduler_rows, dice) {
            return (prefer(BLOCKADE, open), planet);
        }
    }
    if found {
        return (prefer(ASSAULT, open), planet);
    }
    let code = if m > need * e { INTERCEPT } else { BLOCKADE };
    (prefer(code, open), planet)
}

/// Whether a side that never met the other holds back, drawn by its average
/// `RceDiplo` modifier. The list is of the squared kind, like the targets':
/// a race with 1 holds back 4 times in 13. With `plain` the weights count as
/// they are.
fn holds_back(d: i64, plain: bool, dice: &mut Dice) -> bool {
    let list = [(true, d + 1), (false, 4 - d)];
    let drawn = if plain {
        crate::foreign_ai::plain_draw_by(&list, |n| dice.roll(n))
    } else {
        let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
        crate::ground::weighted_pick_by(&list, floor, |n| dice.roll(n))
    };
    drawn == Some(true)
}

/// The average `RceDiplo` modifier of a side's empires, rounded.
fn diplomatic_modifier(state: &GameState, empires: &[EmpireId]) -> i64 {
    let Some(races) = state.races.as_deref() else {
        return 0;
    };
    let mut sum = Fixed::ZERO;
    let mut n = 0;
    for &id in empires {
        let Some(e) = state.empire(id) else {
            continue;
        };
        if let Some(info) = races.race_for(e.id, e.race) {
            sum += info
                .modifiers(&e.effects())
                .level(crate::modifiers::Tag::new("RceDiplo"))
                .unwrap_or(Fixed::ZERO);
        }
        n += 1;
    }
    if n == 0 {
        return 0;
    }
    sum.div_int(n).round()
}

/// The New Orions' choice (`0x634c50` for a side with empire 0): they
/// follow their strike force. The advantage they need is 0.9.
fn new_orions(
    state: &GameState,
    star: StarId,
    (me, them): (&Side, &Side),
    open: &Open,
    strengths: (Fixed, Fixed),
    dice: &mut Dice,
) -> (u8, Option<usize>) {
    let need = Fixed::parse_decimal("0.9").unwrap_or(Fixed::ONE);
    let ours = me.planets.len();
    let theirs = them.planets.len();
    let aim = me.task_forces.iter().find_map(|&t| {
        let tf = state.fleets.task_forces.get(t)?;
        let d = tf.duty.as_ref()?;
        let aim = (d.target, d.against, tf.strike_orbit);
        (tf.travel.is_none() && d.kind == duty::ATTACK).then_some(aim)
    });
    let owner = |p: Option<usize>| {
        let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
        system.planets.get(p?)?.owner
    };
    let at_war_with_them = || them.empires.iter().any(|&o| at_war(state, NEW_ORIONS, o));
    let Some((aim_star, against, orbit)) = aim else {
        if ours == 0 {
            return (prefer(BLOCKADE, open), None);
        }
        if theirs > 0 {
            let (p, _) = target(state, star, (me, them), need, strengths, dice);
            if p.is_some() {
                return (prefer(ASSAULT, open), p);
            }
        }
        return (prefer(INTERCEPT, open), None);
    };
    // Their aim names a planet. Without one it is the first of that empire's
    // here.
    let orbit = orbit.filter(|_| !state.past.strikes_at_target_only);
    let aimed = (aim_star == star)
        .then(|| {
            let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
            system.planets.iter().position(|p| {
                let its = orbit.map_or(true, |o| p.orbit == o);
                its && p.owner.is_some() && p.owner == against
            })
        })
        .flatten();
    if aim_star == star && aimed.is_some() {
        if against.is_some_and(|a| them.empires.contains(&a)) {
            return (prefer(ASSAULT, open), aimed);
        }
        let (p, _) = target(state, star, (me, them), need, strengths, dice);
        let code = if p.is_some() { ASSAULT } else { INTERCEPT };
        return (prefer(code, open), p);
    }
    if aim_star != star && ours != 0 {
        return (prefer(INTERCEPT, open), None);
    }
    let (p, found) = target(state, star, (me, them), need, strengths, dice);
    let o = owner(p);
    let takes = if aim_star != star {
        o.is_some() && (o == against || (found && o.is_some_and(|o| at_war(state, NEW_ORIONS, o))))
    } else {
        found && o.is_some() && (o == against || o.is_some_and(|o| at_war(state, NEW_ORIONS, o)))
    };
    if takes {
        return (prefer(ASSAULT, open), p);
    }
    if at_war_with_them() {
        return (prefer(INTERCEPT, open), p);
    }
    (prefer(BLOCKADE, open), p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Open = [true; 5];

    /// An orbital is in its own planet's list: it adds to that planet's defence
    /// and not to its side's ships, which guard every planet there. Until
    /// protocol 100 the port had all of them guard every planet.
    #[test]
    fn an_orbital_guards_its_own_planet_only() {
        use crate::fleet::{Design, Ship};
        let mut s = GameState::new(1, &Default::default());
        s.fleets = Default::default();
        let ai = crate::empire::Controller::Ai;
        let mut e = crate::empire::Empire::new(EmpireId(0), String::new(), ai, 0, None);
        let design = |kind, hull| {
            let mut combat = crate::fleet::CombatProfile::default();
            combat.defenses.hull = Fixed::from_int(hull);
            Design {
                data: None,
                name: String::new(),
                kind,
                mission: 0,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 0,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: combat.into(),
            }
        };
        e.designs = vec![
            design(HullKind::System, 300),
            design(HullKind::Orbital, 900),
        ];
        s.empires.push(e);
        let star = StarId(5);
        // Two system ships, two orbitals at the planet in orbit 2, one at 4.
        for (design, orbit) in [
            (0, None),
            (0, None),
            (1, Some(2)),
            (1, Some(2)),
            (1, Some(4)),
        ] {
            let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: EmpireId(0),
                design,
                star,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit,
            });
        }
        let side = Side {
            empires: vec![EmpireId(0)],
            ..Default::default()
        };
        assert_eq!(
            strength(&s, star, (&side, &Side::default()), true),
            Fixed::from_int(600)
        );
        let mut planet = crate::specials::tests::planet(1);
        planet.owner = Some(EmpireId(0));
        planet.orbit = 2;
        assert_eq!(stations(&s, star, &planet), Fixed::from_int(1800));
        planet.orbit = 4;
        assert_eq!(stations(&s, star, &planet), Fixed::from_int(900));
        planet.orbit = 3;
        assert_eq!(stations(&s, star, &planet), Fixed::ZERO);
        s.past.stations_guard_all = true;
        assert_eq!(
            strength(&s, star, (&side, &Side::default()), true),
            Fixed::from_int(3300)
        );
    }

    /// Bug 77: in a game of 1.3 an empire's ships count for more by how far its technology
    /// is ahead of the enemy's. In the original's they never do.
    #[test]
    fn strengths_go_by_technology_ahead_of_the_enemys() {
        use crate::fleet::Ship;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let mut races = crate::RaceRules::new(&rules.game_rules().unwrap(), 2);
        let fields = &mut std::sync::Arc::make_mut(&mut races).research.fields;
        // One field that counts is enough, whatever the made-up rules have.
        let field = crate::research::FieldRule {
            id: "Energ".into(),
            school: None,
            multiplier: Fixed::ONE,
            base: Fixed::ONE,
        };
        *fields = vec![field];
        let mut s = GameState::new(1, &Default::default());
        s.races = Some(races);
        s.fleets = Default::default();
        s.empires.clear();
        let star = StarId(5);
        // Levels 1 + 9, 1 + 4 and 1 + 19, a ship of 100 hull points each.
        for (id, level) in [(0, 0), (1, 9), (2, 4), (3, 19)] {
            let ai = crate::empire::Controller::Ai;
            let mut e = crate::empire::Empire::new(EmpireId(id), String::new(), ai, 0, None);
            e.tech.fields = vec![crate::research::Field {
                level,
                highest: 1,
                cost: 0,
                points: 0,
                slider: 0,
                locked: false,
                allocation: 0,
            }];
            let mut combat = crate::fleet::CombatProfile::default();
            combat.defenses.hull = Fixed::from_int(100);
            e.designs = vec![crate::fleet::Design {
                data: None,
                name: String::new(),
                kind: HullKind::System,
                mission: 0,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 0,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: combat.into(),
            }];
            s.empires.push(e);
            s.fleets.ships.push(Ship {
                id: moo3_core::ShipId(id),
                owner: EmpireId(id),
                design: 0,
                star,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
        let side = |ids: &[u32]| Side {
            empires: ids.iter().map(|&i| EmpireId(i)).collect(),
            ..Default::default()
        };
        let of = |s: &GameState, us: &[u32], them: &[u32]| {
            strength(s, star, (&side(us), &side(them)), true)
        };
        let f = Fixed::from_int;
        for (us, them) in [(&[1][..], &[2][..]), (&[1, 3], &[2]), (&[0], &[1])] {
            assert_eq!(of(&s, us, them), f(100 * us.len() as i64));
        }
        s.edition = crate::Edition::V1_3;
        // Twice the level: halfway from 1 to 2. The one behind counts in full.
        assert_eq!(of(&s, &[1], &[2]), f(150));
        assert_eq!(of(&s, &[2], &[1]), f(100));
        // An average over the enemy's empires, and each ally by its own: 4 times the
        // level is 2.5.
        assert_eq!(of(&s, &[1], &[2, 3]), f(125));
        assert_eq!(of(&s, &[1, 3], &[2]), f(150 + 250));
        // The New Orions count as level 200.
        assert_eq!(of(&s, &[0], &[1]), f(1050));
        s.past.battles_weighed_wrongly = true;
        assert_eq!(of(&s, &[1], &[2]), f(100));
    }

    #[test]
    fn a_battles_dice_are_the_originals() {
        // KLACKON's save of turn 202 (201 here), slots 1 and 27 at Pinell;
        // star 0 counts as 255.
        assert_eq!(Dice::of_battle(201, StarId(1), 28).roll(1000), 307);
        assert_eq!(Dice::of_battle(0, StarId(0), 28).roll(1000), 614);
        // A turn's number is a byte.
        assert_eq!(Dice::of_battle(457, StarId(1), 28).roll(1000), 307);
    }

    #[test]
    fn a_side_that_never_met_the_other_draws_as_the_original() {
        // KLACKON's battles of turn 206 (205 here) with empires it never met,
        // by star and slots, as recorded in the running original: the roll
        // after the target's, for a race with `RceDiplo` 1.
        let battles = [(2, 14), (21, 15), (25, 15), (43, 15), (55, 15), (83, 15)];
        let back = battles.map(|(star, slots)| {
            let mut dice = Dice::of_battle(205, StarId(star), slots);
            dice.roll(1);
            holds_back(1, false, &mut dice)
        });
        assert_eq!(back, [false, false, false, false, true, false]);
    }

    #[test]
    fn missions_open_by_planets_and_fleets() {
        // Both with ships, side 0 with planets.
        let o = open([true, false], [true, true]);
        assert_eq!(o[0], [false, true, false, true, false]);
        assert_eq!(o[1], [true, true, true, false, false]);
        // Nobody has planets: intercept or hold.
        let o = open([false, false], [true, true]);
        assert_eq!(o[0], [false, true, false, false, true]);
        // Planets alone on side 0: it may only defend; side 1 assault or
        // blockade.
        let o = open([true, false], [false, true]);
        assert_eq!(o[0], [false, false, false, true, false]);
        assert_eq!(o[1], [true, false, true, false, false]);
    }

    #[test]
    fn a_code_takes_the_first_open_mission_in_its_order() {
        assert_eq!(prefer(0, &ALL), ASSAULT);
        assert_eq!(prefer(1, &ALL), INTERCEPT);
        assert_eq!(prefer(2, &ALL), BLOCKADE);
        let only_assault = [true, false, false, false, false];
        assert_eq!(prefer(1, &only_assault), ASSAULT);
        assert_eq!(prefer(2, &[false, true, false, false, false]), INTERCEPT);
        assert_eq!(prefer(2, &[false; 5]), NONE);
        assert_eq!(prefer(7, &ALL), NONE);
    }

    #[test]
    fn a_closed_choice_falls_back_as_the_original_does() {
        // Not open, Assault not open: Intercept, open or not (bug 76).
        let defend_only = [false, false, false, true, false];
        assert_eq!(settle(NONE, None, &defend_only), (INTERCEPT, None));
        // Not open, Assault open and Intercept not: Blockade, Defend, Hold.
        let assault_blockade = [true, false, true, false, false];
        assert_eq!(settle(HOLD, None, &assault_blockade), (BLOCKADE, None));
        assert_eq!(
            settle(HOLD, None, &[true, false, false, false, false]),
            (ASSAULT, None)
        );
        // Assault with a planet stays; without one it falls back.
        assert_eq!(settle(ASSAULT, Some(2), &ALL), (ASSAULT, Some(2)));
        assert_eq!(settle(ASSAULT, None, &ALL), (INTERCEPT, None));
        assert_eq!(settle(ASSAULT, None, &assault_blockade), (BLOCKADE, None));
        assert_eq!(settle(DEFEND, Some(2), &ALL), (DEFEND, None));
    }

    #[test]
    fn pairing_calls_off_or_places_the_fight() {
        let mut t = [Some(4), Some(5)];
        let mut m = [ASSAULT, INTERCEPT];
        assert_eq!(pair(&mut m, &mut t, &[], || 0), (Pairing::Fight, Some(4)));
        let mut m = [DEFEND, ASSAULT];
        assert_eq!(pair(&mut m, &mut t, &[], || 0), (Pairing::Fight, Some(5)));
        for both in [
            [INTERCEPT, DEFEND],
            [BLOCKADE, DEFEND],
            [DEFEND, DEFEND],
            [HOLD, HOLD],
        ] {
            let mut m = both;
            assert_eq!(
                pair(&mut m, &mut t, &[], || 0).0,
                Pairing::NoFight,
                "{both:?}"
            );
        }
        let mut m = [INTERCEPT, HOLD];
        assert_eq!(pair(&mut m, &mut t, &[], || 0), (Pairing::Fight, None));
        // Both assault: the roll picks who defends.
        let mut m = [ASSAULT, ASSAULT];
        assert_eq!(pair(&mut m, &mut t, &[], || 49), (Pairing::Fight, Some(5)));
        assert_eq!(m, [DEFEND, ASSAULT]);
        let mut m = [ASSAULT, ASSAULT];
        assert_eq!(pair(&mut m, &mut t, &[], || 50), (Pairing::Fight, Some(4)));
        assert_eq!(m, [ASSAULT, DEFEND]);
        // An assault with no target takes the other side's first planet.
        let mut t = [None, None];
        let mut m = [ASSAULT, INTERCEPT];
        let planets = [(0, 0), (3, 1), (6, 1)];
        assert_eq!(
            pair(&mut m, &mut t, &planets, || 0),
            (Pairing::Fight, Some(3))
        );
        assert_eq!(t, [Some(3), None]);
    }

    #[test]
    fn setup_fights_at_the_assaulted_planet() {
        let mut m = [ASSAULT, INTERCEPT];
        assert_eq!(setup(&mut m, [Some(2), None], || 0), Some(2));
        let mut m = [DEFEND, ASSAULT];
        assert_eq!(setup(&mut m, [None, Some(7)], || 0), Some(7));
        let mut m = [DEFEND, INTERCEPT];
        assert_eq!(setup(&mut m, [None, None], || 0), None);
        // Both assault: below 50, side 1 defends.
        let mut m = [ASSAULT, ASSAULT];
        assert_eq!(setup(&mut m, [Some(1), Some(2)], || 10), Some(1));
        assert_eq!(m, [ASSAULT, DEFEND]);
        let mut m = [ASSAULT, ASSAULT];
        assert_eq!(setup(&mut m, [Some(1), Some(2)], || 90), Some(2));
        assert_eq!(m, [DEFEND, ASSAULT]);
    }
}
