//! Planets breaking away from their empire (planet slot 140, `0x69d5b0`),
//! and the empires they found (`0x4adbf0`). See
//! `docs/reverse-engineering/breakaway.md`.
//!
//! A planet breaks away when every region with people is in revolt (the
//! planet's ownership check, slot 360, from the star's end-of-turn step)
//! and when its empire goes bankrupt (empire slot 284, from the end of
//! the turn). It joins an empire of its people that has a planet in
//! the same system, or else in a system one star lane away; failing that
//! it founds an empire of its own, a computer empire that starts with
//! what its old empire knew. Two empires that start with one race are two
//! peoples ([`crate::homeworld::Peoples`]).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x675c00: Empire slot 341: makes a planet the capital and moves the seat of government.
// - 0x6761d0: Empire slot 90: takes a planet (breakaway, Guardian).
// - 0x675e50: Breaks up each planet of a bankrupt empire.
// - 0x559a50: A new empire's copy of the old one's technologies.

use moo3_core::{EmpireId, StarId};

use crate::empire::{Controller, Empire, MAX_EMPIRES, NEW_ORIONS};
use crate::state::GameState;

/// Why a planet left its owner (`0x6a2c40`'s first argument, also kept as
/// the empire's `+0x88` when it was the capital).
pub mod reason {
    /// Taken in ground combat (the old owner records a war loss), or
    /// handed over.
    pub const CONQUERED: u8 = 0;
    /// Every region with people revolted.
    pub const REVOLT: u8 = 1;
    /// Its people died out.
    pub const DEPOPULATED: u8 = 2;
    /// Its empire went bankrupt.
    pub const BANKRUPT: u8 = 3;
}

/// A planet that leaves its owner stops being anyone's migration target
/// (`0x6a2c40`), unless its people died out.
pub(crate) fn leave_targets(planet: &mut crate::system::Planet, why: u8) {
    if why != reason::DEPOPULATED {
        planet.migration_targets = 0;
    }
}

/// The empire a planet at `star` leaving `owner` joins (`0x69d5b0`): the
/// first other empire alive whose people are those most of the planet is
/// (slot 170, `0x6958a0`), whoever owned it, with a planet in the same
/// system; failing that, the first in a system one star lane away, lanes
/// in the galaxy's order. Within a system, planets go by orbit (the
/// original goes by its list of who is present, in the order they came).
pub fn heir(state: &GameState, star: StarId, orbit: u8, owner: EmpireId) -> Option<EmpireId> {
    let old = state.empire(owner)?;
    let who = state.lives_there(star, orbit);
    let fits = |id: EmpireId| {
        let other = state.empire(id).filter(|e| e.alive && id != owner);
        other.is_some_and(|e| match state.races.as_ref() {
            Some(r) if !r.peoples.by_table() => who.is_some() && state.own_people(id) == who,
            _ => e.race == old.race,
        })
    };
    let present = |s: StarId| -> Option<EmpireId> {
        state
            .galaxy
            .systems
            .get(s.0 as usize)?
            .as_ref()?
            .planets
            .iter()
            .filter_map(|p| p.owner)
            .find(|&o| fits(o))
    };
    if let Some(e) = present(star) {
        return Some(e);
    }
    state
        .galaxy
        .lanes
        .iter()
        .filter_map(|l| {
            if l.from == star {
                Some(l.to)
            } else if l.to == star {
                Some(l.from)
            } else {
                None
            }
        })
        .find_map(present)
}

impl GameState {
    /// The planet at `star`, `orbit` leaves its owner for `why` (one of
    /// [`reason`]): it goes to the [`heir`], or founds an empire
    /// ([`GameState::found_empire`]); with all 32 slots taken it is left
    /// with no owner. Returns its new owner.
    ///
    /// Leaving (`0x6a2c40`) empties its build queues, the places of the
    /// areas in them open again, its orbitals are gone, and the
    /// ground forces there break up but the heir's; a capital that leaves is no
    /// longer its empire's capital. `why` is kept for the
    /// reports the port does not make yet (only a conquest, which goes
    /// through ground combat, records a war loss).
    pub fn break_away(&mut self, star: StarId, orbit: u8, why: u8) -> Option<EmpireId> {
        let owner = self.planet_mut(star, orbit)?.owner?;
        let heir = heir(self, star, orbit, owner);
        self.leave(star, orbit, owner, why, heir);
        let to = match heir {
            Some(h) => Some(h),
            None => self.found_empire(owner, star, orbit),
        };
        if let Some(to) = to {
            self.take(star, orbit, to);
            self.presence.gain(star, to, false);
        }
        to
    }

    /// The planet leaves `owner` for `heir`, if one is named (`0x6a2c40`):
    /// the forces there break up, and an owner losing its capital, its
    /// last planet, is destroyed by the heir (empire slot 86).
    fn leave(&mut self, star: StarId, orbit: u8, owner: EmpireId, why: u8, heir: Option<EmpireId>) {
        self.break_up_forces(star, orbit, heir);
        if let Some(h) = heir {
            let last_capital = self.empire(owner).is_some_and(|e| {
                e.home == Some(star) && e.capital == Some(orbit) && self.planets_of(owner).len() < 2
            });
            if last_capital {
                self.capital_taken(owner, h);
            }
        }
        self.presence.lose(star, owner);
        let own = self.own_people(owner);
        let seats_go = !self.past.before_lost_seats;
        let opens = !self.past.lost_queue_keeps_places;
        if !self.past.before_lost_orbitals {
            lose_orbitals(&mut self.fleets, owner, star, orbit);
        }
        if let Some(p) = self.planet_mut(star, orbit) {
            if seats_go {
                // Not those on regions another empire holds (`0x6a2eb0`).
                let mine = |r: &&mut crate::system::Region| r.holder.map_or(true, |h| h == owner);
                let regions = p.body.regions.iter_mut();
                regions
                    .filter(mine)
                    .for_each(crate::planet_buildings::lose_seats);
            }
            empty_queues(p, opens);
            p.owner = None;
            crate::migration::rename(&mut p.body.regions, own, None);
            leave_targets(p, why);
        }
        if let Some(e) = self.empire_mut_by_id(owner) {
            if e.home == Some(star) && e.capital == Some(orbit) {
                e.capital = None;
                e.capital_lost = why;
            }
        }
    }

    /// The ground forces on a planet leaving its owner break up, whatever
    /// the reason, all but its heir's (in `0x6a2c40`): first listed first,
    /// each into its own empire's pool, which is told
    /// ([`crate::ground::disband_force`]).
    fn break_up_forces(&mut self, star: StarId, orbit: u8, heir: Option<EmpireId>) {
        let Some(planet) = self.planet_mut(star, orbit) else {
            return;
        };
        let (kept, broken): (Vec<_>, Vec<_>) = std::mem::take(&mut planet.troops)
            .into_iter()
            .partition(|f| Some(f.empire) == heir);
        planet.troops = kept;
        for force in broken {
            if let Some(e) = self.empires.iter_mut().find(|e| e.id == force.empire) {
                crate::ground::disband_force(&mut e.troop_pool, force, &mut self.reports);
            }
        }
    }

    /// `to` takes a planet nobody owns: it sees it in full and explores
    /// the system (empire slot 90, planet slot 169). Every region that was not
    /// its own comes to it at Unrest2, a content one and one in revolt alike
    /// (planet slot 138, `0x693c90`, through the regions' `0x6bca90`).
    fn take(&mut self, star: StarId, orbit: u8, to: EmpireId) {
        let own = self.own_people(to);
        let settles = !self.past.unrest_before_work;
        if let Some(p) = self.planet_mut(star, orbit) {
            p.owner = Some(to);
            for r in p.body.regions.iter_mut().filter(|_| settles) {
                if r.holder != Some(to) || r.unrest_state == crate::government::SUBJUGATED {
                    r.unrest_state = crate::ground::RETAKEN;
                }
            }
            crate::migration::rename(&mut p.body.regions, None, own);
            for e in crate::fog::raise(p, to, crate::fog::Scan::Full, star) {
                self.fog.found.push((to, e));
            }
        }
        self.fog.explore(&mut self.galaxy, to, star);
        self.pay_discoveries();
    }

    /// `from` hands a planet to `to` (planet slot 139, `0x69d840`), as a
    /// gift or in an exchange. Nothing happens when it no longer owns it.
    /// Forced labourers there are let go, and every ground force there
    /// breaks up, the taker's too: a gift names no heir. (The original
    /// also asks that every region be one of the two empires'; in the port
    /// an owned planet's regions are all its owner's.)
    pub fn hand_over(&mut self, star: StarId, orbit: u8, from: EmpireId, to: EmpireId) -> bool {
        let alive = self.empire(to).is_some_and(|e| e.alive);
        let owner = self.planet_mut(star, orbit).and_then(|p| p.owner);
        if from == to || !alive || owner != Some(from) {
            return false;
        }
        self.leave(star, orbit, from, reason::CONQUERED, None);
        if let Some(p) = self.planet_mut(star, orbit) {
            p.labourers.clear();
            for r in &mut p.body.regions {
                r.labourers = Default::default();
            }
        }
        self.take(star, orbit, to);
        self.presence.gain(star, to, true);
        self.note_given(star, orbit, from, to);
        true
    }

    /// A computer empire founded by the planet at `star`, `orbit` leaving
    /// `parent` (`0x4adbf0`), in the next slot or, with all 32 used, the
    /// lowest that a dead empire left ([`GameState::free_slot`]); `None`
    /// when there is none.
    ///
    /// It is of the parent's race (the planet's people are), with a
    /// government drawn as at the start of a game and a name grown from
    /// the race's names ([`crate::names::NameRules::empire`]). It starts
    /// knowing what the parent knows (`0x559b70`; in a game of version 1.3 with
    /// what that gives an empire, [`GameState::breakaways_have_effects`]), with the parent's ship
    /// designs (slot 340), having explored every system the parent has
    /// (`0x403f80`) and holding every artifact the parent holds (`0x464fc0`;
    /// not when the parent is the New Orions). The planet is its capital
    /// (slot 341).
    pub fn found_empire(&mut self, parent: EmpireId, star: StarId, orbit: u8) -> Option<EmpireId> {
        let p = self.empire(parent)?.clone();
        let (kin, race) = self.founders(&p, star, orbit);
        let id = if self.empires.len() < MAX_EMPIRES {
            EmpireId(self.empires.len() as u32)
        } else {
            let id = self.free_slot()?;
            self.clear_slot(id);
            id
        };
        let mut rng = self.rng(crate::state::streams::BREAKAWAY, u64::from(id.0));
        let mut e = Empire::new(id, String::new(), Controller::Ai, race, Some(star));
        e.capital = Some(orbit);
        // Known before the rules are asked for its race.
        e.kin = kin.unwrap_or(id);
        if let Some(rules) = &mut self.races {
            let kin = &mut std::sync::Arc::make_mut(rules).peoples.kin;
            kin.retain(|k| k.0 != id);
            kin.extend((e.kin != id).then_some((id, e.kin)));
        }
        // Its player record draws a flag and a colour (`0x6b3980`,
        // `0x6b39e0`), as a computer player's at the start of a game.
        let others = || self.empires.iter().filter(|o| o.id != id);
        let flags: Vec<u8> = others().map(|o| o.flag).collect();
        let colours: Vec<u8> = others().map(|o| o.colour).collect();
        e.flag = crate::empire::draw_flag(&flags, &mut rng.clone());
        e.colour = crate::empire::draw_colour(&colours, &mut rng.clone());
        e.press = crate::empire::START_PRESS;
        if let Some(rules) = self.races.clone() {
            if let Some(info) = rules.race_for(e.id, e.race) {
                e.name = rules
                    .names
                    .empire(info.race.species, info.race.race, &mut rng);
                e.government = crate::government::starting_government(
                    &rules.government,
                    info.race.species,
                    info.series,
                    &mut rng,
                );
                e.taxes = crate::government::TaxRates::new(&rules.government, e.government);
                e.oppression = crate::government::expected_oppression(
                    &rules.government,
                    info.race.species,
                    e.government,
                );
                e.slave_oppression = crate::government::slave_oppression(
                    &rules.government,
                    info.race.species,
                    e.government,
                );
            }
        }
        e.tech = p.tech.clone();
        // The original copies the records (`0x4af090`, `0x4af3a0`) but not
        // the effects finishing a technology gives (`0x55ec90`), so the
        // new empire never has them (original bug 130). In 1.3 it has.
        e.tech.effects = Default::default();
        // Nor the record of its ground equipment, nor do the New Orions' five
        // Antaran technologies stay known: their projects do, with their points.
        e.tech.own_gear = None;
        if let Some(rules) = self.races.as_ref().filter(|_| self.breakaways_start_bare()) {
            if parent == NEW_ORIONS {
                let apps = e.tech.apps.iter_mut().zip(&rules.research.applications);
                apps.filter(|(_, rule)| rule.antaran_x)
                    .filter_map(|(app, _)| app.project.as_mut())
                    .for_each(|p| p.state = crate::projects::state::NONE);
            }
            e.tech.set_gear(&rules.research, Default::default());
        }
        if let Some(rules) = self
            .races
            .as_ref()
            .filter(|_| self.breakaways_have_effects())
        {
            // The New Orions' five Antaran technologies stay with them: the
            // original sets each to 0, not known (`0x55d3c0`).
            if parent == NEW_ORIONS {
                let apps = e.tech.apps.iter_mut().zip(&rules.research.applications);
                apps.filter(|(_, rule)| rule.antaran_x)
                    .for_each(|(app, _)| app.project = None);
            }
            e.tech.effects = crate::projects::effects_of_known(&rules.research, &e.tech);
        }
        e.designs = p.designs.clone();
        match self.empires.get_mut(id.0 as usize) {
            Some(slot) => *slot = e,
            None => self.empires.push(e),
        }
        let explored: Vec<StarId> = (0..self.galaxy.stars.len())
            .map(|s| StarId(s as u32))
            .filter(|&s| self.fog.is_explored(parent, s))
            .collect();
        for s in explored {
            self.fog.explore(&mut self.galaxy, id, s);
        }
        self.pay_discoveries();
        if parent != NEW_ORIONS {
            for list in &mut self.antarans.holders {
                if list.contains(&parent) && !list.contains(&id) {
                    list.push(id);
                }
            }
        }
        Some(id)
    }

    /// The lowest slot from 1 whose empire is dead (`0x4adbf0`; the
    /// original empties a slot as its empire dies, `0x4ae1b0`). Not one
    /// whose empire still owns a planet, as one that resigned may, nor a
    /// person's: their game goes by its number.
    fn free_slot(&self) -> Option<EmpireId> {
        let died = |id| self.victory.deaths.iter().any(|d| d.empire == id);
        self.empires
            .iter()
            .skip(1)
            .filter(|e| !e.alive && e.controller == Controller::Ai && died(e.id))
            .map(|e| e.id)
            .find(|&id| self.planets_of(id).is_empty())
    }

    /// Empties a dead empire's slot for another: its history goes to
    /// [`crate::events::Events::fallen`], and nothing names it any more,
    /// as the original's `0x4ae1b0` leaves it (its relations, `0x5c0670`,
    /// its seat, `0x5c0ed0`, its artifacts, `0x464c70`, and the empire
    /// itself with its ships, leaders and spies).
    fn clear_slot(&mut self, id: EmpireId) {
        let slot = id.0 as usize;
        let deaths = &mut self.victory.deaths;
        let death = deaths.iter().rposition(|d| d.empire == id);
        let death = death.map(|i| deaths.remove(i));
        if let Some(e) = self.empires.get(slot) {
            let from = self.events.since(id);
            self.events.fallen.push(crate::events::Fallen {
                empire: id,
                name: e.name.clone(),
                race: e.race,
                flag: e.flag,
                colour: e.colour,
                death,
                from,
                until: self.events.history.len(),
            });
        }
        self.events.active.retain(|e| e.empire != id);
        if slot < crate::events::SLOTS {
            self.events.power[slot] = moo3_core::Fixed::ZERO;
            self.events.ranks[slot] = 1;
        }
        self.diplomacy.forget(id);
        self.senate.forget(id);
        self.spies.forget(id);
        self.fog.forget(id);
        self.hired.forget(id);
        self.antarans.expeditions.retain(|x| x.empire != id);
        for list in &mut self.antarans.holders {
            list.retain(|&h| h != id);
        }
        for s in self.fleets.ships.iter_mut().filter(|s| s.owner == id) {
            s.gone = true;
            s.task_force = None;
        }
        for t in self.fleets.task_forces.iter_mut().filter(|t| t.owner == id) {
            t.rings = Default::default();
            t.travel = None;
            t.route.clear();
            t.colonize = None;
            t.disbanded = true;
        }
        let bit = !(1u32 << id.0);
        for s in self.galaxy.systems.iter_mut().flatten() {
            s.blockaded.retain(|&b| b != id);
            s.old_claims.retain(|c| c.empire != id);
            for p in &mut s.planets {
                p.migration_targets &= bit;
                for r in &mut p.body.regions {
                    if r.holder == Some(id) {
                        r.holder = None;
                    }
                }
            }
        }
        for e in &mut self.empires {
            if e.fight == Some(id) {
                e.fight = None;
            }
            if e.smackdown == Some(id) {
                e.smackdown = None;
            }
        }
    }

    /// The people most of a planet is, its owner's own among them.
    fn lives_there(&self, star: StarId, orbit: u8) -> Option<crate::system::People> {
        let system = self.galaxy.systems.get(star.0 as usize)?.as_ref()?;
        let planet = system.planets.iter().find(|p| p.orbit == orbit)?;
        let own = planet.owner.and_then(|o| self.own_people(o));
        crate::migration::main_people(&planet.body.regions, own)
    }

    /// Whose people an empire founded on a planet of `parent`'s is, and its
    /// race: those most of the planet is (`0x4adbf0`), or the parent's own
    /// where natives or nobody lives there.
    fn founders(&self, parent: &Empire, star: StarId, orbit: u8) -> (Option<EmpireId>, u8) {
        let Some(peoples) = self.races.as_ref().map(|r| &r.peoples) else {
            return (Some(parent.kin), parent.race);
        };
        if peoples.by_table() {
            return (None, parent.race);
        }
        let who = self.lives_there(star, orbit);
        match who.and_then(|w| peoples.started(w.race)) {
            Some((kin, race)) => (Some(kin), race),
            None => (Some(parent.kin), parent.race),
        }
    }

    /// Tells the race rules whose people each empire's are
    /// ([`Empire::kin`]) and how peoples are numbered.
    pub fn name_peoples(&mut self) {
        let Some(races) = &mut self.races else {
            return;
        };
        let mut peoples = races.peoples.clone();
        peoples.by_table = self.peoples_by_race;
        peoples.follow(&self.empires);
        if races.peoples != peoples {
            std::sync::Arc::make_mut(races).peoples = peoples;
        }
    }

    /// Goes over to naming peoples by the race table, or back to each
    /// empire's own number. The way back cannot tell the peoples of one race
    /// apart: they count as the first such empire's, and an empire that broke
    /// away meanwhile as its race's first.
    pub(crate) fn rename_peoples(&mut self, by_race: bool) {
        if self.peoples_by_race == by_race {
            return;
        }
        let Some(old) = self.races.clone() else {
            self.peoples_by_race = by_race;
            return;
        };
        let owners: Vec<_> = self.empires.iter().map(|e| self.own_people(e.id)).collect();
        self.peoples_by_race = by_race;
        let starters = &old.peoples.starters;
        for e in &mut self.empires {
            let started = starters.iter().any(|s| s.0 == e.id);
            let first = starters.iter().find(|s| s.1 == e.race);
            e.kin = match first {
                Some(s) if !by_race && !started => s.0,
                _ => e.id,
            };
        }
        self.name_peoples();
        let now: Vec<_> = self.empires.iter().map(|e| self.own_people(e.id)).collect();
        let other = |who: crate::system::People| {
            if by_race {
                return old.by_table(who);
            }
            let same = owners.iter().position(|o| *o == Some(who));
            same.and_then(|i| now[i]).unwrap_or(who)
        };
        for p in self.galaxy.systems.iter_mut().flatten() {
            for p in &mut p.planets {
                let own = p.owner.and_then(|o| now.get(o.0 as usize).copied()?);
                for r in &mut p.body.regions {
                    r.people = r.people.map(other).filter(|&w| Some(w) != own);
                }
            }
        }
        for s in &mut self.fleets.ships {
            let own = now.get(s.owner.0 as usize).copied().flatten();
            s.people = s.people.map(other).filter(|&w| Some(w) != own);
        }
    }

    /// An empire's own people.
    fn own_people(&self, id: EmpireId) -> Option<crate::system::People> {
        let race = self.empire(id)?.race;
        let info = self.races.as_ref()?.race_for(id, race)?;
        Some(crate::migration::people_of(&info))
    }

    pub(crate) fn planet_mut(
        &mut self,
        star: StarId,
        orbit: u8,
    ) -> Option<&mut crate::system::Planet> {
        self.galaxy
            .systems
            .get_mut(star.0 as usize)?
            .as_mut()?
            .planets
            .iter_mut()
            .find(|p| p.orbit == orbit)
    }

    fn empire_mut_by_id(&mut self, id: EmpireId) -> Option<&mut Empire> {
        self.empires.get_mut(id.0 as usize).filter(|e| e.id == id)
    }

    /// The planet at `star`, `orbit` is left with no owner for `why`
    /// (`0x6a2c40` with no new owner): its build queues empty, the ground
    /// forces there break up, and a capital is no longer its empire's
    /// capital. Its people stay.
    pub fn abandon(&mut self, star: StarId, orbit: u8, why: u8) {
        self.lose(star, orbit, why, None);
    }

    /// [`GameState::abandon`] with an heir named (`0x6a2c40`), who does
    /// not get the planet here: the empire that destroys it.
    pub(crate) fn lose(&mut self, star: StarId, orbit: u8, why: u8, heir: Option<EmpireId>) {
        let Some(owner) = self.planet_mut(star, orbit).and_then(|p| p.owner) else {
            return;
        };
        self.leave(star, orbit, owner, why, heir);
        if let Some(p) = self.planet_mut(star, orbit) {
            // Its regions with people stay their empire's (`0x69c8b0`).
            for r in &mut p.body.regions {
                r.holder = (r.population > moo3_core::Fixed::ZERO).then_some(owner);
            }
        }
    }

    /// `by` holds every region of a planet of another empire's and gets it, at
    /// the ownership check (`0x69c8b0`). The old owner loses it as any other
    /// (`0x6a2c40`), with a war loss: the planet, and its value to it. The New
    /// Orions mean to punish whoever takes one of theirs (`0x638610`).
    fn conquer(&mut self, star: StarId, orbit: u8, by: EmpireId) {
        let system = self.galaxy.systems.get(star.0 as usize);
        let planet = system
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit));
        let Some((planet, owner)) = planet.and_then(|p| Some((p, p.owner?))) else {
            return;
        };
        let value = crate::planet_value::Valuer::new(self).kept(star.0 as usize, planet);
        if owner == NEW_ORIONS {
            self.mark_for_smackdown(by);
        }
        self.leave(star, orbit, owner, reason::CONQUERED, Some(by));
        self.diplomacy.record_loss(owner, by, |l| {
            let value = i32::try_from(value).unwrap_or(i32::MAX);
            l.planet_value = l.planet_value.saturating_add(value.max(0));
            l.planets += 1;
        });
        self.take(star, orbit, by);
        self.presence.gain(star, by, false);
        if let Some(p) = self.planet_mut(star, orbit) {
            p.standing.just_fallen = true;
        }
    }

    /// The planets' ownership check (planet slot 360, `0x69c8b0`, from
    /// each star's end-of-turn step, stars in order and their planets by
    /// orbit). One another empire has won every region of is its conqueror's
    /// from here on ([`conqueror`]). Nothing more is asked of a planet whose
    /// first region an invader holds ([`invaded`]), but in version 1.3
    /// ([`GameState::planets_recover`]). An owned planet whose people number less than a third
    /// ([`few_people`]) is lost to no one ([`reason::DEPOPULATED`]);
    /// otherwise one with people whose every region with people is in
    /// revolt breaks away ([`reason::REVOLT`]). A planet nobody owns goes
    /// to the empire with the most people there
    /// ([`crate::migration::claimant`]). The Guardian's planets,
    /// which have no people, are kept: saved games show them held through
    /// the turns (the check's first condition, planet `+4`, is presumably
    /// unset for them).
    pub(crate) fn revolts(&mut self) {
        let mut leaving = Vec::new();
        let mut emptied = Vec::new();
        let mut settled = Vec::new();
        let mut conquered = Vec::new();
        let recover = self.planets_recover();
        for (s, system) in self.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|s| &s.planets) {
                if invaded(p) && !self.past.conquests_in_battle {
                    let by = conqueror(p);
                    conquered.extend(by.map(|by| (StarId(s as u32), p.orbit, by)));
                    if by.is_some() || !recover {
                        continue;
                    }
                }
                if p.owner == Some(crate::guardian::GUARDIAN) {
                    continue;
                }
                if p.owner.is_none() {
                    if let Some(e) = crate::migration::claimant(&p.body.regions) {
                        settled.push((StarId(s as u32), p.orbit, e));
                    }
                    continue;
                }
                // One that fell this turn only changes hands here; its
                // people and revolts are looked at from the next turn on.
                if self.ground.fallen.contains(&(StarId(s as u32), p.orbit)) {
                    continue;
                }
                if few_people(p) {
                    // Struck this very turn, it counts as taken.
                    let why = if p.standing.struck == crate::classes::STRUCK {
                        reason::CONQUERED
                    } else {
                        reason::DEPOPULATED
                    };
                    emptied.push((StarId(s as u32), p.orbit, why));
                    continue;
                }
                let mut people = p
                    .body
                    .regions
                    .iter()
                    .filter(|r| r.population > moo3_core::Fixed::ZERO)
                    .peekable();
                if people.peek().is_some()
                    && people.all(|r| r.unrest_state == crate::government::REVOLT)
                {
                    leaving.push((StarId(s as u32), p.orbit));
                }
            }
        }
        for (star, orbit, by) in conquered {
            self.conquer(star, orbit, by);
        }
        for (star, orbit, e) in settled {
            let own = self.own_people(e);
            let system = self.galaxy.systems.get_mut(star.0 as usize);
            let system = system.filter(|_| !self.past.before_old_claims && !recover);
            if let Some(system) = system.and_then(Option::as_mut) {
                system.settle_claims(orbit, e);
            }
            if let Some(p) = self.planet_mut(star, orbit) {
                p.owner = Some(e);
                crate::migration::rename(&mut p.body.regions, None, own);
                p.keep_target_of(e);
            }
            self.presence.gain(star, e, true);
        }
        for (star, orbit, why) in emptied {
            // Its owner is told (`LostPlanetPopDown`) first, unless it was
            // struck this turn.
            let owner = self.planet_mut(star, orbit).and_then(|p| p.owner);
            if let Some(owner) = owner.filter(|_| why == reason::DEPOPULATED) {
                self.reports.push(
                    crate::reports::Report::new(owner, crate::reports::kind::LOST_PLANET_POP_DOWN)
                        .value1(crate::reports::Value::Planet { star, orbit }),
                );
            }
            // Here the seats go from every region, whoever holds it.
            if !self.past.before_lost_seats {
                if let Some(p) = self.planet_mut(star, orbit) {
                    let regions = p.body.regions.iter_mut();
                    regions.for_each(crate::planet_buildings::lose_seats);
                }
            }
            self.abandon(star, orbit, why);
        }
        for (star, orbit) in leaving {
            // Its owner is told (`RevoltPlanetLeft`, `0x6aeca0`) first.
            if let Some(owner) = self.planet_mut(star, orbit).and_then(|p| p.owner) {
                self.reports.push(
                    crate::reports::Report::new(owner, crate::reports::kind::REVOLT_PLANET_LEFT)
                        .value1(crate::reports::Value::Planet { star, orbit }),
                );
            }
            // The check notes the turn and clears the marks as if settled anew
            // (`0x69d565`), just before the planet goes. A planet given away or
            // lost by a bankrupt empire keeps both.
            if !self.past.gifts_count_as_conquests {
                let now = self.original_turn();
                if let Some(p) = self.planet_mut(star, orbit) {
                    p.standing.taken(now, false);
                }
            }
            self.break_away(star, orbit, reason::REVOLT);
        }
    }
}

/// A planet leaving its owner has its three queues emptied (`0x6a2c40`), item
/// by item (`0x667370`): with `opens` each queued area's place opens again.
pub(crate) fn empty_queues(p: &mut crate::system::Planet, opens: bool) {
    for item in std::mem::take(&mut p.improvement_queue) {
        if opens {
            crate::zoning::unqueue(p, &item);
        }
    }
    p.ship_queue.clear();
    p.planet_queue.clear();
}

/// The orbitals `owner` built at a planet go as it leaves, with no word to
/// anyone: `0x6a2c40` deletes every ship on the planet's own list (`+0x194`).
/// System ships are on their system's list, and stay.
pub(crate) fn lose_orbitals(
    fleets: &mut crate::fleet::Fleets,
    owner: EmpireId,
    star: StarId,
    orbit: u8,
) {
    for s in &mut fleets.ships {
        if s.owner == owner && s.star == star && s.orbit == Some(orbit) {
            s.gone = true;
        }
    }
}

/// Whether another empire holds an owned planet's first region. The ownership
/// check (`0x69c8b0`) then only asks whether all of it is taken: while that
/// lasts the planet neither revolts nor dies out, and stays a migration target
/// however full it is (original bug 214). Version 1.3 asks the rest all the
/// same.
pub(crate) fn invaded(p: &crate::system::Planet) -> bool {
    let first = p.body.regions.first();
    p.owner.is_some() && first.is_some_and(|r| !r.held_by(p.owner))
}

/// Who takes an invaded planet at the ownership check (`0x69c8b0`): the one
/// empire that holds every region of it.
fn conqueror(p: &crate::system::Planet) -> Option<EmpireId> {
    let by = p.body.regions.first()?.holder?;
    let all = p.body.regions.iter().all(|r| r.holder == Some(by));
    all.then_some(by)
}

/// Whether an owned planet has too few people to keep (`0x69c8b0`): three
/// times its people (planet slot 19, the regions' populations) below 1.
/// One struck in the last few turns
/// ([`crate::classes::Standing::struck`] 2 or more) is kept while it has
/// anyone at all.
pub fn few_people(p: &crate::system::Planet) -> bool {
    let people = p
        .body
        .regions
        .iter()
        .fold(moo3_core::Fixed::ZERO, |a, r| a + r.population);
    let few = people * moo3_core::Fixed::from_int(3) < moo3_core::Fixed::ONE;
    few && (people == moo3_core::Fixed::ZERO || p.standing.struck < 2)
}

#[cfg(test)]
mod tests {
    use crate::planet_value::tests::{colonies, lost, now, OTHER};

    /// A planet conquered is a loss of its kept value (`0x69c8b0`).
    #[test]
    fn a_planet_conquered_is_lost_at_the_kept_value() {
        for anew in [false, true] {
            let (mut s, at) = colonies([77, 77], anew);
            let worth = if anew { now(&s, at[0]) } else { 77 };
            s.conquer(at[0].0, at[0].1, OTHER);
            assert_eq!(lost(&s), worth as i32);
        }
    }
}
