//! Battle staging for QA (plan rows 8.1 and 8.2): puts two empires' forces
//! face to face so the next turn fights a space battle, and optionally
//! gives the attacker ground troops for an invasion.
//!
//! Not a rule of the original game: it changes the state directly, the way
//! the simulation's own tests set up a battle, so a person can watch the
//! battle and ground combat screens on demand. Deterministic: it uses no
//! random draws and no clock.

use moo3_core::{EmpireId, StarId, TaskForceId};

use crate::diplomacy::{Stance, TOTAL_WAR_FRONT};
use crate::empire::NEW_ORIONS;
use crate::fleet::{HullKind, Ship, COLONY_TASK_FORCE};
use crate::ground::{GroundForce, Siege, Trooper};
use crate::state::GameState;

/// How many of the attacker's task forces are moved.
pub const TASK_FORCES: usize = 2;

/// Ground units put aboard for an invasion.
pub const TROOPS: usize = 12;

/// Ground units another empire lands for [`Staging::Invaded`]: enough to win
/// every region of a small colony in one turn.
pub const INVADERS: usize = 150;

/// An invasion's escort carries this many times the hull points of the
/// defender's ships at the star, so it wins the space battle and the
/// troops are not left under an enemy fleet.
pub const ESCORT_MARGIN: i64 = 3;

/// The most ships an escort is given.
pub const MOST_ESCORTS: usize = 200;

/// Ships added to an undefended invasion's escort: enough to win and to
/// bombard, few enough to leave something of the planet for the later
/// steps of the bombardment phase.
pub const UNDEFENDED_ESCORTS: usize = 10;

/// What [`stage_battle`] is to set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Staging {
    /// A space battle.
    Space,
    /// A space battle with troops along and an escort that outweighs the
    /// defender's ships. A big home fleet can still hold out.
    Invade,
    /// An invasion nothing stands in the way of ([`clear_the_way`]): an
    /// assault there is won, and the bombardment phase follows.
    Undefended,
    /// The other way round: another empire's troops, many more than the
    /// planet can hold off, stand on a planet of the empire that stages it
    /// ([`stage_landing`]). The next turn fights for it.
    Invaded,
}

impl Staging {
    /// Whether it brings troops.
    pub fn invades(self) -> bool {
        matches!(self, Staging::Invade | Staging::Undefended)
    }
}

/// Which planet [`stage_landing`] has another empire land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    /// The one with the fewest people, at the star if one is given; the
    /// capital only if there is no other.
    Smallest(Option<StarId>),
    /// The planet at this star and orbit.
    Planet(StarId, u8),
    /// The capital.
    Capital,
}

/// What [`stage_battle`] set up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// Where the battle will be.
    pub star: StarId,
    /// The empire owning a planet there.
    pub defender: EmpireId,
    /// The attacker's task forces moved there; in an invasion, the first
    /// carries the troops.
    pub task_forces: Vec<moo3_core::TaskForceId>,
    /// In an invasion, the orbit of the defender's planet to land on (its
    /// capital at its home star, else its first planet there).
    pub orbit: Option<u8>,
    /// In an invasion, the ships added to the escort (see [`escort`]).
    pub escorts: usize,
}

/// Moves `attacker`'s first [`TASK_FORCES`] warship task forces to `star`
/// (or, with none given, the home star of the nearest other living
/// empire), has the attacker explore it, makes the attacker and that
/// star's owner enemies (contact, war, both sides on total war border
/// policy), and for an invasion (`staging`) puts
/// [`TROOPS`] ground units aboard the first task force so that a Land
/// Troops order on the defender's planet starts a ground battle, and
/// adds an escort big enough to win the space battle there
/// ([`ESCORT_MARGIN`], [`escort`]). An undefended one has the defences
/// taken away instead ([`clear_the_way`]).
///
/// Task forces whose ships all have a warp drive are taken: first those
/// with an armed ship, then those with no colony or outpost ship (and no
/// colony task force), then the rest, each by id.
pub fn stage_battle(
    state: &mut GameState,
    attacker: EmpireId,
    star: Option<StarId>,
    staging: Staging,
) -> Result<Staged, String> {
    if staging == Staging::Invaded {
        return stage_landing(state, attacker, Site::Smallest(star));
    }
    can_be_staged(state, attacker)?;
    let star = match star {
        Some(s) => s,
        None => nearest_enemy_home(state, attacker)?,
    };
    let system = state
        .galaxy
        .systems
        .get(star.0 as usize)
        .and_then(Option::as_ref)
        .ok_or_else(|| format!("star {} has no planets to fight over", star.0))?;
    let defender = system
        .planets
        .iter()
        .filter_map(|p| p.owner)
        .find(|&o| o != attacker && state.empire(o).is_some_and(|e| e.alive))
        .ok_or_else(|| format!("no other empire owns a planet at star {}", star.0))?;
    let capital = state
        .empire(defender)
        .filter(|e| e.home == Some(star))
        .and_then(|e| e.capital);
    let orbit = system
        .planets
        .iter()
        .filter(|p| p.owner == Some(defender))
        .map(|p| p.orbit)
        .find(|&o| capital.is_none() || capital == Some(o));

    let chosen = warships(state, attacker);
    if chosen.is_empty() {
        return Err(format!("empire {} has no warship task forces", attacker.0));
    }
    for &id in &chosen {
        state.end_settling(id.0 as usize);
        let tf = &mut state.fleets.task_forces[id.0 as usize];
        if tf.star != star {
            tf.last_star = Some(tf.star);
        }
        tf.star = star;
        tf.travel = None;
        tf.route.clear();
        tf.colonize = None;
        tf.duty = None;
        let ships: Vec<_> = tf
            .rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
            .copied()
            .collect();
        for s in ships {
            if let Some(ship) = state.fleets.ships.get_mut(s.0 as usize) {
                ship.star = star;
            }
        }
    }
    if staging == Staging::Undefended {
        clear_the_way(state, attacker, star, defender);
    }
    let escorts = match staging {
        Staging::Space | Staging::Invaded => 0,
        Staging::Invade => {
            let enemy = hull_at(state, defender, star);
            let short = enemy * ESCORT_MARGIN - hull_at(state, attacker, star);
            // With no ships to beat, none are needed.
            let short = if enemy > 0 { short.max(0) } else { 0 };
            escort(state, attacker, &chosen, star, |hull| {
                usize::try_from((short + hull - 1) / hull)
                    .unwrap_or(0)
                    .min(MOST_ESCORTS)
            })
        }
        Staging::Undefended => escort(state, attacker, &chosen, star, |_| UNDEFENDED_ESCORTS),
    };
    if staging.invades() {
        state.fleets.task_forces[chosen[0].0 as usize].troops = vec![GroundForce {
            empire: attacker,
            units: vec![Trooper::default(); TROOPS],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        }];
        make_room(state, attacker, chosen[0]);
    }
    // As arriving there would: the attacker explores the system and sees
    // its planets' surfaces (who owns them), so it can order a landing.
    state.fog.explore(&mut state.galaxy, attacker, star);
    make_enemies(state, attacker, defender);
    Ok(Staged {
        star,
        defender,
        task_forces: chosen,
        orbit: orbit.filter(|_| staging.invades()),
        escorts,
    })
}

/// Whether `empire` lives, in a galaxy with something to fight over.
fn can_be_staged(state: &GameState, empire: EmpireId) -> Result<(), String> {
    if !state.empire(empire).is_some_and(|e| e.alive) {
        return Err(format!("no living empire {}", empire.0));
    }
    // The test galaxy a new game gets with no galaxy chosen has stars but
    // no planets and no ships: nothing to fight with or over.
    if state.galaxy.systems.iter().all(Option::is_none) {
        return Err(
            "this galaxy has no planets or ships (start one with --galaxy KEY, \
             or --load a save)"
                .to_owned(),
        );
    }
    Ok(())
}

/// Puts [`INVADERS`] ground units of the nearest other empire on the planet
/// of `victim`'s that `site` names. The two are at war.
pub fn stage_landing(
    state: &mut GameState,
    victim: EmpireId,
    site: Site,
) -> Result<Staged, String> {
    can_be_staged(state, victim)?;
    let home = nearest_enemy_home(state, victim)?;
    let by = state.empires.iter().find(|e| e.home == Some(home));
    let by = by.map(|e| e.id).ok_or("no other empire has a home star")?;
    let seat = state
        .empire(victim)
        .and_then(|e| Some((e.home?, e.capital?)));
    let stars = (0..).map(StarId).zip(&state.galaxy.systems);
    let mine = stars
        .flat_map(|(at, s)| {
            s.iter()
                .flat_map(move |s| s.planets.iter().map(move |p| (at, p)))
        })
        .filter(|(_, p)| p.owner == Some(victim) && !p.body.regions.is_empty())
        .filter(|&(at, p)| match site {
            Site::Smallest(star) => star.map_or(true, |s| s == at),
            Site::Planet(star, orbit) => (star, orbit) == (at, p.orbit),
            Site::Capital => seat == Some((at, p.orbit)),
        });
    let (star, orbit) = mine
        .min_by_key(|&(at, p)| {
            let regions = p.body.regions.iter();
            let people = regions.fold(moo3_core::Fixed::ZERO, |a, r| a + r.population);
            (seat == Some((at, p.orbit)), people)
        })
        .map(|(at, p)| (at, p.orbit))
        .ok_or_else(|| format!("empire {} owns no planet there", victim.0))?;
    let system = state.galaxy.systems[star.0 as usize].as_mut();
    for p in system.into_iter().flat_map(|s| &mut s.planets) {
        if p.orbit == orbit {
            p.troops.push(GroundForce {
                empire: by,
                units: vec![Trooper::default(); INVADERS],
                breaking: false,
                kind: 0,
                formed: None,
                fought: false,
                name: String::new(),
            });
        }
    }
    let there = |s: &Siege| (s.star, s.orbit) == (star, orbit);
    if !state.ground.sieges.iter().any(there) {
        state.ground.sieges.push(Siege {
            star,
            orbit,
            turns: 0,
        });
    }
    make_enemies(state, by, victim);
    Ok(Staged {
        star,
        defender: victim,
        task_forces: Vec::new(),
        orbit: Some(orbit),
        escorts: 0,
    })
}

/// Gives the design of one of the task force's ships room for the staged
/// troops: those past what the ships carry go before the battles.
fn make_room(state: &mut GameState, attacker: EmpireId, task_force: TaskForceId) {
    let rings = &state.fleets.task_forces[task_force.0 as usize].rings;
    let mut ships = rings
        .core
        .iter()
        .chain(&rings.escorts)
        .chain(&rings.pickets);
    let ship = ships.find_map(|s| state.fleets.ships.get(s.0 as usize).filter(|s| !s.gone));
    let Some(design) = ship.map(|s| usize::from(s.design)) else {
        return;
    };
    let attacker = state.empires.iter_mut().find(|e| e.id == attacker);
    if let Some(d) = attacker.and_then(|e| e.designs.get_mut(design)) {
        d.troop_capacity = d.troop_capacity.max(TROOPS as i64);
    }
}

/// Takes away all that could keep `attacker` from winning at `star`: every
/// ship of the `defender`, wherever it is, so that none comes to help;
/// every other empire's ships there or on their way there (a battle lost
/// or drawn with a third empire closes the bombardment phase too); and, on
/// the planets there that are not the attacker's, the ships being built and
/// the shield, missile, beam and space bases. People, other buildings and
/// garrisons stay.
fn clear_the_way(state: &mut GameState, attacker: EmpireId, star: StarId, defender: EmpireId) {
    let fleets = &mut state.fleets;
    for tf in fleets.task_forces.iter_mut().filter(|t| !t.disbanded) {
        let comes = tf.star == star
            || tf.travel.as_ref().is_some_and(|l| l.to == star)
            || tf.route.contains(&star);
        if tf.owner == defender || (tf.owner != attacker && comes) {
            let rings = std::mem::take(&mut tf.rings);
            for id in rings
                .core
                .iter()
                .chain(&rings.escorts)
                .chain(&rings.pickets)
            {
                if let Some(ship) = fleets.ships.get_mut(id.0 as usize) {
                    ship.gone = true;
                    ship.task_force = None;
                }
            }
            tf.troops.clear();
            tf.disbanded = true;
        }
    }
    for ship in &mut fleets.ships {
        let alone = ship.task_force.is_none();
        if ship.owner == defender || (ship.owner != attacker && alone && ship.star == star) {
            ship.gone = true;
        }
    }
    let system = state.galaxy.systems.get_mut(star.0 as usize);
    for p in system
        .and_then(Option::as_mut)
        .into_iter()
        .flat_map(|s| &mut s.planets)
        .filter(|p| p.owner != Some(attacker))
    {
        p.ship_queue.clear();
        crate::planet_combat::lose_bases(&mut p.buildings);
        for r in &mut p.body.regions {
            crate::planet_combat::lose_bases(&mut r.buildings);
        }
    }
}

/// The hull points of `owner`'s ships at `star`, in task forces or not.
fn hull_at(state: &GameState, owner: EmpireId, star: StarId) -> i64 {
    state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == owner && s.star == star && !s.gone)
        .filter_map(|s| state.design(s.owner, s.design))
        .map(|d| d.combat.defenses.hull.round().max(0))
        .sum()
}

/// For an invasion: adds ships of the attacker's strongest warship design
/// (the most weapons, then the most hull points, then the first) at
/// `star`, as many as `count` says for that design's hull points, in new
/// task forces of the last staged one's size, and of its mission unless
/// that one hides in a space battle: as many as
/// still fight in a battle ([`crate::battle::MOST_TASK_FORCES`] less the
/// staged ones). The troops' own task force is left as it is: a landing
/// disbands it. Returns how many ships were added.
fn escort(
    state: &mut GameState,
    attacker: EmpireId,
    chosen: &[moo3_core::TaskForceId],
    star: StarId,
    count: impl Fn(i64) -> usize,
) -> usize {
    let Some(empire) = state.empire(attacker) else {
        return 0;
    };
    let best = empire
        .designs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.kind == HullKind::Star && d.warp_speed > moo3_core::Fixed::ZERO)
        .map(|(i, d)| {
            let c = &d.combat;
            let weapons = c.mounts.len() + c.racks.len() + c.bays.len();
            (i, weapons, d.combat.defenses.hull.round().max(0))
        })
        .filter(|&(_, weapons, hull)| weapons > 0 && hull > 0)
        .max_by_key(|&(i, weapons, hull)| (weapons, hull, std::cmp::Reverse(i)));
    let Some((design, _, hull)) = best else {
        return 0;
    };
    let Ok(design) = u16::try_from(design) else {
        return 0;
    };
    let Some(&tf) = chosen.last() else {
        return 0;
    };
    let (mission, size) = {
        let t = &state.fleets.task_forces[tf.0 as usize];
        // Warships that go for the enemy: a troops' task force, and what
        // else is of its mission, keeps under cover in a space battle.
        let mission = if matches!(t.mission, 2..=7) {
            0
        } else {
            t.mission
        };
        (mission, t.size)
    };
    let count = count(hull);
    // In as many task forces as a side brings to a battle besides the
    // staged ones (the troops' too, which a landing disbands), so that
    // they go after several enemies at once: one task force of 130 ships
    // chases one enemy at a time and the battle runs out of time (plan
    // row 8.2: 14 of the defender's 30 ships lost, against 29 of 30 now).
    let room = crate::battle::MOST_TASK_FORCES
        .saturating_sub(chosen.len())
        .max(1);
    let per = count.div_ceil(room).max(1);
    let mut group = Vec::new();
    for added in 1..=count {
        let id = moo3_core::ShipId(state.fleets.ships.len() as u32);
        state.fleets.ships.push(Ship {
            id,
            owner: attacker,
            design,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        group.push(id);
        if group.len() == per || added == count {
            crate::fleet::push_task_force(
                &mut state.fleets,
                attacker,
                star,
                mission,
                size,
                0,
                None,
                crate::fleet::Rings {
                    core: std::mem::take(&mut group),
                    escorts: Vec::new(),
                    pickets: Vec::new(),
                },
            );
        }
    }
    count
}

/// The home star of the living empire nearest the attacker's home (by
/// distance in the plane, then the lower empire id), among those that own
/// a planet there.
fn nearest_enemy_home(state: &GameState, attacker: EmpireId) -> Result<StarId, String> {
    let from = state
        .empire(attacker)
        .and_then(|e| e.home)
        .ok_or_else(|| format!("empire {} has no home star", attacker.0))?;
    let at = |s: StarId| state.galaxy.stars[s.0 as usize].position;
    state
        .empires
        .iter()
        // Not the New Orions: their home fleet is not one to stage
        // against (and with the original's rules they hold Orion).
        .filter(|e| e.alive && e.id != attacker && e.id != NEW_ORIONS)
        .filter_map(|e| e.home.map(|h| (e.id, h)))
        .filter(|&(_, h)| h != from)
        // Only a home with one of its planets.
        .filter(|&(id, h)| {
            state
                .galaxy
                .systems
                .get(h.0 as usize)
                .and_then(Option::as_ref)
                .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(id)))
        })
        .min_by_key(|&(id, h)| (at(h).distance_squared(at(from)), id.0))
        .map(|(_, h)| h)
        .ok_or_else(|| "no other empire has a home star".to_owned())
}

/// The attacker's warship task forces to stage, in order.
fn warships(state: &GameState, attacker: EmpireId) -> Vec<moo3_core::TaskForceId> {
    let designs = state
        .empire(attacker)
        .map_or(&[][..], |e| e.designs.as_slice());
    let mut found: Vec<((bool, bool), moo3_core::TaskForceId)> = Vec::new();
    for tf in &state.fleets.task_forces {
        if tf.owner != attacker || tf.disbanded || tf.expedition {
            continue;
        }
        let ships: Vec<_> = tf
            .rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
            .filter_map(|id| state.fleets.ships.get(id.0 as usize))
            .filter(|s| !s.gone)
            .filter_map(|s| designs.get(usize::from(s.design)))
            .collect();
        if ships.is_empty() || ships.iter().any(|d| d.warp_speed <= moo3_core::Fixed::ZERO) {
            continue;
        }
        let armed = ships.iter().any(|d| {
            !d.combat.mounts.is_empty() || !d.combat.racks.is_empty() || !d.combat.bays.is_empty()
        });
        let settlers = tf.mission == COLONY_TASK_FORCE
            || ships
                .iter()
                .any(|d| d.colony_pods > 0 || d.outpost_pods > 0);
        found.push(((!armed, settlers), tf.id));
    }
    found.sort_by_key(|&(rank, id)| (rank, id.0));
    found
        .into_iter()
        .take(TASK_FORCES)
        .map(|(_, id)| id)
        .collect()
}

/// Contact when they have none (with race rules), war, and total war
/// border policy on both sides.
fn make_enemies(state: &mut GameState, a: EmpireId, b: EmpireId) {
    if state.diplomacy.relation(a, b).is_none() {
        if let Some(rules) = state.races.clone() {
            let parties = state.parties(&rules);
            let pa = parties.iter().find(|p| p.id == a);
            let pb = parties.iter().find(|p| p.id == b);
            if let (Some(pa), Some(pb)) = (pa, pb) {
                crate::diplomacy::establish(&mut state.diplomacy, &rules.diplomacy, pa, pb, 1);
            }
        }
    }
    if let Some(r) = state.diplomacy.relation_mut(a, b) {
        r.stance = Stance::War;
        r.treaty = None;
        r.peace_turns = 0;
        for side in &mut r.sides {
            side.border_policy = TOTAL_WAR_FRONT;
        }
    }
}
