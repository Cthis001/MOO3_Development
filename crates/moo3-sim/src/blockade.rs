//! Blockaded systems (plan 9.2). See
//! `docs/reverse-engineering/economy-turn.md`, "Blockades".
//!
//! An empire's system is blockaded by a space battle it loses there, or
//! one the two sides' missions call off. The mark (system `+0x8c`)
//! lasts one turn: the next battle has to set it again. A blockaded
//! system's ports sell nothing to other systems, its planets share food
//! and minerals only among themselves, and its empire's migrants do not
//! start from it.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x468970: A battle's results, the part that blockades systems.
// - 0x6da280: A system's turn, the part that lifts a blockade.
// - 0x6da450: A system after the orders, the part that forgets last
//   turn's blockade.
// - 0x4ce2c0: Own planets in a blockaded system (the PLANETS screen's filter).
// - 0x6db230: Marks a system blockaded for the side that lost.

use moo3_core::{EmpireId, StarId};

use crate::battle::BattleRecord;
use crate::fleet::{Fleets, Ship, TaskForce};
use crate::system::StarSystem;
use crate::GameState;

fn holds(system: &StarSystem, empire: EmpireId) -> bool {
    system.planets.iter().any(|p| p.owner == Some(empire))
}

/// Last turn's blockades end and this turn's battles set theirs: the
/// loser's system, or both sides' when their missions called it off.
/// Empires that joined a side count with it.
pub(crate) fn set(systems: &mut [Option<StarSystem>], battles: &[BattleRecord]) {
    for s in systems.iter_mut().flatten() {
        s.blockaded.clear();
    }
    for b in battles {
        let shut = |side: usize| match b.winner {
            Some(w) => b.side_of(w) != Some(side),
            None => b.called_off,
        };
        let Some(Some(system)) = systems.get_mut(b.star.0 as usize) else {
            continue;
        };
        for side in (0..2).filter(|&s| shut(s)) {
            for e in b.shares(side).into_iter().map(|a| a.empire) {
                if holds(system, e) && !system.blockaded.contains(&e) {
                    system.blockaded.push(e);
                }
            }
        }
        system.blockaded.sort_unstable();
    }
}

/// The blockades that end as the galaxy ages: those of a system its empire
/// no longer holds, or where no empire hostile to it has a system ship or
/// a task force.
///
/// Each empire's turn runs whole before the next one's (`0x6736f0`): its
/// systems (`0x6da280`), then its landings, then the task forces left with no ship go
/// (`0x6c3060`). So a colony ship that lands this turn is gone for the
/// empires after its owner, and still there for those before. `landed` gives
/// the fleets as they are after the landings, `None` by an earlier build's
/// rule ([`crate::PastRules::landed_blockade`]).
pub(crate) fn lifted(
    state: &GameState,
    landed: impl FnOnce() -> Option<Fleets>,
) -> Vec<(StarId, EmpireId)> {
    let mut out = Vec::new();
    let after = std::cell::LazyCell::new(landed);
    for (i, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        let star = StarId(i as u32);
        for &e in &system.blockaded {
            let foe = |other| state.diplomacy.hostile(other, e);
            // Used up by a landing in their owner's turn, over by now.
            let spent = |t: &TaskForce| {
                t.owner < e && (t.colonize.is_some() || t.rings.is_empty()) && {
                    let now = after.as_ref().map(|f| &f.task_forces[t.id.0 as usize]);
                    now.is_some_and(|t| t.rings.is_empty())
                }
            };
            let settled = |s: &Ship| {
                s.owner < e && s.settle.is_some() && {
                    let now = after.as_ref().map(|f| &f.ships[s.id.0 as usize]);
                    now.is_some_and(|s| s.gone)
                }
            };
            let kept = holds(system, e)
                && (state.fleets.task_forces.iter().any(|t| {
                    t.star == star
                        && t.travel.is_none()
                        && !t.disbanded
                        && !t.expedition
                        && foe(t.owner)
                        && !spent(t)
                }) || state.fleets.ships.iter().any(|s| {
                    s.star == star
                        && !s.gone
                        && s.task_force.is_none()
                        && !crate::battle::in_reserve(state, s)
                        && foe(s.owner)
                        && !settled(s)
                }));
            if !kept {
                out.push((star, e));
            }
        }
    }
    out
}

/// Ends the blockades in `over`.
pub(crate) fn lift(systems: &mut [Option<StarSystem>], over: &[(StarId, EmpireId)]) {
    for &(star, e) in over {
        if let Some(Some(s)) = systems.get_mut(star.0 as usize) {
            s.blockaded.retain(|&b| b != e);
        }
    }
}

/// Whether `empire`'s system at `star` is blockaded.
pub fn blockaded(systems: &[Option<StarSystem>], star: usize, empire: EmpireId) -> bool {
    systems
        .get(star)
        .and_then(Option::as_ref)
        .is_some_and(|s| s.blockaded.contains(&empire))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Planet, StarInfo};
    use moo3_core::Fixed;

    const A: EmpireId = EmpireId(1);
    const B: EmpireId = EmpireId(2);

    fn systems() -> Vec<Option<StarSystem>> {
        let planet = |orbit, owner| Planet {
            orbit,
            owner: Some(owner),
            ..crate::planet_buildings::tests::planet(Vec::new())
        };
        vec![Some(StarSystem {
            star: StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: Fixed::ONE,
                mass: Fixed::ONE,
                radius: Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: vec![planet(1, A), planet(2, B)],
            blockaded: Vec::new(),
            old_claims: Vec::new(),
        })]
    }

    fn battle(winner: Option<EmpireId>, called_off: bool) -> BattleRecord {
        BattleRecord {
            star: StarId(0),
            empires: [B, A],
            ships: [1, 1],
            planets: [0, 0],
            hull: [0, 0],
            lost: [0, 0],
            retreated: [0, 0],
            winner,
            called_off,
            allies: Default::default(),
            casualties: Vec::new(),
            film: None,
            fought: Default::default(),
        }
    }

    /// Each empire's turn runs whole before the next one's, so a colony ship
    /// that has landed no longer blockades the empires after its owner, only
    /// those before. Until network protocol 122 it did all of them.
    #[test]
    fn a_landed_colony_ship_blockades_the_empires_before_its_own() {
        let mut state = GameState::new(1, &Default::default());
        state.galaxy.systems = systems().into();
        for (owner, victim, over) in [(A, B, true), (B, A, false)] {
            let mut t = crate::guardian::tests::task_force(owner.0, 0);
            t.id = moo3_core::TaskForceId(0);
            t.star = StarId(0);
            t.colonize = Some((StarId(0), 3));
            t.rings.core = vec![moo3_core::ShipId(0)];
            state.fleets.task_forces = vec![t].into();
            state.galaxy.systems[0].as_mut().unwrap().blockaded = vec![victim];
            let mut landed = state.fleets.clone();
            landed.task_forces[0].rings.core.clear();
            let ends = vec![(StarId(0), victim)];
            let want = if over { ends } else { Vec::new() };
            assert_eq!(lifted(&state, || Some(landed)), want);
            assert_eq!(lifted(&state, || None), []);
            // Still waiting to land.
            assert_eq!(lifted(&state, || Some(state.fleets.clone())), []);
        }
    }

    #[test]
    fn battles_blockade_the_loser_or_both_when_called_off() {
        let mut s = systems();
        let mut after = |b: &[BattleRecord]| {
            set(&mut s, b);
            s[0].as_ref().map(|s| s.blockaded.clone())
        };
        assert_eq!(after(&[battle(Some(A), false)]), Some(vec![B]));
        assert_eq!(after(&[battle(None, true)]), Some(vec![A, B]));
        // Time ran out.
        assert_eq!(after(&[battle(None, false)]), Some(vec![]));
        assert_eq!(after(&[battle(Some(B), false)]), Some(vec![A]));
        // Without another battle it ends.
        assert_eq!(after(&[]), Some(vec![]));
        // An empire with no planet there has nothing to blockade.
        if let Some(s) = s[0].as_mut() {
            s.planets.pop();
        }
        set(&mut s, &[battle(Some(A), false)]);
        assert!(!blockaded(&s, 0, B));
    }
}
