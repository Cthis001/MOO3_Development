//! The capital check (`0x6549d0`, `0x61de70`), at the end of every turn
//! for every empire: when its capital is no longer its own, another of
//! its planets becomes the capital. See `docs/reverse-engineering/ai.md`,
//! "The capital check".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x675d10: Empire slot 14: on a new seat of government, sums the old capital's ImpeSeat and moves
//   it (slot 341).
// - 0x666680: Which system or planet is the capital's or the main one.
// - 0x6666d0: Which system or planet is the capital's or the main one.
// - 0x6d9d00: A system's seat of government passing to another planet.
// - 0x6d9d30: A system's seat of government passing to another planet.

use moo3_core::{EmpireId, Fixed, StarId};

use crate::economy::AreaKind;
use crate::state::GameState;
use crate::system::Planet;

/// What the check reads about one of the empire's planets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub star: StarId,
    pub orbit: u8,
    /// It is its system's main planet (system `+0x1c`).
    pub main: bool,
    /// Its people (planet slot 19 kind 0).
    pub people: Fixed,
    /// Planet slot 300 (`0x6a6420`): on a border (see [`border`]), outside
    /// the old capital's system, and worth at most 250.
    pub border: bool,
    /// Its value (`+0x168`, [`crate::planet_value`]).
    pub value: u32,
    /// Its regions' worst unrest state (`+0x14c`, set by `0x699630`).
    pub worst_state: u8,
    /// It has a government area (planet slot 226 with type 5).
    pub government: bool,
    /// A region has room for another area (planet slot `0x438(0, 0, 1)`,
    /// region slot `0x7c`). The original also counts areas queued for the
    /// region; the port's queued areas have no region yet.
    pub room: bool,
}

/// A main planet with more than 5 people scores `2 × people`, `+10` when
/// not on a border, `+ value / 100`, `- 10 ×` its worst unrest state.
pub fn score(c: &Candidate) -> Option<Fixed> {
    if !c.main || c.people <= Fixed::from_int(5) {
        return None;
    }
    let mut s = c.people * Fixed::from_int(2);
    if !c.border {
        s += Fixed::from_int(10);
    }
    s += Fixed::from_int(i64::from(c.value / 100));
    s -= Fixed::from_int(10 * i64::from(c.worst_state));
    Some(s)
}

/// The new capital: the best score above 0, taken only when the planet
/// has a government area or room for one; the first planet when none is.
/// `None` with no planets.
pub fn choose(candidates: &[Candidate]) -> Option<(StarId, u8)> {
    let first = candidates.first()?;
    let mut best = Fixed::ZERO;
    let mut pick = first;
    for c in candidates {
        let Some(s) = score(c) else { continue };
        if s > best && (c.government || c.room) {
            best = s;
            pick = c;
        }
    }
    Some((pick.star, pick.orbit))
}

/// `0x6a6320`: whether a star is on a border for `empire`: more than one
/// empire holds planets or regions there, or at a star one link away (a
/// lane, an off-road link or a wormhole), or one other empire alone does
/// there.
///
/// The original counts each star's list of empires with a system there
/// (`tStar +0x130`, one `tSystemImp` each), which an empire gets with its
/// first planet or region at the star (`0x6761d0`, `0x6bcc08`, `0x69cd84`):
/// people of its settled on a planet nobody owns, or regions it took on
/// another's.
pub fn border(state: &GameState, star: StarId, empire: EmpireId) -> bool {
    let owners = |s: StarId| -> Vec<EmpireId> {
        let mut v: Vec<EmpireId> = state
            .galaxy
            .systems
            .get(s.0 as usize)
            .and_then(Option::as_ref)
            .map_or_else(Vec::new, |sys| {
                sys.planets
                    .iter()
                    .flat_map(|p| {
                        let regions = p.body.regions.iter().map(|r| r.holder);
                        std::iter::once(p.owner).chain(regions)
                    })
                    .flatten()
                    .collect()
            });
        v.sort_unstable_by_key(|e| e.0);
        v.dedup();
        v
    };
    if owners(star).len() > 1 {
        return true;
    }
    // The star's links (`+0x48`): lanes, off-road links and wormholes.
    let g = &state.galaxy;
    let links = g.lanes.iter().chain(&g.offroad).map(|l| (l.from, l.to));
    for (a, b) in links.chain(g.wormholes.iter().map(|w| (w.a, w.b))) {
        let other = if a == star {
            b
        } else if b == star {
            a
        } else {
            continue;
        };
        let o = owners(other);
        if o.len() > 1 || (o.len() == 1 && o[0] != empire) {
            return true;
        }
    }
    false
}

/// Whether a region has a general slot left once the places planned for it
/// and not built are taken off (planet slot `0x438(0, 0, 1)`, region slot
/// `0x7c`, `0x6bc6e0`).
fn room(p: &Planet) -> bool {
    p.body.regions.iter().enumerate().any(|(i, r)| {
        let free = r.areas.0[..2].iter().filter(|a| a.is_none()).count();
        free > crate::zoning::planned_in(&p.zones, i)
    })
}

fn candidate(
    state: &GameState,
    values: &crate::planet_value::Valuer<'_>,
    empire: EmpireId,
    old: Option<StarId>,
    star: usize,
    main: Option<u8>,
    p: &Planet,
) -> Candidate {
    let s = StarId(star as u32);
    let value = values.value(star, p).total();
    let regions = &p.body.regions;
    Candidate {
        star: s,
        orbit: p.orbit,
        main: main == Some(p.orbit),
        people: regions.iter().fold(Fixed::ZERO, |a, r| a + r.population),
        border: old != Some(s) && value <= 250 && border(state, s, empire),
        value,
        worst_state: regions.iter().map(|r| r.unrest_state).max().unwrap_or(0),
        government: regions
            .iter()
            .any(|r| r.areas.0[..2].contains(&Some(AreaKind::Government))),
        room: room(p),
    }
}

/// The checks for every living empire: a new capital for each whose
/// capital is not its own. Returns the moves as `(empire, star, orbit)`.
/// (An empire with no planets is left to the turn's deaths.)
pub fn moves(state: &GameState) -> Vec<(usize, StarId, u8)> {
    let mut out = Vec::new();
    for (i, e) in state.empires.iter().enumerate().filter(|(_, e)| e.alive) {
        let held = e.home.zip(e.capital).is_some_and(|(s, o)| {
            state
                .galaxy
                .systems
                .get(s.0 as usize)
                .and_then(Option::as_ref)
                .and_then(|sys| sys.planets.iter().find(|p| p.orbit == o))
                .is_some_and(|p| p.owner == Some(e.id))
        });
        if held {
            continue;
        }
        let mut list = Vec::new();
        let values = crate::planet_value::Valuer::new(state);
        for (star, system) in state.galaxy.systems.iter().enumerate() {
            let Some(system) = system else { continue };
            let main = crate::ai::main_planet(e, star, system);
            for p in system.planets.iter().filter(|p| p.owner == Some(e.id)) {
                list.push(candidate(state, &values, e.id, e.home, star, main, p));
            }
        }
        if let Some((star, orbit)) = choose(&list) {
            out.push((i, star, orbit));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(orbit: u8, people: i64) -> Candidate {
        Candidate {
            star: StarId(1),
            orbit,
            main: true,
            people: Fixed::from_int(people),
            border: false,
            value: 0,
            worst_state: 0,
            government: false,
            room: true,
        }
    }

    #[test]
    fn an_empire_with_only_a_region_makes_a_border() {
        use crate::planet_buildings::tests::{planet, region};
        let mut state = crate::GameState::new(1, &Default::default());
        let (me, other) = (EmpireId(1), EmpireId(2));
        let (from, to) = (StarId(0), StarId(1));
        state.galaxy.lanes = vec![crate::lanes::Lane { from, to, level: 0 }];
        let system = crate::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star: crate::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: Fixed::ONE,
                mass: Fixed::ONE,
                radius: Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: vec![planet(vec![region([None; 3], 0)])],
        };
        state.galaxy.systems = vec![None, Some(system)].into();
        let mut hold = |owner, holder| {
            let planet = &mut state.galaxy.systems[1].as_mut().unwrap().planets[0];
            planet.owner = owner;
            planet.body.regions[0].holder = holder;
            border(&state, from, me)
        };
        assert!(!hold(None, None));
        assert!(!hold(Some(me), None));
        assert!(!hold(None, Some(me)));
        assert!(hold(None, Some(other)));
        assert!(hold(Some(me), Some(other)));
    }

    #[test]
    fn planned_places_use_up_a_regions_room() {
        use crate::planet_buildings::tests::{planet, region};
        let farm = Some(AreaKind::Farm);
        let mut p = planet(vec![region([farm, None, None], 0)]);
        assert!(room(&p));
        assert!(crate::zoning::plan(&mut p, 1, 3, 0, false));
        assert!(!room(&p));
        assert!(crate::zoning::set_state(&mut p, 1, crate::zoning::BUILT));
        assert!(room(&p));
    }

    #[test]
    fn scores_people_border_value_and_unrest() {
        let mut a = c(1, 8);
        assert_eq!(score(&a), Some(Fixed::from_int(26)));
        a.border = true;
        a.value = 450;
        a.worst_state = 2;
        assert_eq!(score(&a), Some(Fixed::from_int(16 + 4 - 20)));
        assert_eq!(score(&c(1, 5)), None);
        let mut m = c(1, 9);
        m.main = false;
        assert_eq!(score(&m), None);
    }

    #[test]
    fn the_best_with_room_or_government_wins() {
        let mut full = c(2, 20);
        full.room = false;
        let list = [c(1, 6), full, c(3, 9)];
        assert_eq!(choose(&list), Some((StarId(1), 3)));
        let mut seat = full;
        seat.government = true;
        assert_eq!(choose(&[c(1, 6), seat]), Some((StarId(1), 2)));
        // Nothing scores: the first planet.
        let small = [c(4, 1), c(5, 2)];
        assert_eq!(choose(&small), Some((StarId(1), 4)));
        assert_eq!(choose(&[]), None);
    }
}
