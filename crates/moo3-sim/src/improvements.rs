//! A planet's improvement queue (colony queue 0) and where a finished
//! economy area goes. See `docs/reverse-engineering/economy-turn.md`
//! (pass 60).
//!
//! Economy areas (queue item type 2) are here; buildings, the other items
//! of queue 0, are in `crate::planet_buildings`.

use moo3_core::Fixed;
use moo3_data::rules::PlacementWeights;

use crate::economy::{AreaKind, Areas};
use crate::modifiers::{Modifiers, Tag};
use crate::shipyard::BuildItem;

/// An area takes at least this many turns (`0x664a70`, type 2).
pub const MIN_TURNS: i64 = 2;

/// An order for an economy area of `kind` (`0x664a70`, type 2): the
/// area's `BaseCost` plus the owner's `mBuildAU` additions, times its
/// multipliers, as for a ship (see [`crate::shipyard::ship_cost`]). `base_cost` is `DEATables`' `BaseCost` row. The item's `design`
/// is the area code.
pub fn area_order(base_cost: &[i64], kind: AreaKind, add: Fixed, mul: Fixed) -> BuildItem {
    let i = usize::from(kind.code()) - 1;
    let base = base_cost.get(i).copied().unwrap_or(0);
    BuildItem {
        design: u16::from(kind.code()),
        count: 1,
        cost: crate::shipyard::ship_cost(Fixed::from_int(base), add, mul),
        min_turns: MIN_TURNS,
        turns: 0,
        progress: 0,
        building: None,
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    }
}

/// What the score reads about one region.
#[derive(Debug, Clone)]
pub struct RegionFacts {
    /// Region slot 11 (`0x2c`).
    pub population: Fixed,
    /// Region slot 15 (`0x3c`): what it holds for the owner's race.
    pub max_population: Fixed,
    /// What a full farm and mine would give here (`0x66b0c0`,
    /// `0x66e080`).
    pub food: Fixed,
    pub minerals: Fixed,
    /// The region's unrest score (`+0x20`, slot 4).
    pub unrest: Fixed,
    /// An invader holds it, so nothing new goes here
    /// ([`crate::system::Region::held_by`]).
    pub taken: bool,
    /// Farms reach the planet's climate for those who live here (region slot
    /// `0xd4`, `0x6c04e0`).
    pub farms: bool,
    pub areas: Areas,
    /// The region's modifiers (slot 42, `0x6c01c0`).
    pub mods: Modifiers,
    /// The score's sums of `mods` by group, worked out at the first score
    /// and kept, since a region is scored for every kind of area and
    /// building. Leave it empty (`Default`) when making the facts.
    pub sums: std::cell::OnceCell<GroupSums>,
    /// The region's score for each kind of area (by code), worked out
    /// once with the game's placement weights ([`placement_score`]). Leave
    /// it empty too.
    pub scores: [std::cell::OnceCell<Fixed>; 9],
}

/// [`score`] with the game's placement weights, kept in the facts: a
/// region is scored for the same kind again for every building of that
/// kind. Only for the one set of weights the facts are scored with.
pub fn placement_score(w: &PlacementWeights, kind: AreaKind, f: &RegionFacts) -> Fixed {
    match f.scores.get(usize::from(kind.code())) {
        Some(cell) => *cell.get_or_init(|| score(w, kind, f)),
        None => score(w, kind, f),
    }
}

/// What [`score`] reads from a region's modifiers: each group's add and
/// multiply sums.
pub type GroupSums = ([Fixed; 6], [Fixed; 6]);

fn group_sums(mods: &Modifiers) -> GroupSums {
    let mut add = [Fixed::ZERO; 6];
    let mut mul = [Fixed::ONE; 6];
    for (g, tags) in GROUPS.iter().enumerate() {
        for t in tags.iter() {
            let tag = Tag::new(t);
            add[g] += mods.add(tag);
            mul[g] = mul[g] * mods.mul(tag);
        }
    }
    (add, mul)
}

/// The modifier tags the score sums, by group: industry, research,
/// recreation, government, military, spaceport.
const GROUPS: [&[&str]; 6] = [
    &["ManufCap", "ManufEff", "ManuCapB", "CraftsMa"],
    &["ReseaCap", "ReseaEff"],
    &["RecCap", "RecEff"],
    &["GovCap", "GovEff", "CorrCap"],
    &["MilCap", "MilEff"],
    &["SPortCap", "SPortEff"],
];
const INDUSTRY: usize = 0;
const RESEARCH: usize = 1;
const RECREATION: usize = 2;
const GOVERNMENT: usize = 3;
const MILITARY: usize = 4;
const SPACEPORT: usize = 5;

fn count(areas: &Areas, kind: AreaKind) -> usize {
    areas.iter().filter(|&k| k == kind).count()
}

/// How well a region suits a new area of `kind` (`0x64fa40`).
///
/// The score starts at `BaseValue`. Farms add `food² + food` (or lose 50
/// when `food²` is under 1) and lose `minerals²`; mines the other way
/// round; every other kind loses `food + minerals`. A government area
/// loses 100 where there is one already, a military area gains the
/// region's unrest, and a spaceport gains twice `IncrementSize` where
/// there is a recreation area (else loses it) plus `IncrementSize` times
/// the share of the region's room that is filled.
///
/// Each group of modifier tags sums its additions and multiplies its
/// multipliers. The kind's own group (none for farms and mines;
/// recreation and spaceports share theirs) adds 20 times its sum, and
/// its product `p` adds `20p²` above 1 or takes `60 - 40p²` below 1. The
/// other groups (the spaceport's only for those two) take 10 times their
/// sums, and their product `q` takes `10q` above 1 or adds `10 - 5q`
/// below 1.
pub fn score(w: &PlacementWeights, kind: AreaKind, f: &RegionFacts) -> Fixed {
    let mut s = Fixed::from_int(w.base);
    let food2 = f.food * f.food;
    let min2 = f.minerals * f.minerals;
    let (add, mul) = *f.sums.get_or_init(|| group_sums(&f.mods));
    let ratio = if f.population > Fixed::ZERO {
        f.population
            .checked_div(f.max_population)
            .unwrap_or(Fixed::ZERO)
    } else {
        Fixed::ZERO
    };
    let others = |own: &[usize]| {
        let gs = (0..SPACEPORT).filter(|g| !own.contains(g));
        let a = gs.clone().fold(Fixed::ZERO, |a, g| a + add[g]);
        let m = gs.fold(Fixed::ONE, |m, g| m * mul[g]);
        (a, m)
    };
    let own = |g: usize| (add[g], mul[g]);
    let (own_add, own_mul, other_add, other_mul) = match kind {
        AreaKind::Farm | AreaKind::Mine => {
            let (mine, other) = if kind == AreaKind::Farm {
                ((food2, f.food), min2)
            } else {
                ((min2, f.minerals), food2)
            };
            s -= other;
            if mine.0 >= Fixed::ONE {
                s += mine.0 + mine.1;
            } else {
                s -= Fixed::from_int(50);
            }
            let (a, m) = others(&[]);
            (Fixed::ZERO, Fixed::ONE, a, m)
        }
        AreaKind::Recreation | AreaKind::Spaceport => {
            s -= f.food;
            s -= f.minerals;
            if kind == AreaKind::Spaceport {
                let step = Fixed::from_int(w.increment);
                if count(&f.areas, AreaKind::Recreation) > 0 {
                    s += step * Fixed::from_int(2);
                } else {
                    s -= step;
                }
                s += ratio * step;
            }
            let (a, m) = others(&[RECREATION]);
            (
                add[RECREATION] + add[SPACEPORT],
                mul[RECREATION] * mul[SPACEPORT],
                a,
                m,
            )
        }
        _ => {
            s -= f.food;
            s -= f.minerals;
            let g = match kind {
                AreaKind::Industry => INDUSTRY,
                AreaKind::Research => RESEARCH,
                AreaKind::Government => GOVERNMENT,
                _ => MILITARY,
            };
            if kind == AreaKind::Government && count(&f.areas, AreaKind::Government) > 0 {
                s -= Fixed::from_int(100);
            }
            if kind == AreaKind::Military {
                s += f.unrest;
            }
            let (a, m) = own(g);
            let (oa, om) = others(&[g]);
            (a, m, oa, om)
        }
    };
    s += own_add * Fixed::from_int(20);
    s -= other_add * Fixed::from_int(10);
    if own_mul > Fixed::ONE {
        s += Fixed::from_int(20) * own_mul * own_mul;
    } else if own_mul < Fixed::ONE {
        s -= Fixed::from_int(60) - Fixed::from_int(40) * own_mul * own_mul;
    }
    if other_mul > Fixed::ONE {
        s -= Fixed::from_int(10) * other_mul;
    } else if other_mul < Fixed::ONE {
        s += Fixed::from_int(10) - Fixed::from_int(5) * other_mul;
    }
    s
}

/// Whether `areas` has room for `kind`: the spaceport slot for a
/// spaceport, else a general slot (region slot `0x7c`, `0x6bc6e0`, with
/// no pending requests).
pub fn has_room(areas: &Areas, kind: AreaKind) -> bool {
    let mut a = *areas;
    a.add(i64::from(kind.code()))
}

/// The region a new area of `kind` goes to (`0x651800`, with no request
/// list and not counting planned places): of the regions with room, the
/// best score above -10000; the first wins a tie. A spaceport needs the
/// empire's `SpcePort` (empire slot `0x360`) and a region with at least
/// the spaceport's `Required` people (`0x6696a0`): `spaceports` is that
/// number, `None` without the technology; a farm needs farms to reach the
/// climate for the region's people ([`RegionFacts::farms`]).
pub fn pick_region(
    w: &PlacementWeights,
    kind: AreaKind,
    regions: &[RegionFacts],
    spaceports: Option<Fixed>,
) -> Option<usize> {
    pick_place(w, kind, regions, spaceports, &[], None).map(|(r, _)| r)
}

/// `0x651800` in full. Without `asked` (`0x6517e0`), a region's general
/// slots also lose its places planned and not yet built (`zones`, region
/// slot `0x7c` asked to count them). With `asked`, the regions of those
/// places only, and the planned places are not counted; the second
/// value is then the first of `asked` in the chosen region.
pub fn pick_place(
    w: &PlacementWeights,
    kind: AreaKind,
    regions: &[RegionFacts],
    spaceports: Option<Fixed>,
    zones: &[crate::zoning::Zone],
    asked: Option<&[u8]>,
) -> Option<(usize, Option<usize>)> {
    if kind == AreaKind::Spaceport && spaceports.is_none() {
        return None;
    }
    let mut best = Fixed::from_int(-10000);
    let mut pick = None;
    for (i, r) in regions.iter().enumerate() {
        let at = match asked {
            Some(list) => match list.iter().position(|&g| usize::from(g) == i) {
                Some(j) => Some(j),
                None => continue,
            },
            None => None,
        };
        let planned = if asked.is_none() {
            crate::zoning::planned_in(zones, i)
        } else {
            0
        };
        if r.taken || !room_planned(&r.areas, kind, planned) {
            continue;
        }
        if kind == AreaKind::Spaceport && spaceports.is_some_and(|p| r.population < p) {
            continue;
        }
        if kind == AreaKind::Farm && !r.farms {
            continue;
        }
        let s = placement_score(w, kind, r);
        if s > best {
            best = s;
            pick = Some((i, at));
        }
    }
    pick
}

/// Region slot `0x7c` (`0x6bc6e0`): the spaceport slot for a spaceport;
/// else the two general slots, less those in use and `planned` places.
pub fn room_planned(areas: &Areas, kind: AreaKind, planned: usize) -> bool {
    if kind == AreaKind::Spaceport {
        return areas.0[2].is_none();
    }
    let used = areas.0[..2].iter().filter(|a| a.is_some()).count();
    2 > used + planned
}

/// Whether region `region` can still take an area of `kind`
/// (`0x651e70`): it is there, has room (not counting planned places), and
/// meets the spaceport's and the farm's needs.
pub fn fits(
    kind: AreaKind,
    regions: &[RegionFacts],
    region: u8,
    spaceports: Option<Fixed>,
) -> bool {
    let Some(r) = regions.get(usize::from(region)) else {
        return false;
    };
    if !room_planned(&r.areas, kind, 0) {
        return false;
    }
    match kind {
        AreaKind::Spaceport => spaceports.is_some_and(|p| r.population >= p),
        AreaKind::Farm => r.farms,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::Combine;

    fn facts() -> RegionFacts {
        RegionFacts {
            taken: false,
            farms: true,
            population: Fixed::ZERO,
            max_population: Fixed::from_int(4),
            food: Fixed::ZERO,
            minerals: Fixed::ZERO,
            unrest: Fixed::ZERO,
            areas: Areas::default(),
            mods: Modifiers::default(),
            sums: Default::default(),
            scores: Default::default(),
        }
    }

    const W: PlacementWeights = PlacementWeights {
        base: 100,
        increment: 10,
    };

    #[test]
    fn farms_follow_food_and_shun_minerals() {
        let mut f = facts();
        // Food under 1 costs 50.
        assert_eq!(score(&W, AreaKind::Farm, &f), Fixed::from_int(50));
        f.food = Fixed::from_int(3);
        f.minerals = Fixed::from_int(2);
        // 100 - 4 + 9 + 3.
        assert_eq!(score(&W, AreaKind::Farm, &f), Fixed::from_int(108));
        // A mine here: 100 - 9 + 4 + 2.
        assert_eq!(score(&W, AreaKind::Mine, &f), Fixed::from_int(97));
        // Anything else: 100 - 3 - 2.
        assert_eq!(score(&W, AreaKind::Research, &f), Fixed::from_int(95));
    }

    #[test]
    fn own_and_other_modifiers() {
        let mut f = facts();
        f.mods
            .push(Tag::new("ReseaCap"), Combine::Add, Fixed::from_int(2));
        f.mods
            .push(Tag::new("ReseaEff"), Combine::Mul, Fixed::from_int(2));
        // Own: +40, and 2 × 2 × 20 = 80.
        assert_eq!(score(&W, AreaKind::Research, &f), Fixed::from_int(220));
        // Someone else's: -20, and -20.
        assert_eq!(score(&W, AreaKind::Industry, &f), Fixed::from_int(60));
        // A product under 1: own takes 60 - 40 × 0.25 = 50.
        let mut g = facts();
        g.mods.push(
            Tag::new("ManufEff"),
            Combine::Mul,
            Fixed::from_ratio(1, 2).unwrap(),
        );
        assert_eq!(score(&W, AreaKind::Industry, &g), Fixed::from_int(50));
        // and others gain 10 - 2.5.
        assert_eq!(
            score(&W, AreaKind::Research, &g),
            Fixed::from_int(215).div_int(2)
        );
    }

    #[test]
    fn government_spaceport_and_military() {
        let mut f = facts();
        f.areas = Areas([Some(AreaKind::Government), None, None]);
        assert_eq!(score(&W, AreaKind::Government, &f), Fixed::ZERO);
        // No recreation: -10; half full: +5.
        f.population = Fixed::from_int(2);
        assert_eq!(score(&W, AreaKind::Spaceport, &f), Fixed::from_int(95));
        f.areas = Areas([Some(AreaKind::Recreation), None, None]);
        assert_eq!(score(&W, AreaKind::Spaceport, &f), Fixed::from_int(125));
        f.unrest = Fixed::from_int(7);
        assert_eq!(score(&W, AreaKind::Military, &f), Fixed::from_int(107));
    }

    #[test]
    fn picks_the_best_region_with_room() {
        let mut a = facts();
        a.food = Fixed::from_int(2);
        let mut b = facts();
        b.food = Fixed::from_int(3);
        b.areas = Areas([Some(AreaKind::Mine), Some(AreaKind::Mine), None]);
        let mut c = facts();
        c.food = Fixed::from_int(3);
        let mut regions = [a, b, c];
        assert_eq!(pick_region(&W, AreaKind::Farm, &regions, None), Some(2));
        assert!(fits(AreaKind::Farm, &regions, 2, None));
        // Farms may reach the climate for some of the peoples only.
        regions[2].farms = false;
        assert_eq!(pick_region(&W, AreaKind::Farm, &regions, None), Some(0));
        assert!(!fits(AreaKind::Farm, &regions, 2, None));
        assert!(fits(AreaKind::Mine, &regions, 2, None));
        regions[0].farms = false;
        assert_eq!(pick_region(&W, AreaKind::Farm, &regions, None), None);
        // The full region still has its spaceport slot.
        assert_eq!(
            pick_region(&W, AreaKind::Spaceport, &regions, Some(Fixed::ZERO)),
            Some(0)
        );
        assert_eq!(pick_region(&W, AreaKind::Spaceport, &regions, None), None);
    }

    #[test]
    fn area_costs() {
        let costs = [50, 50, 150, 150, 100, 100, 50, 120];
        let o = area_order(&costs, AreaKind::Industry, Fixed::ZERO, Fixed::ONE);
        assert_eq!((o.design, o.cost, o.min_turns), (3, 150, 2));
        let o = area_order(&costs, AreaKind::Spaceport, Fixed::ZERO, Fixed::ONE);
        assert_eq!(o.cost, 120);
    }
}
