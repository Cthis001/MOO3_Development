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
//! ([`Command::OrbitalAttack`](crate::Command::OrbitalAttack)). Computer
//! winners are not handled here: they still attack with their other orders
//! ([`crate::military_ai::land_or_bombard`]).

use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StarId, StateHasher, TaskForceId};

use crate::battle::BattleRecord;
use crate::battle_missions::{Came, Scheduled, ASSAULT};
use crate::fleet::HullKind;
use crate::ground::{self, FULL_BOMBARDMENT};
use crate::system::Planet;
use crate::{Command, Controller, GameState, Issuer};

/// One thing a person has done at a planet in the phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Buildings and economy areas standing (`0x43e140`).
    pub buildings: usize,
    /// The strength of the owner's troops on the planet.
    pub defenders: i64,
    /// Its people, rounded.
    pub population: i64,
}

/// An act carried out, and how things stood after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub act: Act,
    pub after: Figures,
}

/// A planet a person may attack from orbit this turn, for the turn's
/// report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attack {
    pub star: StarId,
    pub orbit: u8,
    /// The person, and every empire of their side of the battle.
    pub by: EmpireId,
    pub side: Vec<EmpireId>,
    pub owner: EmpireId,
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

/// Buildings the page counts (`0x43e140`): the planet's own, each region's,
/// and each economy area with those in it, for the two general areas.
pub fn buildings(planet: &Planet) -> usize {
    let of = |r: &crate::system::Region| {
        let areas = (0..2).filter(|&i| r.areas.0[i].is_some());
        r.buildings.len() + areas.map(|i| 1 + r.area_buildings[i].len()).sum::<usize>()
    };
    planet.buildings.len() + planet.body.regions.iter().map(of).sum::<usize>()
}

/// The task forces of `side` at `star` that did not get away.
fn task_forces(state: &GameState, side: &[EmpireId], star: StarId) -> Vec<TaskForceId> {
    let all = state.fleets.task_forces.iter();
    all.filter(|t| t.active() && t.travel.is_none() && !t.blocked && t.star == star)
        .filter(|t| side.contains(&t.owner))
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
    /// How many of the person's task forces came with troops.
    carrying: usize,
}

impl Place<'_> {
    fn planet<'s>(&self, state: &'s GameState) -> Option<&'s Planet> {
        planet(state, self.star, self.orbit)
    }

    /// The side's task forces there.
    fn all(&self, state: &GameState) -> Vec<TaskForceId> {
        task_forces(state, self.side, self.star)
    }

    /// The person's own there, with troops aboard.
    fn carriers(&self, state: &GameState) -> Vec<TaskForceId> {
        let own = task_forces(state, &[self.by], self.star).into_iter();
        own.filter(|t| !state.fleets.task_forces[t.0 as usize].troops.is_empty())
            .collect()
    }

    /// The strength of the troops aboard the person's task forces
    /// (`0x637660`).
    fn aboard(&self, state: &GameState) -> i64 {
        let Some(races) = state.races.as_deref() else {
            return 0;
        };
        let gear = ground::gear_of(&ground::equipment(state), self.by);
        let own = self.carriers(state).into_iter();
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
        out.population = people.round();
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
    /// `0x637720`).
    fn bombard(&self, state: &mut GameState, level: u8, rng: &mut GameRng) {
        let tfs = self.all(state).into_iter();
        let power = tfs
            .map(|t| ground::bombard_power(state, &state.fleets.task_forces[t.0 as usize]))
            .fold(Fixed::ZERO, |a, p| a + p);
        let strength = ground::bombard_strength(power, level);
        let at = (self.star, self.orbit);
        ground::hit_planet(state, self.by, at, strength, false, true, rng);
    }

    /// Destroy the planet with the first task force that can; false when
    /// none does.
    fn destroy(&self, state: &mut GameState, rng: &mut GameRng) -> bool {
        let able = task_forces(state, &[self.by], self.star).iter().any(|t| {
            let tf = &state.fleets.task_forces[t.0 as usize];
            crate::destroy::carries_destroyer(state, tf)
        });
        if able {
            let at = (self.star, self.orbit);
            ground::hit_planet(state, self.by, at, 0, true, true, rng);
        }
        able
    }

    /// The first `most` task forces with troops land them.
    fn land(&self, state: &mut GameState, most: usize) {
        for task_force in self.carriers(state).into_iter().take(most) {
            let land = Command::LandTroops {
                task_force,
                star: self.star,
                orbit: self.orbit,
            };
            // It is there with troops aboard, so only an unowned planet
            // refuses them.
            let _ = state.apply(Issuer::Empire(self.by), &land);
        }
    }

    /// The computer's step at a planet its side won (`0x637080`): see
    /// [`crate::military_ai::land_or_bombard`], which looks once a turn,
    /// where this one looks again after each bombardment at level 1.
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
                && s.star == self.star
                && design().is_some_and(|d| d.kind == HullKind::Orbital)
        });
        if bases || owner == self.by {
            return;
        }
        let gear = ground::equipment(state);
        for look in 0..=PRESSES {
            let Some(p) = self.planet(state) else {
                return;
            };
            let (held, other, theirs, alone) =
                crate::military_ai::troops_on(&races.ground, &state.diplomacy, p, self.by, &gear);
            let carriers = self.carriers(state).len();
            if carriers == 0 && alone {
                // Only the first look gets here: nothing lands without
                // going back.
                if !self.destroy(state, rng) {
                    self.bombard(state, FULL_BOMBARDMENT, rng);
                }
                return;
            }
            if other.is_some_and(|o| o != self.by) {
                return;
            }
            let here = if other == Some(self.by) { theirs } else { 0 };
            let people = p.body.regions.iter().any(|r| r.population > Fixed::ZERO);
            if people && held < self.aboard(state) + here {
                self.land(state, carriers);
                return;
            }
            if look < PRESSES {
                self.bombard(state, 1, rng);
            }
        }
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
            Act::Bombard if left > 0 => self.bombard(state, 1, rng),
            Act::Unload if left > 0 => self.bombard(state, left as u8, rng),
            Act::Destroy => {
                self.destroy(state, rng);
            }
            // `n x 0.25 + 0.5`, at least one.
            Act::Land if count(Act::Land) < PRESSES => {
                self.land(state, ((self.carrying + 2) / 4).max(1));
            }
            Act::LandAll => self.land(state, usize::MAX),
            Act::Bombard | Act::Unload | Act::Land => {}
        }
    }
}

/// The person who leads a side: its main empire, or when that is a
/// computer the only person on it (`0x475f10`).
fn leader(state: &GameState, side: &[EmpireId]) -> Option<EmpireId> {
    let person = |e: &&EmpireId| {
        let e = state.empire(**e);
        e.is_some_and(|e| e.controller == Controller::Human)
    };
    if let Some(&main) = side.first().filter(person) {
        return Some(main);
    }
    let mut people = side.iter().filter(person);
    people.next().copied().filter(|_| people.next().is_none())
}

/// The planets won by assault this turn that a person attacks from orbit
/// (`0x4758f0`): for each battle whose winner went in to assault a planet of
/// the other side, unless an empire of the winning side lost or drew a
/// battle at the star or has a planet there to attack already.
fn won(
    state: &GameState,
    battles: &[BattleRecord],
    schedule: &[Scheduled],
) -> Vec<(EmpireId, Vec<EmpireId>, StarId, u8)> {
    let mut busy: Vec<(StarId, EmpireId)> = Vec::new();
    for b in battles {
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
        if let Some(by) = leader(state, ours) {
            out.push((by, ours.clone(), b.star, p.orbit));
        }
    }
    out
}

/// The phase for the turn's people, after its space battles: each planet
/// won is attacked as they ordered, or by the computer when they ordered
/// nothing.
pub fn phase(
    state: &mut GameState,
    battles: &[BattleRecord],
    schedule: &[Scheduled],
) -> Vec<Attack> {
    let orders = std::mem::take(&mut state.ground.attacks);
    let mut out = Vec::new();
    for (by, side, star, orbit) in won(state, battles, schedule) {
        let Some(owner) = planet(state, star, orbit).and_then(|p| p.owner) else {
            continue;
        };
        let mut place = Place {
            by,
            side: &side,
            star,
            orbit,
            carrying: 0,
        };
        place.carrying = place.carriers(state).len();
        let mine = |o: &&Ordered| (o.by, o.star, o.orbit) == (by, star, orbit);
        let mut acts: Vec<Act> = orders.iter().filter(mine).map(|o| o.act).collect();
        if acts.is_empty() {
            acts.push(Act::Auto);
        }
        let before = place.figures(state);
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
            side,
            owner,
            before,
            steps,
        });
    }
    out
}
