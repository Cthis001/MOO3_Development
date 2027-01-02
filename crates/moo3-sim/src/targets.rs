//! The planets an empire wants a colony or an outpost on: the lists the
//! Planets tab's Send Colony Ship and Send Outpost Ship switch planets on
//! and off (the military's `+0x1dc` and `+0x1e8`; orders 66 and 68, 69 and
//! 71). See `docs/reverse-engineering/ai.md`, "Colony and outpost targets".
//!
//! Here is what the lists hold and how it changes; the military sends the
//! ships ([`crate::ai`]).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x624f50, 0x6252e0: Order 66, and what a new colony entry starts with.
// - 0x625980: Order 67, a colony entry's percent.
// - 0x6250b0, 0x625f40: Orders 68 and 71, off the lists.
// - 0x625e10, 0x6265b0: Order 69, and whether a new outpost entry is served.
// - 0x6260d0: Order 70, an outpost entry's state.
// - 0x625710, 0x6257e0: The share of a colony a task force or a ship brings.
// - 0x626980: Drops the planets that have an owner, or the empire's outpost.
// - 0x49bfa0: A task force gives its share back when its mission ends.

use moo3_core::{EmpireId, Fixed, StableHash, StarId, StateHasher};

use crate::fleet::{Design, TaskForce};
use crate::state::GameState;
use crate::system::Planet;

/// The percent at which a colony target wants no more ships.
pub const COVERED: u8 = 100;

/// The percent a colony target is meant to stop at, and in 1.3 does.
const MOST: i64 = 250;

/// A planet on one of the lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Target {
    pub star: StarId,
    pub orbit: u8,
    /// On the colony list, how much of a colony is there or on its way, in
    /// percent; below [`COVERED`] the military sends more. On the outpost
    /// list, 0 while a ship is wanted and 1 once one goes.
    pub sent: u8,
}

impl Target {
    pub(crate) fn at(&self) -> (StarId, u8) {
        (self.star, self.orbit)
    }
}

impl StableHash for Target {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.star);
        h.u8(self.orbit);
        h.u8(self.sent);
    }
}

/// Which of an empire's two lists, by the pods it wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Colony,
    Outpost,
}

impl List {
    /// How many of this list's pods a ship of the design carries.
    pub(crate) fn pods(self, d: &Design) -> i64 {
        match self {
            Self::Colony => d.colony_pods,
            Self::Outpost => d.outpost_pods,
        }
    }

    /// Whether the planet still wants a ship.
    pub(crate) fn wants(self, t: &Target) -> bool {
        match self {
            Self::Colony => t.sent < COVERED,
            Self::Outpost => t.sent == 0,
        }
    }
}

/// How a task force's landing leaves its planet on its owner's lists
/// (`0x49aef0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landed {
    pub owner: EmpireId,
    pub planet: (StarId, u8),
    /// The task force's mission row.
    pub mission: u8,
    /// Whether it is over. One that finds another empire's colony tries
    /// again.
    pub over: bool,
    /// The lists the planet leaves: colony, outposts.
    pub leaves: [bool; 2],
}

/// A fraction as the byte an entry keeps. Order 67 means to stop at 250
/// percent, but compares the fraction with 250 before it multiplies by 100,
/// so nothing stops a percent above 255 from wrapping (`0x625980`).
fn percent(fraction: Fixed) -> u8 {
    let kept = fraction.min(Fixed::from_int(MOST));
    (kept * Fixed::from_int(100)).round() as u8
}

impl GameState {
    fn planet_there(&self, (star, orbit): (StarId, u8)) -> Option<&Planet> {
        let system = self.galaxy.systems.get(star.0 as usize)?.as_ref()?;
        system.planets.iter().find(|p| p.orbit == orbit)
    }

    /// The colony and outpost pods aboard a task force.
    pub(crate) fn pods_aboard(&self, tf: &TaskForce) -> (i64, i64) {
        let Some(e) = self.empire(tf.owner) else {
            return (0, 0);
        };
        tf.rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
            .filter_map(|id| self.fleets.ships.get(id.0 as usize))
            .filter(|s| !s.gone)
            .filter_map(|s| e.designs.get(usize::from(s.design)))
            .fold((0, 0), |a, d| (a.0 + d.colony_pods, a.1 + d.outpost_pods))
    }

    /// What so many colony pods of `id`'s land on the planet, in units of
    /// people: the share of a colony they bring (`0x6257e0`).
    pub(crate) fn colony_share(&self, id: EmpireId, at: (StarId, u8), pods: i64) -> Fixed {
        let (Some(races), Some(fleet)) = (self.races.as_deref(), self.fleet_rules.as_deref())
        else {
            return Fixed::ZERO;
        };
        let (Some(e), Some(p)) = (self.empire(id), self.planet_there(at)) else {
            return Fixed::ZERO;
        };
        let class = races.race_for(id, e.race).map_or(7, |r| {
            crate::population::climate_class(&races.population, &p.body, r.habitability)
        });
        fleet.colonists.colony[class.min(7) as usize] * Fixed::from_int(pods)
    }

    /// Orders 66 and 69: put a planet at the end of a list. The original
    /// adds one that is there already again; its screens never ask for it.
    pub(crate) fn add_target(&mut self, id: EmpireId, list: List, at: (StarId, u8)) {
        let here = |e: &crate::Empire| {
            let list = match list {
                List::Colony => &e.colony_targets,
                List::Outpost => &e.outpost_targets,
            };
            list.iter().any(|t| t.at() == at)
        };
        if self.empire(id).map_or(true, here) {
            return;
        }
        // A task force that is gone has nothing more to give back.
        for i in self.lost_settlers(id) {
            if self.fleets.task_forces[i].colonize == Some(at) {
                self.fleets.task_forces[i].colonize = None;
            }
        }
        let sent = match list {
            List::Colony => self.colony_so_far(id, at),
            List::Outpost => u8::from(self.outpost_so_far(id, at)),
        };
        let Some(e) = self.empires.iter_mut().find(|e| e.id == id) else {
            return;
        };
        let (star, orbit) = at;
        e.targets_mut(list).push(Target { star, orbit, sent });
    }

    /// The colony pods and people of `id`'s own at or going to the planet,
    /// in percent (`0x6252e0`).
    fn colony_so_far(&self, id: EmpireId, at: (StarId, u8)) -> u8 {
        let regions = self.planet_there(at).into_iter();
        let regions = regions.flat_map(|p| &p.body.regions);
        let there = regions
            .filter(|r| r.holder == Some(id))
            .fold(Fixed::ZERO, |a, r| a + r.population);
        let ships = self.fleets.ships.iter();
        let ships = ships.filter(|s| s.owner == id && !s.gone);
        let local: i64 = ships
            .filter(|s| s.star == at.0 && s.settle == Some(at.1))
            .filter_map(|s| self.empire(id)?.designs.get(usize::from(s.design)))
            .map(|d| d.colony_pods)
            .sum();
        let going: i64 = self.going_to(id, at).map(|tf| self.pods_aboard(tf).0).sum();
        let all = there + self.colony_share(id, at, local + going);
        let all = (all * Fixed::from_int(100)).round();
        if self.counts_settlers() {
            return all.clamp(0, MOST) as u8;
        }
        // Not order 67's sum: no limit is even meant here.
        all as u8
    }

    /// Whether anyone's outpost is there, or a task force with outpost pods
    /// goes there (`0x6265b0`). The original makes its list of task forces
    /// for the first outpost target since the game was started or loaded
    /// and never again; the port looks at those there are.
    fn outpost_so_far(&self, id: EmpireId, at: (StarId, u8)) -> bool {
        self.planet_there(at)
            .is_some_and(|p| p.outpost_of().is_some())
            || self.going_to(id, at).any(|tf| self.pods_aboard(tf).1 > 0)
    }

    /// In a game of 1.3: what is there and on its way to a planet on `id`'s
    /// lists, counted anew. An outpost target only opens again by it, when
    /// no ship with outpost pods is to land there and nobody's outpost is
    /// there. See docs/plans/count-settlers-1.3.md.
    fn recount(&mut self, id: EmpireId, at: (StarId, u8)) {
        let colony = self.colony_so_far(id, at);
        let outpost = self.outpost_so_far(id, at)
            || self.fleets.ships.iter().any(|s| {
                let design = || self.empire(id)?.designs.get(usize::from(s.design));
                s.owner == id
                    && !s.gone
                    && (s.star, s.settle) == (at.0, Some(at.1))
                    && design().is_some_and(|d| d.outpost_pods > 0)
            });
        let Some(e) = self.empires.iter_mut().find(|e| e.id == id) else {
            return;
        };
        for t in e.colony_targets.iter_mut().filter(|t| t.at() == at) {
            t.sent = colony;
        }
        for t in e.outpost_targets.iter_mut().filter(|t| t.at() == at) {
            t.sent = t.sent.min(u8::from(outpost));
        }
    }

    fn going_to(&self, id: EmpireId, at: (StarId, u8)) -> impl Iterator<Item = &TaskForce> {
        let all = self.fleets.task_forces.iter();
        all.filter(move |t| t.owner == id && t.active() && t.colonize == Some(at))
    }

    /// The military has sent ships with these colony and outpost pods to a
    /// planet: order 67 adds their share to a colony entry that wants it,
    /// order 70 marks an outpost entry served. Whether either was.
    pub(crate) fn cover_target(
        &mut self,
        id: EmpireId,
        at: (StarId, u8),
        (colony, outpost): (i64, i64),
    ) -> bool {
        let share = self.colony_share(id, at, colony);
        // In 1.3 the ships are on their way already, or else cannot go.
        let counted = self.counts_settlers().then(|| self.colony_so_far(id, at));
        let Some(e) = self.empires.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        for (list, pods) in [(List::Colony, colony), (List::Outpost, outpost)] {
            let mut entries = e.targets_mut(list).iter_mut();
            let Some(t) = entries.find(|t| pods > 0 && t.at() == at && list.wants(t)) else {
                continue;
            };
            t.sent = match (list, counted) {
                (List::Colony, Some(all)) => all,
                (List::Colony, None) => {
                    percent(Fixed::from_int(i64::from(t.sent)).div_int(100) + share)
                }
                (List::Outpost, _) => 1,
            };
            return true;
        }
        false
    }

    /// A task force's mission to settle ends without a landing: lost,
    /// disbanded, driven off or sent elsewhere (`0x49bfa0`). What it had
    /// aboard is wanted again on its owner's lists. A colony task force
    /// leaves the outpost list alone, and the other way round. For a planet
    /// on neither list nothing changes, its order to settle included.
    ///
    /// Ships already lost are not aboard any more, so a colony task force
    /// that was destroyed gives nothing back and its planet stays covered:
    /// the original's fault (docs/original-bugs.md). In 1.3 the planet is
    /// counted anew.
    pub(crate) fn end_settling(&mut self, task_force: usize) {
        let Some(tf) = self.fleets.task_forces.get(task_force) else {
            return;
        };
        let (id, mission) = (tf.owner, tf.mission);
        let Some(at) = tf.colonize else { return };
        let listed = self.empire(id).is_some_and(|e| {
            let mut all = e.colony_targets.iter().chain(&e.outpost_targets);
            all.any(|t| t.at() == at)
        });
        if !listed {
            return;
        }
        let back = self.colony_share(id, at, self.pods_aboard(tf).0);
        let back = (back * Fixed::from_int(100)).round();
        self.fleets.task_forces[task_force].colonize = None;
        if self.counts_settlers() {
            self.recount(id, at);
            return;
        }
        let Some(e) = self.empires.iter_mut().find(|e| e.id == id) else {
            return;
        };
        if mission != crate::fleet::OUTPOST_TASK_FORCE {
            for t in e.colony_targets.iter_mut().filter(|t| t.at() == at) {
                t.sent = (i64::from(t.sent) - back).max(0) as u8;
            }
        }
        if mission != crate::fleet::COLONY_TASK_FORCE {
            for t in e.outpost_targets.iter_mut().filter(|t| t.at() == at) {
                t.sent = 0;
            }
        }
    }

    /// What a landing does to the lists. Nothing is left aboard to give
    /// back: a colony ship that could not land takes its planet off them.
    pub(crate) fn note_landing(&mut self, l: &Landed) {
        let Some(e) = self.empires.iter_mut().find(|e| e.id == l.owner) else {
            return;
        };
        if l.over && l.mission != crate::fleet::COLONY_TASK_FORCE {
            let mut all = e.outpost_targets.iter_mut();
            if let Some(t) = all.find(|t| t.at() == l.planet) {
                t.sent = 0;
            }
        }
        if l.leaves[0] {
            e.colony_targets.retain(|t| t.at() != l.planet);
        }
        if l.leaves[1] {
            e.outpost_targets.retain(|t| t.at() != l.planet);
        }
    }

    /// `id`'s task forces that were to settle somewhere and have no ship
    /// left, or are disbanded.
    fn lost_settlers(&self, id: EmpireId) -> Vec<usize> {
        let ship = |s: &moo3_core::ShipId| {
            let s = self.fleets.ships.get(s.0 as usize);
            s.is_some_and(|s| !s.gone)
        };
        let all = self.fleets.task_forces.iter().enumerate();
        all.filter(|(_, t)| t.owner == id && t.colonize.is_some())
            .filter(|(_, t)| {
                let mut rings = t.rings.core.iter();
                let mut rest = t.rings.escorts.iter().chain(&t.rings.pickets);
                t.disbanded || !(rings.any(ship) || rest.any(ship))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Before the turn's orders: task forces that were lost give their
    /// share back (each sector's turn, `0x49cb30`), then planets that have
    /// an owner leave both lists, and those with the empire's own outpost
    /// the outpost list (`0x626980`). The New Orions' military does not. In
    /// 1.3 every planet left on them is then counted anew.
    pub(crate) fn tidy_targets(&mut self) {
        for i in 0..self.empires.len() {
            let e = &self.empires[i];
            let id = e.id;
            let none = e.colony_targets.is_empty() && e.outpost_targets.is_empty();
            if none || !e.alive || id == crate::empire::NEW_ORIONS {
                continue;
            }
            for tf in self.lost_settlers(id) {
                self.end_settling(tf);
            }
            let e = &self.empires[i];
            let (mut colony, mut outpost) = (e.colony_targets.clone(), e.outpost_targets.clone());
            let open = |t: &Target| self.planet_there(t.at()).filter(|p| p.owner.is_none());
            colony.retain(|t| open(t).is_some());
            outpost.retain(|t| open(t).is_some_and(|p| p.outpost_of() != Some(id)));
            let e = &mut self.empires[i];
            (e.colony_targets, e.outpost_targets) = (colony, outpost);
            if self.counts_settlers() {
                let e = &self.empires[i];
                let all = e.colony_targets.iter().chain(&e.outpost_targets);
                for at in all.map(Target::at).collect::<Vec<_>>() {
                    self.recount(id, at);
                }
            }
        }
    }
}
