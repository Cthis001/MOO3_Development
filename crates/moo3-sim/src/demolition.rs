//! Pulling economy areas and buildings down. Order 2 marks an area (area `+0xd`) or
//! takes the mark off; order 103 marks it with a kind to zone in its
//! place (area `+0x30`). A marked area is free room to the zoning checks
//! (region slot 31 with its third argument set) and works on until it
//! goes. When a planet spends (slot 45) it pulls down one thing a turn
//! (`0x6a4580`), paying back `ScrapVal` of its price; a marked area goes
//! with its buildings, and the area it is to make way for is zoned for its
//! region (planet slot 212, `0x6adc50`, which sends order 62).
//!
//! Orders 25 to 27 mark single buildings (building `+0x1e`,
//! [`Condemned`]). Those of one place go together: the planet's, a
//! region's own or an area's. See
//! `docs/reverse-engineering/economy-turn.md`, "Pulling areas down".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x66a260: Area slot 21: remove marked buildings not yet built, sum their Cost.
// - 0x66b530: Government area slot 21: remove the marked buildings, sum their Cost.
// - 0x66b630: Government area slot 23: removes destroyed buildings.
// - 0x6645d0: Marks a building or an area's buildings destroyed, or takes the first one.
// - 0x66a350: Marks a building or an area's buildings destroyed, or takes the first one.
// - 0x66a3a0: Marks a building or an area's buildings destroyed, or takes the first one.

use moo3_core::{EmpireId, Fixed};

use crate::economy::AreaKind;
use crate::modifiers::{Modifiers, Tag};
use crate::planet_buildings::{costs, jobs};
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

/// No region, or no area, in a [`Condemned`].
pub const NOWHERE: u8 = 0xff;

/// A building marked to be pulled down (building `+0x1e`). Two of a kind
/// in one place are one and the same, so a mark names no more than that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Condemned {
    /// Its region, or [`NOWHERE`] for one of the planet's own.
    pub region: u8,
    /// The area slot it stands in, or [`NOWHERE`].
    pub slot: u8,
    pub id: Tag,
}

/// The buildings of one place.
fn standing(planet: &mut Planet, region: u8, slot: u8) -> Option<&mut Vec<Tag>> {
    if region == NOWHERE {
        return Some(&mut planet.buildings);
    }
    let r = planet.body.regions.get_mut(usize::from(region))?;
    if slot == NOWHERE {
        return Some(&mut r.buildings);
    }
    r.area_buildings.get_mut(usize::from(slot))
}

/// Orders 25 to 27 (`0x6a6260`): mark the first building like `at` that
/// has no mark, or take the mark off the first that has one. False when
/// there is none.
pub fn mark_building(planet: &mut Planet, at: Condemned, on: bool) -> bool {
    let here = standing(planet, at.region, at.slot);
    let here = here.map_or(0, |b| b.iter().filter(|&&b| b == at.id).count());
    let marked = planet.condemned.iter().filter(|&&c| c == at).count();
    if on {
        let free = marked < here;
        if free {
            planet.condemned.push(at);
        }
        return free;
    }
    let found = planet.condemned.iter().position(|&c| c == at);
    found.map(|i| planet.condemned.remove(i)).is_some()
}

/// The marks of an area that is gone go with it, and those of the second
/// general area move up with that area.
pub(crate) fn area_gone(planet: &mut Planet, region: usize, slot: usize) {
    let here =
        |c: &Condemned, s: usize| usize::from(c.region) == region && usize::from(c.slot) == s;
    planet.condemned.retain(|c| !here(c, slot));
    if slot == 0 {
        for c in planet.condemned.iter_mut().filter(|c| here(c, 1)) {
            c.slot = 0;
        }
    }
}

/// Drops the marks of buildings that something else took.
fn forget_the_gone(planet: &mut Planet) {
    let marks = std::mem::take(&mut planet.condemned);
    for at in marks {
        mark_building(planet, at, true);
    }
}

/// The marked buildings of one place.
fn marked(planet: &Planet, region: u8, slot: u8) -> Vec<Tag> {
    let here = |c: &&Condemned| c.region == region && c.slot == slot;
    planet.condemned.iter().filter(here).map(|c| c.id).collect()
}

/// Takes the marked buildings of one place away.
fn clear(planet: &mut Planet, region: u8, slot: u8, ids: &[Tag]) {
    if let Some(list) = standing(planet, region, slot) {
        for id in ids {
            if let Some(i) = list.iter().position(|b| b == id) {
                list.remove(i);
            }
        }
    }
    planet
        .condemned
        .retain(|c| c.region != region || c.slot != slot);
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

/// The step of planet slot 45 that pulls what is marked in one place down
/// (`0x6a4580`). Returns the money paid back, which the caller adds to
/// the balance (slot 288), and the region and slot of the place, with
/// [`NOWHERE`] as in [`Condemned`].
///
/// A place is the planet's own buildings, a region's own or an area. When
/// the owner holds every region, the one with the fewest jobs goes: the
/// `Employee` values of its marked buildings, or for a marked area its
/// kind's `PopulationReq` row 0 and all its buildings' (area slot 32). The
/// first wins a tie, and only regions below Revolt count. A region's own
/// buildings do not lower the bar for what comes after them, as in the
/// original, so a later place with more jobs may go before them. What goes
/// pays its `Cost`, and a marked area its `BaseCost`, times `ScrapVal` and the place's
/// `ScrapVal` multipliers (the planet's and the region's state), each
/// truncated.
///
/// Otherwise the planet's buildings go first if they are worth anything;
/// then the owner's regions below Revolt count, the place worth the most
/// goes and the planet's multipliers alone count.
pub fn turn(planet: &mut Planet, f: &Facts<'_>) -> (i64, Option<(u8, u8)>) {
    forget_the_gone(planet);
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
    let planet_rate = f.scrap_value * scrap_mul(f.mods);
    let mut pick: Option<(u8, u8, Fixed)> = None;
    let own = marked(planet, NOWHERE, NOWHERE);
    if all_held {
        let mut least = Fixed::from_int(1_000_000);
        if !own.is_empty() && jobs(f.research, &own) < least {
            least = jobs(f.research, &own);
            pick = Some((NOWHERE, NOWHERE, planet_rate));
        }
        for (i, r) in (0u8..).zip(&planet.body.regions) {
            if r.unrest_state >= REVOLT {
                continue;
            }
            let state_mul = f
                .state_mods
                .get(usize::from(r.unrest_state))
                .map_or(Fixed::ONE, scrap_mul);
            let rate = planet_rate * state_mul;
            let own = marked(planet, i, NOWHERE);
            if !own.is_empty() && jobs(f.research, &own) < least {
                pick = Some((i, NOWHERE, rate));
            }
            for (s, slot) in (0u8..3).enumerate() {
                let Some(kind) = r.areas.0[s] else { continue };
                let staff = if r.marked[s].is_some() {
                    f.jobs[usize::from(kind.code()) - 1] + jobs(f.research, &r.area_buildings[s])
                } else {
                    let some = marked(planet, i, slot);
                    if some.is_empty() {
                        continue;
                    }
                    jobs(f.research, &some)
                };
                if staff < least {
                    least = staff;
                    pick = Some((i, slot, rate));
                }
            }
        }
    } else {
        let worth = |ids: &[Tag]| costs(f.research, ids) * planet_rate;
        if worth(&own) > Fixed::ZERO {
            pick = Some((NOWHERE, NOWHERE, planet_rate));
        }
        let mut most = Fixed::ZERO;
        for (i, r) in (0u8..).zip(&planet.body.regions) {
            if pick.is_some_and(|p| p.0 == NOWHERE)
                || r.holder.unwrap_or(f.owner) != f.owner
                || r.unrest_state >= REVOLT
            {
                continue;
            }
            let value = worth(&marked(planet, i, NOWHERE));
            if value > most {
                most = value;
                pick = Some((i, NOWHERE, planet_rate));
            }
            for (s, slot) in (0u8..3).enumerate() {
                let Some(kind) = r.areas.0[s] else { continue };
                let mut value = worth(&marked(planet, i, slot));
                if r.marked[s].is_some() {
                    value += Fixed::from_int(base(kind)) * planet_rate;
                }
                if value > most {
                    most = value;
                    pick = Some((i, slot, planet_rate));
                }
            }
        }
    }
    let Some((region, slot, rate)) = pick else {
        return (0, None);
    };
    let ids = marked(planet, region, slot);
    let mut paid = (costs(f.research, &ids) * rate).trunc();
    clear(planet, region, slot, &ids);
    if slot != NOWHERE {
        let (i, s) = (usize::from(region), usize::from(slot));
        let r = &planet.body.regions[i];
        if let (Some(kind), Some(next)) = (r.areas.0[s], r.marked[s]) {
            paid += (Fixed::from_int(base(kind)) * rate).trunc();
            crate::planet_buildings::remove_area(planet, i, s);
            if next != 0 {
                if let Some(place) = crate::zoning::free_place(planet) {
                    crate::zoning::plan(planet, place as u8, next, region, true);
                }
            }
        }
    }
    (paid, Some((region, slot)))
}

/// The planet stops being its system's main one, as a system seat is
/// finished on another (planet slot 320, `0x6a53e0`). It gives up the first
/// system seat of each government area, for its `Cost` times `ScrapVal` and
/// the region's `ScrapVal` multipliers, whoever holds the region; and one
/// building of its own list for each technology in `known`, its owner's
/// finished ones with the `System` tag, for the whole `Cost`. Returns the
/// money, truncated once, which goes to its balance.
pub fn give_up_seat(planet: &mut Planet, f: &Facts<'_>, known: &[Tag]) -> i64 {
    let seat = crate::planet_buildings::SYSTEM_SEAT;
    let mut paid = Fixed::ZERO;
    for r in &mut planet.body.regions {
        let state = f.state_mods.get(usize::from(r.unrest_state));
        let own = crate::planet_buildings::region_modifiers(f.research, r, f.mods, state);
        let rate = f.scrap_value * scrap_mul(own.as_ref().unwrap_or(f.mods));
        for s in 0..2 {
            if r.areas.0[s] != Some(AreaKind::Government) {
                continue;
            }
            if let Some(i) = r.area_buildings[s].iter().position(|b| *b == seat) {
                r.area_buildings[s].remove(i);
                paid += costs(f.research, &[seat]) * rate;
            }
        }
    }
    for id in known {
        if let Some(i) = planet.buildings.iter().position(|b| b == id) {
            planet.buildings.remove(i);
            paid += costs(f.research, &[*id]);
        }
    }
    forget_the_gone(planet);
    paid.trunc()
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

    /// Buildings marked by orders 25 to 27 go a place at a time, the one
    /// with the fewest jobs first, and pay back half their cost.
    #[test]
    fn marked_buildings_go_a_place_at_a_time() {
        use crate::modifiers::Entry;
        use crate::planet_buildings::tests::app;
        let set = |tag: &str, v: i64| Entry {
            tag: Tag::new(tag),
            op: crate::modifiers::Combine::Set,
            value: Fixed::from_int(v),
        };
        let apps = [("Lab", 41, 2), ("Shed", 7, 3), ("Yard", 90, 4)];
        let apps = apps
            .map(|(id, cost, staff)| app(id, 1, vec![set("Cost", cost), set("Employee", staff)]));
        let rules = crate::research::ResearchRules {
            applications: apps.into(),
            ..Default::default()
        };
        let mods = Modifiers::default();
        let mut f = facts(&mods);
        f.research = &rules;
        let [yard, lab, shed] = ["Yard", "Lab", "Shed"].map(Tag::new);
        let mut p = crate::zoning::tests::planet(2);
        p.owner = Some(EmpireId(0));
        p.buildings = vec![yard, yard];
        p.body.regions[0].buildings = vec![shed];
        p.body.regions[1].areas = Areas([Some(AreaKind::Farm), Some(AreaKind::Mine), None]);
        p.body.regions[1].area_buildings[1] = vec![lab, shed];
        let at = |region, slot, id| Condemned { region, slot, id };
        // One mark for each building there, and none where there is none.
        assert!(mark_building(&mut p, at(NOWHERE, NOWHERE, yard), true));
        assert!(!mark_building(&mut p, at(NOWHERE, NOWHERE, lab), true));
        assert!(!mark_building(&mut p, at(1, 0, lab), true));
        assert!(mark_building(&mut p, at(1, 1, lab), true));
        assert!(!mark_building(&mut p, at(1, 1, lab), true));
        let before = p.clone();
        // The laboratory has fewer jobs than the yard; the shed beside it
        // stays.
        assert_eq!(turn(&mut p, &f), (20, Some((1, 1))));
        assert_eq!(p.body.regions[1].area_buildings[1], vec![shed]);
        assert_eq!(turn(&mut p, &f), (45, Some((NOWHERE, NOWHERE))));
        assert_eq!(p.buildings, vec![yard]);
        assert_eq!(turn(&mut p, &f), (0, None));
        // The mark moves with its area, and pays beside the area's price.
        let mut p = before.clone();
        assert!(mark(&mut p, 1, 0, true));
        assert_eq!(turn(&mut p, &f).1, Some((1, 0)));
        assert_eq!(p.condemned[1], at(1, 0, lab));
        assert!(mark(&mut p, 1, 0, true));
        assert_eq!(turn(&mut p, &f), (45, Some((NOWHERE, NOWHERE))));
        assert_eq!(turn(&mut p, &f), (20 + 100, Some((1, 0))));
        assert!(p.condemned.is_empty());
        // With an invader on the planet its own buildings go first, then
        // the dearest place in the owner's regions.
        let mut p = before.clone();
        p.body.regions[0].holder = Some(EmpireId(3));
        assert_eq!(turn(&mut p, &f).1, Some((NOWHERE, NOWHERE)));
        assert_eq!(turn(&mut p, &f).1, Some((1, 1)));
        // A mark whose building burned down is forgotten, and one taken
        // off lets the building stand.
        let mut p = before;
        p.buildings.clear();
        assert!(mark_building(&mut p, at(1, 1, lab), false));
        assert!(!mark_building(&mut p, at(1, 1, lab), false));
        assert_eq!(turn(&mut p, &f), (0, None));
        assert!(p.condemned.is_empty());
    }
}
