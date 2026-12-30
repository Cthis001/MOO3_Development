//! Piracy (`tSystemImp` slot 17, `0x6da8d0`): each empire's side of a
//! system weighs how many of its regions hold people against what guards
//! them. What is left over, from the second turn on, angers every region
//! there: `Piracy` (row 2 of `UnrestBad`, 3 unrest a point).
//!
//! * **Piracy** (system slot 102, `0x6da800`): the empire's regions in
//!   the system with more than half a unit of people (region kind 3 of
//!   `0x6be100`, summed by planet slot 19), plus the system's ` mPiracy`
//!   modifiers, times their multipliers. Nothing in the game's files sets
//!   ` mPiracy`.
//! * **Security** (system slot 18, `0x6da9e0`): the hull sizes
//!   ([`crate::fleet::Design::hull_size`]) of the empire's system ships
//!   there (slot 106, `0x6dabe0`, the `+0x94` list), each planet's
//!   (planet slot 18, `0x697f30`) ships in its orbit (slot 60, `+0x194`;
//!   the port keeps none), shields (slot 57: its `PlanShld`) over 10 and
//!   missile, direct fire and fighter bases (slot 58), and the warships
//!   (missions under 7) of the empire's task forces at the star
//!   (`0x49e2b0`; the star's list, `0xe4`, holds no task force between
//!   stars, nor one away on an Antaran expedition).
//!
//! The difference is held between -99 and 99; above 0 it becomes
//! `MdUnrest +` on the system's list. The original only does that while
//! the game's turn counter (`[0x9d8d94] + 0xa`) is above 1.
//!
//! Ships finished this turn already guard: the original spends and
//! finishes what was paid for in the step after the orders (`0x4ac530`),
//! before the ageing step's production and unrest. So do shields and bases
//! finished this turn ([`planet_guards`]): Tarsin's fighter base in the
//! KLACKON game's turn 200 takes its 3 unrest off at once.

use moo3_core::{EmpireId, Fixed};

use crate::fleet::HullKind;
use crate::modifiers::Tag;
use crate::state::GameState;

/// `UnrestBad` row of piracy.
pub const PIRACY: usize = 2;

/// The missions of warships (`0x499a10`: design `+0x48` under 7).
const WARSHIP_MISSIONS: u32 = 7;

/// Each empire's piracy in each system where it holds a planet, by star,
/// before it is held to -99..99 ([`unrest`] does that).
pub fn piracy(state: &GameState) -> Vec<(EmpireId, usize, Fixed)> {
    let mut out: Vec<(EmpireId, usize, Fixed)> = Vec::new();
    let research = state.races.as_deref().map(|r| &r.research);
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        for planet in &system.planets {
            let Some(owner) = planet.owner else { continue };
            let i = match out.iter().position(|&(e, s, _)| e == owner && s == star) {
                Some(i) => i,
                None => {
                    out.push((owner, star, -ships(state, owner, star)));
                    out.len() - 1
                }
            };
            let half = Fixed::ONE.div_int(2);
            let peopled = planet
                .body
                .regions
                .iter()
                .filter(|r| r.population > half)
                .count();
            let guard = research.map_or(Fixed::ZERO, |r| planet_security(r, planet));
            if let Some(entry) = out.get_mut(i) {
                entry.2 = entry.2 + Fixed::from_int(peopled as i64) - guard;
            }
        }
    }
    out
}

/// The unrest piracy adds to each region of the empire's side of the
/// system, if any: piracy held to -99..99 (system `+0xb8`), when above 0.
pub fn unrest(unrest_bad: &[Fixed], piracy: Fixed) -> Option<Fixed> {
    let per = unrest_bad.get(PIRACY)?;
    let limit = Fixed::from_int(99);
    let piracy = piracy.clamp(-limit, limit);
    (piracy > Fixed::ZERO).then(|| piracy * *per)
}

/// What a finished queue item of `count` ships of a design of `kind` and
/// hull size adds to its system's guard: system ships and orbital ships
/// (at their planet, planet slot 60) count; starships wait among the free
/// ships, in no task force.
pub fn built_guard(kind: HullKind, hull_size: i64, count: u8) -> i64 {
    match kind {
        HullKind::System | HullKind::Orbital => hull_size * i64::from(count),
        HullKind::Star => 0,
    }
}

/// What `owner`'s ships at `star` guard it with: its system ships' hull
/// sizes, and those of its task forces' warships.
fn ships(state: &GameState, owner: EmpireId, star: usize) -> Fixed {
    let Some(e) = state.empire(owner) else {
        return Fixed::ZERO;
    };
    let guard = state.past.expeditions_guard;
    let sizes: i64 = state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == owner && !s.gone && s.star.0 as usize == star)
        .filter_map(|s| {
            let d = e.designs.get(usize::from(s.design))?;
            // A task force between stars is at none (`0x49cbf0`), and one on
            // an Antaran expedition is on its empire's own list (`+0x274`),
            // off the map.
            let here = s.task_force.is_some_and(|t| {
                state
                    .fleets
                    .task_forces
                    .get(t.0 as usize)
                    .is_some_and(|f| f.travel.is_none() && (guard || !f.expedition))
            });
            // Orbital ships count at their planet (planet slot 60).
            let counts = d.kind != HullKind::Star || (here && d.mission < WARSHIP_MISSIONS);
            counts.then_some(d.hull_size)
        })
        .sum();
    Fixed::from_int(sizes)
}

/// What every owned planet's shields and bases guard its system with, by
/// owner and star.
pub type Guards = std::collections::BTreeMap<(EmpireId, usize), Fixed>;

/// [`Guards`] as the planets stand, to weigh what a turn's building
/// changes.
pub fn planet_guards(
    research: &crate::research::ResearchRules,
    systems: &[Option<crate::system::StarSystem>],
) -> Guards {
    let mut out = Guards::new();
    for (star, system) in systems.iter().enumerate() {
        for planet in system.iter().flat_map(|s| &s.planets) {
            if let Some(owner) = planet.owner {
                *out.entry((owner, star)).or_default() += planet_security(research, planet);
            }
        }
    }
    out
}

/// A planet's own guard (planet slot 18, less its orbiting ships): its
/// shields over 10 and its missile, direct fire and fighter bases.
fn planet_security(
    research: &crate::research::ResearchRules,
    planet: &crate::system::Planet,
) -> Fixed {
    let sum = |tag: &str| {
        let t = Tag::new(tag);
        planet
            .buildings
            .iter()
            .flat_map(|&b| crate::planet_buildings::values(research, b))
            .filter(|v| v.tag == t)
            .fold(Fixed::ZERO, |a, v| a + v.value)
    };
    let bases = sum("MisBase").trunc() + sum("FireBase").trunc() + sum("FightBas").trunc();
    sum("PlanShld").div_int(10) + Fixed::from_int(bases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piracy_angers_only_above_zero() {
        let bad = [Fixed::ZERO, Fixed::ZERO, Fixed::from_int(3)];
        assert_eq!(unrest(&bad, Fixed::from_int(4)), Some(Fixed::from_int(12)));
        assert_eq!(unrest(&bad, Fixed::ZERO), None);
        assert_eq!(unrest(&bad, Fixed::from_int(-5)), None);
        assert_eq!(
            unrest(&bad, Fixed::from_int(150)),
            Some(Fixed::from_int(297))
        );
    }

    #[test]
    fn only_ships_that_stay_guard_when_built() {
        assert_eq!(built_guard(HullKind::System, 3, 2), 6);
        assert_eq!(built_guard(HullKind::Orbital, 4, 1), 4);
        assert_eq!(built_guard(HullKind::Star, 5, 3), 0);
    }

    /// A task force on an Antaran expedition is off the map, so the star it
    /// left keeps none of its guard (the revolts at Ching, row 9.99). Until network
    /// protocol 110 the port counted it there.
    #[test]
    fn ships_on_an_expedition_do_not_guard_the_star_they_left() {
        let me = EmpireId(1);
        let star = moo3_core::StarId(3);
        let mut s = GameState::new(1, &Default::default());
        s.fleets = Default::default();
        for id in 0..2 {
            let ai = crate::empire::Controller::Ai;
            let mut e = crate::empire::Empire::new(EmpireId(id), String::new(), ai, 0, None);
            e.designs = vec![crate::fleet::Design {
                data: None,
                name: String::new(),
                kind: HullKind::Star,
                mission: 6,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 5,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: Default::default(),
            }];
            s.empires.push(e);
        }
        s.fleets.ships.push(crate::fleet::Ship {
            id: moo3_core::ShipId(0),
            owner: me,
            design: 0,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        let rings = crate::fleet::Rings {
            core: vec![moo3_core::ShipId(0)],
            ..Default::default()
        };
        let tf = crate::fleet::push_task_force(&mut s.fleets, me, star, 4, 0, 0, None, rings);
        assert_eq!(ships(&s, me, 3), Fixed::from_int(5));
        s.fleets.task_forces[tf.0 as usize].expedition = true;
        assert_eq!(ships(&s, me, 3), Fixed::ZERO);
        s.past.expeditions_guard = true;
        assert_eq!(ships(&s, me, 3), Fixed::from_int(5));
    }
}
