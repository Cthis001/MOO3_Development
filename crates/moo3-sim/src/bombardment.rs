//! The bombardment phase of a turn: what the winner of an assault does to
//! the planet it won its way to. See `docs/reverse-engineering/ground-combat.md`,
//! "The bombardment phase".
//!
//! After the space battles the original marks the battles whose winner
//! assaulted a planet (`0x4758f0`) and lets each winner attack it from
//! orbit: a computer empire at once, a person on a second page of the
//! combat scheduler (`0x484dd0`). There AI Control has the computer do it
//! for them (`0x637080`), and Control Combat opens a screen with five orders
//! (`0x442050`).
//!
//! The port plays the turn before that page shows, with the computer doing
//! it, and plays it again with what the person orders instead
//! ([`Command::OrbitalAttack`](crate::Command::OrbitalAttack)). A computer
//! winner takes the same step at the planet it won, and attacks no other.
//! The New Orions have a branch of their own ([`Place::strike`]).

use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StarId, StateHasher, TaskForceId};

use crate::battle::BattleRecord;
use crate::battle_missions::{Came, Scheduled, ASSAULT, BLOCKADE};
use crate::diplomacy::Stance;
use crate::empire::NEW_ORIONS;
use crate::fleet::{duty, HullKind};
use crate::ground::{self, FULL_BOMBARDMENT};
use crate::system::Planet;
use crate::{Command, Controller, GameState, Issuer};

/// One thing a person has done at a planet in the phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    /// Control Combat: the computer does nothing for them.
    Control,
    /// AI Control: the computer's own step (`0x637080`). A person who says
    /// nothing gets it once.
    Auto,
    /// BOMBARD PLANET: once at level 1.
    Bombard,
    /// UNLOAD ALL ORDNANCE ON PLANET: the levels left of four, at once.
    Unload,
    /// DESTROY PLANET.
    Destroy,
    /// LAND TROOPS: a quarter of the task forces with troops.
    Land,
    /// LAND ALL TROOPS.
    LandAll,
}

impl Act {
    pub const ALL: [Act; 7] = [
        Act::Control,
        Act::Auto,
        Act::Bombard,
        Act::Unload,
        Act::Destroy,
        Act::Land,
        Act::LandAll,
    ];

    /// The number it goes by in an encoded order.
    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(code: u8) -> Option<Act> {
        Act::ALL.get(usize::from(code)).copied()
    }
}

/// An order for the phase, kept until it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ordered {
    pub by: EmpireId,
    pub star: StarId,
    pub orbit: u8,
    pub act: Act,
}

impl StableHash for Ordered {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.by.0);
        h.u32(self.star.0);
        h.u8(self.orbit);
        h.u8(self.act.code());
    }
}

/// What a row of the page shows of both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Figures {
    /// Allied Strength: the ships of the whole side's task forces there
    /// (`0x49a540`).
    pub ships: usize,
    /// The strength of the troops aboard the person's own (`0x59e160`).
    pub troops: i64,
    /// How many of the side's task forces carry troops, those the battle
    /// destroyed too: what a lost ship carried goes only as the turn ends. In
    /// version 1.3 it goes with the ship, and only the person's own count.
    pub carriers: usize,
    /// How many of the carriers have a ship left. With none as the screen
    /// opens, LAND TROOPS is not offered (`0x442050`). None while a blockade
    /// keeps them from landing (version 1.3).
    pub landers: usize,
    /// Buildings and economy areas standing (`0x43e140`).
    pub buildings: usize,
    /// The strength of the owner's troops on the planet.
    pub defenders: i64,
    /// Its people (planet slot `0x4c`).
    pub population: Fixed,
}

/// An act carried out, and how things stood after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub act: Act,
    pub after: Figures,
}

/// A planet its winner may attack from orbit this turn, for the turn's
/// report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attack {
    pub star: StarId,
    pub orbit: u8,
    /// The winner, and every empire of their side of the battle.
    pub by: EmpireId,
    /// Whether the winner is a person, who gives the orders.
    pub person: bool,
    pub side: Vec<EmpireId>,
    pub owner: EmpireId,
    /// One of the person's task forces can destroy the planet.
    pub destroyer: bool,
    /// What the side's ships bombard with together.
    pub power: Fixed,
    pub before: Figures,
    pub steps: Vec<Step>,
}

impl Attack {
    /// How things stand after everything done.
    pub fn now(&self) -> Figures {
        self.steps.last().map_or(self.before, |s| s.after)
    }

    /// How many of `act` were carried out.
    pub fn count(&self, act: Act) -> usize {
        self.steps.iter().filter(|s| s.act == act).count()
    }
}

/// The most bombardments, and landings, a person makes at one planet.
pub const PRESSES: usize = 4;

/// How many task forces of `n` with troops each LAND TROOPS but the last
/// lands: `n x 0.25 + 0.5`, rounded, at least one.
pub fn quota(n: usize) -> usize {
    n / 4 + 1
}

/// The missile, fire and fighter bases (planet slot 58, `0x6a9040`).
const BASES: [&str; 3] = ["MisBase1", "BeamBase", "SpaceBas"];

/// Whether any of the planet's bases still stand.
fn defended(planet: &Planet) -> bool {
    let regions = planet.body.regions.iter().flat_map(|r| &r.buildings);
    let mut all = planet.buildings.iter().chain(regions);
    all.any(|b| BASES.iter().any(|n| *b == crate::modifiers::Tag::new(n)))
}

/// Buildings the page counts (`0x43e140`): the planet's own, each region's,
/// and each economy area with those in it, for the two general areas.
pub fn buildings(planet: &Planet) -> usize {
    let of = |r: &crate::system::Region| {
        let areas = (0..2).filter(|&i| r.areas.0[i].is_some());
        r.buildings.len() + areas.map(|i| 1 + r.area_buildings[i].len()).sum::<usize>()
    };
    planet.buildings.len() + planet.body.regions.iter().map(of).sum::<usize>()
}

/// The task forces of `side` at `star`. Those that got away from the battle are
/// still there and take part: the original asks only whether one was destroyed
/// (`0x525c70`), or not even that (`0x479bf0`, `0x637770`).
///
/// Only those in the battle, `fought`, have a part: the phase works on the
/// battle's own list (`0x475bd0`), which holds at most ten a side. `None` asks
/// for every one there, as until network protocol 140.
fn task_forces(
    state: &GameState,
    side: &[EmpireId],
    star: StarId,
    fought: Option<&[u32]>,
) -> Vec<TaskForceId> {
    let away = |t: &crate::fleet::TaskForce| t.blocked && state.past.retreats_take_all;
    let all = state.fleets.task_forces.iter();
    all.filter(|t| t.active() && t.travel.is_none() && !away(t) && t.star == star)
        .filter(|t| side.contains(&t.owner))
        .filter(|t| fought.map_or(true, |f| f.contains(&t.id.0)))
        .map(|t| t.id)
        .collect()
}

fn planet(state: &GameState, star: StarId, orbit: u8) -> Option<&Planet> {
    let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
    system.planets.iter().find(|p| p.orbit == orbit)
}

/// Where an attack is: the person, their side, and the planet.
struct Place<'a> {
    by: EmpireId,
    side: &'a [EmpireId],
    star: StarId,
    orbit: u8,
    /// The side's task forces in the battle; `None` for all there.
    fought: Option<&'a [u32]>,
    /// How many of the task forces that may land came with troops.
    carrying: usize,
    /// Whether the screen offers the landings.
    offered: bool,
    /// A third empire's blockade keeps the troops aboard ([`blockaded`]).
    shut: bool,
}

impl Place<'_> {
    fn planet<'s>(&self, state: &'s GameState) -> Option<&'s Planet> {
        planet(state, self.star, self.orbit)
    }

    /// The side's task forces there.
    fn all(&self, state: &GameState) -> Vec<TaskForceId> {
        task_forces(state, self.side, self.star, self.fought)
    }

    /// The task forces of `whose` there with troops aboard.
    fn carriers(&self, state: &GameState, whose: &[EmpireId]) -> Vec<TaskForceId> {
        let all = task_forces(state, whose, self.star, self.fought).into_iter();
        all.filter(|t| !state.fleets.task_forces[t.0 as usize].troops.is_empty())
            .collect()
    }

    /// Whose troops the two landing buttons land: the whole side's (original bug
    /// 107), or in version 1.3 the person's own.
    fn lands(&self, state: &GameState) -> &[EmpireId] {
        match state.landings_are_fair() {
            true => std::slice::from_ref(&self.by),
            false => self.side,
        }
    }

    /// How many of the carriers have a ship left and may land.
    fn landers(&self, state: &GameState) -> usize {
        if self.shut {
            return 0;
        }
        let all = self.carriers(state, self.lands(state)).into_iter();
        all.filter(|t| !state.fleets.task_forces[t.0 as usize].rings.is_empty())
            .count()
    }

    /// The strength of the troops aboard the person's task forces
    /// (`0x637660`).
    fn aboard(&self, state: &GameState) -> i64 {
        let Some(races) = state.races.as_deref() else {
            return 0;
        };
        let gear = ground::gear_of(&ground::equipment(state), self.by);
        let own = self.carriers(state, &[self.by]).into_iter();
        own.flat_map(|t| &state.fleets.task_forces[t.0 as usize].troops)
            .filter(|f| f.empire == self.by)
            .map(|f| crate::military_ai::force_strength(&races.ground, f, gear.as_ref()))
            .sum()
    }

    fn figures(&self, state: &GameState) -> Figures {
        let ships = self.all(state).into_iter().map(|t| {
            let rings = &state.fleets.task_forces[t.0 as usize].rings;
            let all = rings
                .core
                .iter()
                .chain(&rings.escorts)
                .chain(&rings.pickets);
            let ships = all.filter_map(|s| state.fleets.ships.get(s.0 as usize));
            ships.filter(|s| !s.gone).count()
        });
        let mut out = Figures {
            ships: ships.sum(),
            troops: self.aboard(state),
            carriers: self.carriers(state, self.lands(state)).len(),
            landers: self.landers(state),
            ..Figures::default()
        };
        let Some(p) = self.planet(state).filter(|p| p.owner.is_some()) else {
            return out;
        };
        out.buildings = buildings(p);
        let people = p
            .body
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a + r.population);
        out.population = people;
        if let Some(races) = state.races.as_deref() {
            let gear = ground::equipment(state);
            let own = p.troops.iter().filter(|f| Some(f.empire) == p.owner);
            out.defenders = own
                .map(|f| {
                    let gear = ground::gear_of(&gear, f.empire);
                    crate::military_ai::force_strength(&races.ground, f, gear.as_ref())
                })
                .sum();
        }
        out
    }

    /// Bombard with the whole side's ships at `level` (`0x43e2e0`,
    /// `0x637720`). `told` is the call's report flag.
    fn bombard(&self, state: &mut GameState, level: u8, told: bool, rng: &mut GameRng) {
        let strength = ground::bombard_strength(self.power(state), level);
        let at = (self.star, self.orbit);
        ground::hit_planet(state, self.by, at, strength, false, told, rng);
    }

    /// What the whole side's ships bombard with together, the system ships that
    /// were in the battle too.
    fn power(&self, state: &GameState) -> Fixed {
        let system = match state.past.system_ships_hold_fire {
            true => Fixed::ZERO,
            false => ground::system_ships_power(state, self.side, self.star),
        };
        let tfs = self.all(state).into_iter();
        tfs.map(|t| ground::bombard_power(state, &state.fleets.task_forces[t.0 as usize]))
            .fold(system, |a, p| a + p)
    }

    fn can_destroy(&self, state: &GameState) -> bool {
        let own = task_forces(state, &[self.by], self.star, self.fought);
        own.iter().any(|t| {
            let tf = &state.fleets.task_forces[t.0 as usize];
            crate::destroy::carries_destroyer(state, tf)
        })
    }

    /// Destroy the planet with the first task force that can; false when
    /// none does.
    fn destroy(&self, state: &mut GameState, rng: &mut GameRng) -> bool {
        let able = self.can_destroy(state);
        if able {
            let at = (self.star, self.orbit);
            ground::hit_planet(state, self.by, at, 0, true, true, rng);
        }
        able
    }

    /// The first `most` task forces of `whose` with troops land them.
    fn land(&self, state: &mut GameState, whose: &[EmpireId], most: usize) {
        for task_force in self.carriers(state, whose).into_iter().take(most) {
            let owner = state.fleets.task_forces[task_force.0 as usize].owner;
            let land = Command::LandTroops {
                task_force,
                star: self.star,
                orbit: self.orbit,
            };
            // It is there with troops aboard, so only an unowned planet
            // refuses them.
            let _ = state.apply(Issuer::Empire(owner), &land);
        }
    }

    /// The computer's step at a planet its side won (`0x637080`). It does not
    /// ask whether the ships with the troops are left (original bug 186); in
    /// version 1.3 troops are lost with their ships.
    ///
    /// * nothing at a planet with ships or bases of its own, or its own;
    /// * with no troops aboard and none of its or its allies' on the
    ///   planet, the first task force with a planet destroyer destroys it
    ///   (`0x6377e0`), or failing that it is bombarded at full strength;
    /// * if another empire's troops are fighting there, it is left alone;
    /// * if the planet has people and the winner's troops aboard and on the
    ///   planet are stronger than the owner's there, every task force with
    ///   troops lands them;
    /// * otherwise it is bombarded at level 1 and looked at again, up to
    ///   four times.
    fn auto(&self, state: &mut GameState, rng: &mut GameRng) {
        let Some(races) = state.races.clone() else {
            return;
        };
        let Some(owner) = self.planet(state).and_then(|p| p.owner) else {
            return;
        };
        let bases = state.fleets.ships.iter().any(|s| {
            let design = || state.design(s.owner, s.design);
            s.owner == owner
                && !s.gone
                && s.guards(self.star, self.orbit)
                && design().is_some_and(|d| d.kind == HullKind::Orbital)
        });
        // Bases the battle left standing keep the computer off, too (planet
        // slot 58).
        let armed = self.planet(state).is_some_and(defended);
        if bases || armed || owner == self.by {
            return;
        }
        if self.by == NEW_ORIONS {
            self.strike(state, owner, rng);
            return;
        }
        let gear = ground::equipment(state);
        for look in 0..=PRESSES {
            let Some(p) = self.planet(state) else {
                return;
            };
            let (held, other, theirs, alone) =
                crate::military_ai::troops_on(&races.ground, &state.diplomacy, p, self.by, &gear);
            // Troops that may not land count as none.
            let (carriers, aboard) = match self.shut {
                true => (0, 0),
                false => (self.carriers(state, &[self.by]).len(), self.aboard(state)),
            };
            if carriers == 0 && alone {
                // Only the first look gets here: nothing lands without
                // going back.
                if !self.destroy(state, rng) {
                    self.bombard(state, FULL_BOMBARDMENT, true, rng);
                }
                return;
            }
            if other.is_some_and(|o| o != self.by) {
                return;
            }
            let here = if other == Some(self.by) { theirs } else { 0 };
            let people = p.body.regions.iter().any(|r| r.population > Fixed::ZERO);
            if people && held < aboard + here {
                self.land(state, &[self.by], carriers);
                return;
            }
            if look < PRESSES {
                // Only the first is reported.
                self.bombard(state, 1, look == 0, rng);
            }
        }
    }

    /// The New Orions' step at a planet of `owner` they won (`0x637080` for
    /// empire 0). At the planet they were sent to the punishment is over
    /// (`tClearOrionSmackdownEvent`, `0x5a6e10`) and the task forces go home at
    /// once, whether the planet is still that empire's or not.
    fn strike(&self, state: &mut GameState, owner: EmpireId, rng: &mut GameRng) {
        let Some((bombards, there, against)) = self.strikes(state, owner) else {
            return;
        };
        if bombards {
            self.bombard(state, FULL_BOMBARDMENT, true, rng);
        }
        if !there {
            return;
        }
        if owner == against {
            // Theirs to give, so it is never refused.
            let end = Command::EndSmackdown { target: owner };
            let _ = state.apply(Issuer::Empire(self.by), &end);
        }
        for t in self.all(state) {
            state.break_up_task_force(t.0 as usize);
        }
    }

    /// Whether the New Orions bombard the planet of `owner`, whether it is the
    /// one they were sent to, and the empire they were sent against. It goes by
    /// the attack order of the first task force there: they bombard when at war
    /// with that empire, wherever the planet is, so a strike held up on its way
    /// does it there too; or at the very planet it was sent to.
    fn strikes(&self, state: &GameState, owner: EmpireId) -> Option<(bool, bool, EmpireId)> {
        let first = self.all(state).first()?.0 as usize;
        let tf = &state.fleets.task_forces[first];
        let duty = tf.duty.filter(|d| d.kind == duty::ATTACK)?;
        let against = duty.against?;
        let relation = state.diplomacy.relation(self.by, against);
        let at_war = relation.is_some_and(|r| r.stance == Stance::War);
        // One without a planet was sent to any of that empire's there.
        let its = |orbit| orbit == self.orbit;
        let there = duty.target == self.star && tf.strike_orbit.map_or(owner == against, its);
        Some((at_war || (there && owner == against), there, against))
    }

    fn act(&self, state: &mut GameState, act: Act, done: &[Step], rng: &mut GameRng) {
        let count = |a: Act| done.iter().filter(|s| s.act == a).count();
        let left = if count(Act::Unload) > 0 {
            0
        } else {
            PRESSES.saturating_sub(count(Act::Bombard))
        };
        match act {
            Act::Control => {}
            Act::Auto => self.auto(state, rng),
            Act::Bombard if left > 0 => self.bombard(state, 1, left == PRESSES, rng),
            Act::Unload if left > 0 => {
                self.bombard(state, left as u8, left == PRESSES, rng);
            }
            Act::Destroy => {
                self.destroy(state, rng);
            }
            Act::Land | Act::LandAll if !self.offered => {}
            // Whose troops they are is not asked, nor whether their ships
            // are left: an ally's land too, and those of a task force the
            // battle destroyed (original bugs 107 and 186). In version 1.3
            // only one's own land.
            Act::Land if count(Act::Land) < PRESSES => {
                let last = count(Act::Land) + 1 == PRESSES;
                let most = if last {
                    usize::MAX
                } else {
                    quota(self.carrying)
                };
                self.land(state, self.lands(state), most);
            }
            Act::LandAll => self.land(state, self.lands(state), usize::MAX),
            Act::Bombard | Act::Unload | Act::Land => {}
        }
    }
}

/// Who leads a side: its main empire, or when that is a computer the only
/// person on it (`0x475f10`).
fn leader(state: &GameState, side: &[EmpireId]) -> Option<EmpireId> {
    let person = |e: &&EmpireId| {
        let e = state.empire(**e);
        e.is_some_and(|e| e.controller == Controller::Human)
    };
    if let Some(&main) = side.first().filter(person) {
        return Some(main);
    }
    let mut people = side.iter().filter(person);
    let only = people.next().copied().filter(|_| people.next().is_none());
    only.or(side.first().copied())
}

/// A planet won by assault, for its winner to attack from orbit.
struct Won {
    by: EmpireId,
    side: Vec<EmpireId>,
    /// The side's task forces in the battle.
    fought: Vec<u32>,
    star: StarId,
    orbit: u8,
}

/// The planets won by assault this turn that the winner attacks from orbit
/// (`0x4758f0`): for each battle whose winner went in to assault a planet of
/// the other side, unless an empire of the winning side lost or drew a
/// battle at the star or has a planet there to attack already.
fn won(state: &GameState, battles: &[BattleRecord], schedule: &[Scheduled]) -> Vec<Won> {
    // The original asks only who did not win (`0x475ec0`), so a battle
    // called off counts against both sides (bug 108); not in version 1.3.
    let fought = state.only_battles_fought_count();
    let unfought = schedule.iter().filter(|s| {
        !fought
            && !battles
                .iter()
                .any(|b| b.star == s.star && b.empires == s.empires)
    });
    let mut busy: Vec<(StarId, EmpireId)> = unfought
        .flat_map(|s| s.sides.iter().flatten().map(|&e| (s.star, e)))
        .collect();
    for b in battles.iter().filter(|b| !(fought && b.called_off)) {
        for i in 0..2 {
            if b.winner != Some(b.empires[i]) {
                busy.extend(b.shares(i).iter().map(|a| (b.star, a.empire)));
            }
        }
    }
    let mut out = Vec::new();
    for b in battles {
        let Some(side) = b.winner.and_then(|w| b.side_of(w)) else {
            continue;
        };
        let found = schedule
            .iter()
            .find(|s| s.star == b.star && s.empires == b.empires);
        let Some(s) = found.filter(|s| s.missions[side] == ASSAULT) else {
            continue;
        };
        let (Came::Fought(Some(at)) | Came::Won(_, at)) = s.came else {
            continue;
        };
        let system = state.galaxy.systems.get(b.star.0 as usize);
        let Some(p) = system
            .and_then(|s| s.as_ref())
            .and_then(|s| s.planets.get(at))
            .filter(|p| p.owner.is_some_and(|o| s.sides[1 - side].contains(&o)))
        else {
            continue;
        };
        let ours = &s.sides[side];
        if ours.iter().any(|&e| busy.contains(&(b.star, e))) {
            continue;
        }
        busy.extend(ours.iter().map(|&e| (b.star, e)));
        let by = leader(state, ours);
        let apart = |e: EmpireId| e == NEW_ORIONS && state.past.strikes_at_target_only;
        if let Some(by) = by.filter(|&e| !apart(e)) {
            out.push(Won {
                by,
                side: ours.clone(),
                fought: s.forces[side].clone(),
                star: b.star,
                orbit: p.orbit,
            });
        }
    }
    out
}

/// Whether a third empire's blockade keeps the troops of `side`, led by `by`, from
/// a planet of `owner` it won (version 1.3, cthis, 2026-12-31). It is one that went
/// into a battle at the star to blockade the side or `owner` and still has ships
/// there, unless it is allied with `by` or the side beat it this turn. What came of
/// the battle it blockades in is not asked: computers' battles among themselves are
/// never called off.
fn blockaded(
    state: &GameState,
    (battles, schedule): (&[BattleRecord], &[Scheduled]),
    star: StarId,
    (by, side): (EmpireId, &[EmpireId]),
    owner: EmpireId,
) -> bool {
    if !state.only_battles_fought_count() {
        return false;
    }
    let beaten = |c: EmpireId| {
        battles.iter().filter(|b| b.star == star).any(|b| {
            let won = b.winner.and_then(|w| b.side_of(w));
            won.is_some_and(|w| {
                side.iter().any(|&e| b.side_of(e) == Some(w)) && b.side_of(c) == Some(1 - w)
            })
        })
    };
    let holds = |c: EmpireId| {
        !side.contains(&c)
            && !state.diplomacy.allied(by, c)
            && !beaten(c)
            && crate::battle::has_ships_left(state, star, c)
    };
    schedule.iter().filter(|s| s.star == star).any(|s| {
        (0..2).any(|i| {
            let mut against = s.sides[1 - i].iter();
            s.missions[i] == BLOCKADE
                && against.any(|e| *e == owner || side.contains(e))
                && s.sides[i].iter().any(|&c| holds(c))
        })
    })
}

/// The phase, after the turn's space battles: each planet won is attacked
/// as the person who won it ordered, or by the computer when they ordered
/// nothing or the winner is a computer empire.
pub fn phase(
    state: &mut GameState,
    battles: &[BattleRecord],
    schedule: &[Scheduled],
) -> Vec<Attack> {
    let orders = std::mem::take(&mut state.ground.attacks);
    let mut out = Vec::new();
    for won in won(state, battles, schedule) {
        let Won {
            by,
            side,
            fought,
            star,
            orbit,
        } = won;
        let Some(owner) = planet(state, star, orbit).and_then(|p| p.owner) else {
            continue;
        };
        let mut place = Place {
            by,
            side: &side,
            star,
            orbit,
            fought: (!state.past.idle_fleets_bombard).then_some(&fought[..]),
            carrying: 0,
            offered: false,
            shut: blockaded(state, (battles, schedule), star, (by, &side), owner),
        };
        place.carrying = place.carriers(state, place.lands(state)).len();
        place.offered =
            !place.shut && (state.past.troops_die_with_ships || place.landers(state) > 0);
        let mine = |o: &&Ordered| (o.by, o.star, o.orbit) == (by, star, orbit);
        let mut acts: Vec<Act> = orders.iter().filter(mine).map(|o| o.act).collect();
        if acts.is_empty() {
            acts.push(Act::Auto);
        }
        let person = state
            .empire(by)
            .is_some_and(|e| e.controller == Controller::Human);
        let before = place.figures(state);
        let destroyer = place.can_destroy(state);
        let power = place.power(state);
        // One stream for the planet, so that what is done at one changes
        // nothing at another, nor an order what was done before it.
        let key = (1 << 40) | (u64::from(star.0) << 8) | u64::from(orbit);
        let mut rng = state.rng(crate::state::streams::BOMBARD, key);
        let mut steps: Vec<Step> = Vec::new();
        for act in acts {
            place.act(state, act, &steps, &mut rng);
            let after = place.figures(state);
            steps.push(Step { act, after });
        }
        out.push(Attack {
            star,
            orbit,
            by,
            person,
            side,
            owner,
            destroyer,
            power,
            before,
            steps,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A task force that got away from the battle bombards and lands with the
    /// rest. Until network protocol 85 it had no part in either.
    #[test]
    fn task_forces_that_got_away_take_part() {
        use crate::fleet::{Rings, Ship, TaskForce};
        use crate::ground::{GroundForce, Trooper};
        use moo3_core::ShipId;
        let me = EmpireId(0);
        let star = StarId(5);
        let ship = |id: u32| Ship {
            id: ShipId(id),
            owner: me,
            design: 0,
            star,
            task_force: Some(TaskForceId(id)),
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        };
        let force = |id: u32, blocked: bool| TaskForce {
            id: TaskForceId(id),
            owner: me,
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star,
            rings: Rings {
                core: vec![ShipId(id)],
                ..Default::default()
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked,
            fresh: false,
            strike_orbit: None,
            landings: 0,
            troops: vec![GroundForce {
                empire: me,
                units: vec![Trooper::default(); 8],
                breaking: false,
                kind: 0,
                formed: None,
                fought: false,
                name: String::new(),
            }],
        };
        for (past, there) in [(false, 2), (true, 1)] {
            let mut s = GameState::new(1, &crate::GalaxyConfig::default());
            s.past.retreats_take_all = past;
            s.fleets.ships = vec![ship(0), ship(1)].into();
            s.fleets.task_forces = vec![force(0, false), force(1, true)].into();
            let place = Place {
                by: me,
                side: &[me],
                star,
                orbit: 1,
                fought: None,
                carrying: 0,
                offered: true,
                shut: false,
            };
            let f = place.figures(&s);
            assert_eq!((f.ships, f.carriers, f.landers), (there, there, there));
        }
        // An ally's troops land with one's own (bug 107), but not in version 1.3;
        // their ships bombard in both.
        let ally = EmpireId(1);
        for (edition, unfair, lands) in [
            (crate::Edition::Original, false, 2),
            (crate::Edition::V1_3, false, 1),
            (crate::Edition::V1_3, true, 2),
        ] {
            let mut s = GameState::new(1, &crate::GalaxyConfig::default());
            (s.edition, s.past.landings_unfair) = (edition, unfair);
            let mut theirs = ship(1);
            theirs.owner = ally;
            let mut its = force(1, false);
            (its.owner, its.troops[0].empire) = (ally, ally);
            s.fleets.ships = vec![ship(0), theirs].into();
            s.fleets.task_forces = vec![force(0, false), its].into();
            let place = Place {
                by: me,
                side: &[me, ally],
                star,
                orbit: 1,
                fought: None,
                carrying: 0,
                offered: true,
                shut: false,
            };
            let f = place.figures(&s);
            assert_eq!((f.ships, f.carriers, f.landers), (2, lands, lands));
            assert_eq!(place.lands(&s).len(), lands);
        }
    }

    /// The New Orions' strike bombards the planet of a battle it won on its way
    /// (Barnard on turn 59 of the original's long game, on the way to Ching)
    /// as long as they are at war with the empire it is for, and is over only
    /// at the planet it was sent to. Until network protocol 111 it bombarded
    /// at that star alone.
    #[test]
    fn a_strike_held_up_on_its_way_bombards_there() {
        use crate::fleet::{Duty, TaskForce};
        let setup = crate::empire::EmpireSetup {
            name: "E".into(),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let mut game = GameState::with_empires(1, &crate::GalaxyConfig::default(), &[setup]);
        let (them, other) = (game.empires[1].id, EmpireId(9));
        game.diplomacy.relations.push(crate::diplomacy::Relation {
            empires: (NEW_ORIONS, them),
            stance: Stance::War,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: Default::default(),
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        });
        let (on_the_way, target) = (StarId(34), StarId(37));
        let strikes = |stance, at, orbit, owner| {
            let mut s = game.clone();
            for r in &mut s.diplomacy.relations {
                r.stance = stance;
            }
            s.fleets.task_forces = vec![TaskForce {
                id: TaskForceId(0),
                owner: NEW_ORIONS,
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star: at,
                rings: Default::default(),
                travel: None,
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                scrapping: false,
                expedition: false,
                duty: Some(Duty {
                    kind: duty::ATTACK,
                    target,
                    against: Some(them),
                }),
                last_star: None,
                blocked: false,
                fresh: false,
                strike_orbit: Some(4),
                landings: 0,
                troops: Vec::new(),
            }]
            .into();
            let place = Place {
                by: NEW_ORIONS,
                side: &[NEW_ORIONS],
                star: at,
                orbit,
                fought: None,
                carrying: 0,
                offered: false,
                shut: false,
            };
            place.strikes(&s, owner)
        };
        let (war, peace) = (Stance::War, Stance::Neutral);
        // On the way: at war only, and the strike goes on.
        assert_eq!(strikes(war, on_the_way, 4, them), Some((true, false, them)));
        assert_eq!(
            strikes(peace, on_the_way, 4, them),
            Some((false, false, them))
        );
        // The planet it was sent to, and another beside it.
        assert_eq!(strikes(peace, target, 4, them), Some((true, true, them)));
        assert_eq!(strikes(peace, target, 5, them), Some((false, false, them)));
        // Someone else's by now: the strike is over all the same.
        assert_eq!(strikes(peace, target, 4, other), Some((false, true, them)));
        assert_eq!(strikes(war, target, 4, other), Some((true, true, them)));
    }

    #[test]
    fn a_quarter_of_the_task_forces_land_at_a_press() {
        let quotas = [1, 2, 3, 4, 5, 7, 8, 12].map(quota);
        assert_eq!(quotas, [1, 1, 1, 2, 2, 2, 3, 4]);
    }

    #[test]
    fn acts_keep_their_codes() {
        for (i, a) in Act::ALL.into_iter().enumerate() {
            assert_eq!(
                (usize::from(a.code()), Act::from_code(i as u8)),
                (i, Some(a))
            );
        }
        assert_eq!(Act::from_code(7), None);
    }
}
