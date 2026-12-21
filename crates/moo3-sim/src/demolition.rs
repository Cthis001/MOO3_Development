//! Pulling economy areas down. Order 2 marks an area (area `+0xd`) or
//! takes the mark off; order 103 marks it with a kind to zone in its
//! place (area `+0x30`). A marked area is free room to the zoning checks
//! (region slot 31 with its third argument set) and works on until it
//! goes. When a planet spends (slot 45) it pulls down one thing a turn
//! (`0x6a4580`), paying back `ScrapVal` of its price; a marked area goes
//! with its buildings, and the area it is to make way for is zoned for its
//! region (planet slot 212, `0x6adc50`, which sends order 62).
//!
//! The original's step also scraps buildings marked by orders 25 to 27
//! (building `+0x1e`); the port has no such orders yet, so only marked
//! areas are found. See `docs/reverse-engineering/economy-turn.md`,
//! "Pulling areas down".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x66a260: Area slot 21: remove marked buildings not yet built, sum their Cost.
// - 0x66b530: Government area slot 21: remove the marked buildings, sum their Cost.
// - 0x66b630: Government area slot 23: removes destroyed buildings.

use moo3_core::{EmpireId, Fixed};

use crate::economy::AreaKind;
use crate::modifiers::{Modifiers, Tag};
use crate::system::Planet;

/// Order 2: mark the area in `slot` of `region` to be pulled down (`on`)
/// or take the mark off; the kind to zone in its place goes back to 0.
/// False when there is no area there (the original reads through the
/// missing area).
pub fn mark(planet: &mut Planet, region: u8, slot: u8, on: bool) -> bool {
    let Some(r) = planet.body.regions.get_mut(usize::from(region)) else {
        return false;
    };
    let slot = usize::from(slot);
    if r.areas.0.get(slot).copied().flatten().is_none() {
        return false;
    }
    r.marked[slot] = on.then_some(0);
    true
}

/// Order 103: mark the area in `slot` of `region` to be pulled down and
/// an area of `kind` zoned in its place. The kind is not checked here;
/// one past 7 is never zoned.
pub fn replace(planet: &mut Planet, region: u8, slot: u8, kind: u8) -> bool {
    let Some(r) = planet.body.regions.get_mut(usize::from(region)) else {
        return false;
    };
    let slot = usize::from(slot);
    if r.areas.0.get(slot).copied().flatten().is_none() {
        return false;
    }
    r.marked[slot] = Some(kind);
    true
}

/// What the step reads besides the planet.
pub struct Facts<'a> {
    pub owner: EmpireId,
    /// `BaseCost` by area column.
    pub base_cost: &'a [i64],
    /// The jobs each kind of area offers before its buildings, by code
    /// less 1 ([`crate::economy::jobs`]).
    pub jobs: [Fixed; 8],
    pub research: &'a crate::research::ResearchRules,
    /// `UnitValues` `CostandValue` `ScrapVal`, row 0 (buildings, `0x9c5cd0`).
    pub scrap_value: Fixed,
    /// The planet's modifiers, and the unrest states' (each region's own
    /// `ScrapVal` multiplier comes from its state).
    pub mods: &'a Modifiers,
    pub state_mods: &'a [Modifiers],
}

/// An unrest level of 4 (Revolt) or more: nothing is pulled down there.
const REVOLT: u8 = 4;

/// The `ScrapVal` multipliers.
fn scrap_mul(mods: &Modifiers) -> Fixed {
    mods.mul(Tag::new("ScrapVal"))
}

/// The step of planet slot 45 that pulls one marked area down
/// (`0x6a4580`). Returns the money paid back, which the caller adds to
/// the balance (slot 288), and the region and slot that went.
///
/// When the owner holds every region, the area with the fewest jobs goes
/// (area slot 32: its kind's `PopulationReq` row 0 and its buildings'
/// `Employee` values), the first on a tie, among regions below Revolt.
/// It pays `BaseCost x ScrapVal x` the area's `ScrapVal` multipliers
/// (the planet's and its region's state), truncated. Otherwise only the
/// owner's regions below Revolt count, the area worth the most goes and
/// the planet's multipliers alone count.
pub fn turn(planet: &mut Planet, f: &Facts<'_>) -> (i64, Option<(usize, usize)>) {
    let all_held = planet
        .body
        .regions
        .iter()
        .all(|r| r.holder.unwrap_or(f.owner) == f.owner);
    let base = |kind: AreaKind| {
        kind.column()
            .and_then(|i| f.base_cost.get(i))
            .copied()
            .unwrap_or(0)
    };
    let planet_mul = scrap_mul(f.mods);
    let mut pick: Option<(usize, usize, Fixed)> = None;
    if all_held {
        let mut least = Fixed::from_int(1_000_000);
        for (i, r) in planet.body.regions.iter().enumerate() {
            if r.unrest_state >= REVOLT {
                continue;
            }
            let state_mul = f
                .state_mods
                .get(usize::from(r.unrest_state))
                .map_or(Fixed::ONE, scrap_mul);
            for s in 0..3 {
                let (Some(kind), Some(_)) = (r.areas.0[s], r.marked[s]) else {
                    continue;
                };
                let staff = f.jobs[usize::from(kind.code()) - 1]
                    + crate::planet_buildings::jobs(f.research, &r.area_buildings[s]);
                if staff < least {
                    least = staff;
                    pick = Some((i, s, f.scrap_value * planet_mul * state_mul));
                }
            }
        }
    } else {
        let rate = f.scrap_value * planet_mul;
        let mut most = Fixed::ZERO;
        for (i, r) in planet.body.regions.iter().enumerate() {
            if r.holder.unwrap_or(f.owner) != f.owner || r.unrest_state >= REVOLT {
                continue;
            }
            for s in 0..3 {
                let (Some(kind), Some(_)) = (r.areas.0[s], r.marked[s]) else {
                    continue;
                };
                let worth = Fixed::from_int(base(kind)) * rate;
                if worth > most {
                    most = worth;
                    pick = Some((i, s, rate));
                }
            }
        }
    }
    let Some((region, slot, rate)) = pick else {
        return (0, None);
    };
    let r = &planet.body.regions[region];
    let (Some(kind), Some(next)) = (r.areas.0[slot], r.marked[slot]) else {
        return (0, None);
    };
    let paid = (Fixed::from_int(base(kind)) * rate).trunc();
    crate::planet_buildings::remove_area(planet, region, slot);
    if next != 0 {
        if let Some(place) = crate::zoning::free_place(planet) {
            crate::zoning::plan(planet, place as u8, next, region as u8, true);
        }
    }
    (paid, Some((region, slot)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::Areas;

    const COSTS: [i64; 8] = [100, 200, 300, 400, 500, 600, 700, 800];

    fn facts(mods: &Modifiers) -> Facts<'_> {
        Facts {
            owner: EmpireId(0),
            base_cost: &COSTS,
            jobs: [Fixed::ZERO; 8],
            research: Box::leak(Box::default()),
            scrap_value: Fixed::from_raw(Fixed::ONE.raw() / 2),
            mods,
            state_mods: &[],
        }
    }

    #[test]
    fn a_marked_area_goes_and_its_replacement_is_zoned() {
        let mods = Modifiers::default();
        let mut p = crate::zoning::tests::planet(2);
        p.owner = Some(EmpireId(0));
        p.body.regions[0].areas = Areas([Some(AreaKind::Farm), Some(AreaKind::Mine), None]);
        p.body.regions[1].areas = Areas([Some(AreaKind::Industry), None, None]);
        // Nothing marked: nothing goes.
        assert_eq!(turn(&mut p, &facts(&mods)), (0, None));
        assert!(!mark(&mut p, 1, 1, true));
        assert!(mark(&mut p, 0, 0, true));
        assert!(replace(&mut p, 1, 0, 4));
        // One a turn: the first marked, the farm (no jobs either way).
        assert_eq!(turn(&mut p, &facts(&mods)), (50, Some((0, 0))));
        assert_eq!(
            p.body.regions[0].areas,
            Areas([Some(AreaKind::Mine), None, None])
        );
        assert_eq!(p.body.regions[0].marked, [None; 3]);
        // Then the factory, with research zoned for its region.
        assert_eq!(turn(&mut p, &facts(&mods)), (150, Some((1, 0))));
        assert_eq!(p.body.regions[1].areas, Areas::default());
        let z = crate::zoning::get(&p, 0);
        assert_eq!((z.kind, z.region, z.asked), (4, 1, true));
        // Taking a mark off keeps the area.
        assert!(mark(&mut p, 0, 0, true));
        assert!(mark(&mut p, 0, 0, false));
        assert_eq!(turn(&mut p, &facts(&mods)), (0, None));
    }
}
