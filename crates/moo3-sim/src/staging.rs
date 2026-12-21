//! Battle staging for QA (plan rows 8.1 and 8.2): puts two empires' forces
//! face to face so the next turn fights a space battle, and optionally
//! gives the attacker ground troops for an invasion.
//!
//! Not a rule of the original game: it changes the state directly, the way
//! the simulation's own tests set up a battle, so a person can watch the
//! battle and ground combat screens on demand. Deterministic: it uses no
//! random draws and no clock.

use moo3_core::{EmpireId, StarId};

use crate::diplomacy::{Stance, TOTAL_WAR_FRONT};
use crate::fleet::COLONY_TASK_FORCE;
use crate::ground::{GroundForce, Trooper};
use crate::state::GameState;

/// How many of the attacker's task forces are moved.
pub const TASK_FORCES: usize = 2;

/// Ground units put aboard for an invasion.
pub const TROOPS: usize = 12;

/// What [`stage_battle`] set up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// Where the battle will be.
    pub star: StarId,
    /// The empire owning a planet there.
    pub defender: EmpireId,
    /// The attacker's task forces moved there; with `invade`, the first
    /// carries the troops.
    pub task_forces: Vec<moo3_core::TaskForceId>,
    /// With `invade`, the orbit of the defender's planet to land on (its
    /// capital at its home star, else its first planet there).
    pub orbit: Option<u8>,
}

/// Moves `attacker`'s first [`TASK_FORCES`] warship task forces to `star`
/// (or, with none given, the home star of the nearest other living
/// empire), has the attacker explore it, makes the attacker and that
/// star's owner enemies (contact, war, both sides on total war border
/// policy), and with `invade` puts
/// [`TROOPS`] ground units aboard the first task force so that a Land
/// Troops order on the defender's planet starts a ground battle.
///
/// Task forces whose ships all have a warp drive are taken: first those
/// with an armed ship, then those with no colony or outpost ship (and no
/// colony task force), then the rest, each by id.
pub fn stage_battle(
    state: &mut GameState,
    attacker: EmpireId,
    star: Option<StarId>,
    invade: bool,
) -> Result<Staged, String> {
    if !state.empire(attacker).is_some_and(|e| e.alive) {
        return Err(format!("no living empire {}", attacker.0));
    }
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
    if invade {
        state.fleets.task_forces[chosen[0].0 as usize].troops = vec![GroundForce {
            empire: attacker,
            units: vec![Trooper::default(); TROOPS],
            breaking: false,
            kind: 0,
            fought: false,
        }];
    }
    // As arriving there would: the attacker explores the system and sees
    // its planets' surfaces (who owns them), so it can order a landing.
    state.fog.explore(&mut state.galaxy, attacker, star);
    make_enemies(state, attacker, defender);
    Ok(Staged {
        star,
        defender,
        task_forces: chosen,
        orbit: if invade { orbit } else { None },
    })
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
        .filter(|e| e.alive && e.id != attacker)
        .filter_map(|e| e.home.map(|h| (e.id, h)))
        .filter(|&(_, h)| h != from)
        // Only a home with one of its planets (the New Orions' is none).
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
