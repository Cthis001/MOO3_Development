//! What government areas do each turn (pass 122): `tGovDEA` slot 5
//! (`0x66b730`) raises infrastructure, slot 4 (`0x66bc60`) calms unrest and
//! raises tax collection, and each region's infrastructure (region `+0x40`,
//! `0x6bd590`) multiplies the efficiency of its areas. See
//! `docs/reverse-engineering/government-unrest-research.md`, "Government
//! areas".
//!
//! In the original, empire slot 47 runs every planet's slot 48 (region slot
//! 86, `0x6c0000`: region `+0x40` back to 1, then each area's slot 5), then
//! every planet's slot 47 (region slot 85, `0x6c0040`: the region's
//! infrastructure, then each area's slot 4), before the empire's turn makes
//! anything. Each push goes onto a modifier list: the planet's own, its
//! system's, the system's planets of the same owner, or the owner's; a
//! planet's lookups read its own list, then its system's, then its
//! empire's.

use moo3_core::Fixed;
use moo3_data::rules::dea::DeaTables;

use crate::economy::{self, AreaKind, Context};
use crate::modifiers::{Combine, Entry, Modifiers, Tag};
use crate::planet_buildings::{IMPERIAL_SEAT, SYSTEM_SEAT};
use crate::system::{Planet, Region};

/// Infrastructure, which region `+0x40` reads.
pub const INFRASTRUCTURE: Tag = Tag::new("Infrastr");
const GOVERNMENT_EFFICIENCY: Tag = Tag::new("GovEff");
const GOVERNMENT_CAPACITY: Tag = Tag::new("GovCap");
const CORRUPTION_CAPACITY: Tag = Tag::new("CorrCap");
const UNREST: Tag = Tag::new("MdUnrest");
const PLANET_COLLECTION: Tag = Tag::new("mTaxColl");
const COLLECTION: Tag = Tag::new("gTaxColl");

/// The column of the government area in the per-area tables.
const GOVERNMENT: usize = 4;
/// The columns of `GovInfrastructure`, `GovTaxMoney` and `GovUnrestReduce`.
const BASE: usize = 0;
const SYSTEM: usize = 1;
const SECTOR: usize = 2;
const EMPIRE: usize = 3;

/// A region's infrastructure (`0x6bd590`): region `+0x38` (1) plus the
/// `Infrastr` adds, times the `Infrastr` multipliers. The original then
/// compares it with three times `+0x38` and drops the answer, so nothing
/// caps it.
pub fn infrastructure(mods: &Modifiers) -> Fixed {
    (Fixed::ONE + mods.add(INFRASTRUCTURE)) * mods.mul(INFRASTRUCTURE)
}

/// What a planet's government areas push this turn, by the list it goes
/// on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pushes {
    /// The planet's own list.
    pub planet: Vec<Entry>,
    /// The planet's system's list, which every planet there reads.
    pub system: Vec<Entry>,
    /// The own lists of the system's planets that have the same owner
    /// (the seat's planet among them).
    pub system_planets: Vec<Entry>,
    /// The owner's list, which every planet of the empire reads.
    pub empire: Vec<Entry>,
}

impl Pushes {
    /// Adds another planet's pushes after these.
    pub fn extend(&mut self, other: Pushes) {
        self.planet.extend(other.planet);
        self.system.extend(other.system);
        self.system_planets.extend(other.system_planets);
        self.empire.extend(other.empire);
    }
}

fn entry(tag: Tag, op: Combine, value: Fixed) -> Entry {
    Entry { tag, op, value }
}

/// How many government areas a planet has (colony `+0x208`, counted by
/// each area's slot 3 when its region rebuilds its list), for
/// `GovDimRet`.
pub fn count(planet: &Planet) -> usize {
    planet
        .body
        .regions
        .iter()
        .flat_map(|r| r.areas.0.iter())
        .filter(|a| **a == Some(AreaKind::Government))
        .count()
}

/// `GovDimRet` for `n` government areas (at most 10).
fn diminishing(dea: &DeaTables, n: usize) -> Fixed {
    dea.gov_dim_ret[n.min(10)]
}

/// Government area slot 44 (`0x66b3a0`): `BaseCapacity` plus the
/// `CorrCap` adds, times its multipliers, plus what forced labourers add.
/// Unlike slot 18 it does not take the staffing.
fn corruption_capacity(cx: &Context<'_>, labourers: i64) -> Fixed {
    let base = Fixed::from_int(cx.dea.base_capacity[GOVERNMENT][0]);
    cx.mods.apply(CORRUPTION_CAPACITY, base) + economy::labour_bonus(cx, labourers)
}

/// Government area slot 18 (`0x66b2a0`): `BaseCapacity` plus the `GovCap`
/// adds, times its multipliers and the staffing, plus what forced
/// labourers add.
fn government_capacity(cx: &Context<'_>, staffing: Fixed, labourers: i64) -> Fixed {
    let base = Fixed::from_int(cx.dea.base_capacity[GOVERNMENT][0]);
    cx.mods.apply(GOVERNMENT_CAPACITY, base) * staffing + economy::labour_bonus(cx, labourers)
}

/// A level from a capacity: truncated, less one, at most 4; `None` under
/// 0 (slot 4 skips that part).
fn level(capacity: Fixed) -> Option<usize> {
    let l = capacity.trunc() - 1;
    (l >= 0).then(|| l.min(4) as usize)
}

/// The same for slot 5, which compares unsigned: a level under 0 is
/// taken as 4.
fn infrastructure_level(capacity: Fixed) -> usize {
    level(capacity).unwrap_or(4)
}

/// The seats in one area (building slot 4: `SystSeat` 1, `ImpeSeat` 2).
fn seats(region: &Region, slot: usize) -> (bool, bool) {
    let b = region.area_buildings.get(slot).map_or(&[][..], |b| &b[..]);
    (b.contains(&SYSTEM_SEAT), b.contains(&IMPERIAL_SEAT))
}

/// The base efficiency of a government area (`BaseCapacity` row `Extra`,
/// `0x959910`).
fn base_efficiency(dea: &DeaTables) -> Fixed {
    Fixed::from_int(dea.base_capacity[GOVERNMENT][1])
}

/// The government areas of a planet, each with its region and its own
/// context (its buildings' values first, then the region's list).
fn each_area<F: FnMut(&Context<'_>, usize, &Region, usize)>(
    cx: &Context<'_>,
    planet: &Planet,
    mut f: F,
) {
    for (i, region) in planet.body.regions.iter().enumerate() {
        let region_mods = crate::planet_buildings::region_modifiers(
            cx.research,
            region,
            cx.mods,
            cx.state_mods.get(usize::from(region.unrest_state)),
        );
        let rcx = match &region_mods {
            Some(m) => Context { mods: m, ..*cx },
            None => *cx,
        };
        for (slot, kind) in region.areas.0.iter().enumerate() {
            if *kind != Some(AreaKind::Government) {
                continue;
            }
            match rcx.for_area(region, slot) {
                Some(m) => f(&Context { mods: &m, ..rcx }, i, region, slot),
                None => f(&rcx, i, region, slot),
            }
        }
    }
}

/// Every government area's slot 5 on a planet (`0x66b730`). The
/// efficiency is the area's own (`0x669a70`, with `GovEff`), taken while
/// region `+0x40` is 1. `cx` holds the planet's lists.
pub fn infrastructure_pushes(cx: &Context<'_>, planet: &Planet) -> Pushes {
    let mut out = Pushes::default();
    let dim = diminishing(cx.dea, count(planet));
    let rows = &cx.dea.gov_infrastructure;
    each_area(cx, planet, |acx, _, region, slot| {
        let acx = Context {
            conditions: crate::economy::Conditions {
                region_factor: region.infrastructure,
                ..acx.conditions
            },
            ..*acx
        };
        let eff = economy::efficiency(&acx, GOVERNMENT_EFFICIENCY, base_efficiency(cx.dea), planet);
        let l = infrastructure_level(corruption_capacity(&acx, economy::labourers(region, slot)));
        let mul = |v: Fixed| entry(INFRASTRUCTURE, Combine::Mul, Fixed::ONE + v);
        out.planet.push(mul(rows[BASE][l] * eff * dim));
        let (system, imperial) = seats(region, slot);
        if system {
            out.system.push(mul(rows[SYSTEM][l] * eff));
        }
        if imperial {
            out.system
                .push(mul((rows[SECTOR][l] + rows[EMPIRE][l]) * eff));
            out.system_planets.push(mul(rows[EMPIRE][l] * eff));
        }
    });
    out
}

/// Every government area's slot 4 on a planet (`0x66bc60`). `cx` holds
/// the planet's lists after every slot 5, `staffing` is the planet's and
/// `govmod` is `Governmod` `GovDEAUnrestReduction` for the owner's
/// government. The efficiency is `BaseCapacity` `Extra` plus the `GovEff`
/// adds, times its multipliers, the region's infrastructure and the
/// gravity's efficiency.
pub fn unrest_and_tax_pushes(
    cx: &Context<'_>,
    planet: &Planet,
    staffing: Fixed,
    govmod: Fixed,
) -> Pushes {
    let mut out = Pushes::default();
    let dim = diminishing(cx.dea, count(planet));
    let unrest = &cx.dea.gov_unrest_reduce;
    let tax = &cx.dea.gov_tax_money;
    each_area(cx, planet, |acx, _, region, slot| {
        let eff = acx
            .mods
            .apply(GOVERNMENT_EFFICIENCY, base_efficiency(cx.dea))
            * region.infrastructure
            * economy::gravity_efficiency(acx, planet);
        let labourers = economy::labourers(region, slot);
        let lv = level(government_capacity(acx, staffing, labourers));
        let tl = level(corruption_capacity(acx, labourers));
        let (system, imperial) = seats(region, slot);
        let calm = |v: Fixed| entry(UNREST, Combine::Sub, v);
        let collect = |tag: Tag, v: Fixed| entry(tag, Combine::Mul, Fixed::ONE + v);
        if let Some(l) = lv {
            out.planet
                .push(calm(unrest[BASE][l] * govmod * (dim * eff)));
        }
        if let Some(t) = tl {
            out.planet
                .push(collect(PLANET_COLLECTION, tax[BASE][t] * (dim * eff)));
        }
        if system {
            if let Some(l) = lv {
                out.system.push(calm(unrest[SYSTEM][l] * eff * govmod));
            }
            if let Some(t) = tl {
                out.system.push(collect(COLLECTION, tax[SYSTEM][t] * eff));
            }
        }
        if imperial {
            if let Some(l) = lv {
                out.system
                    .push(calm((unrest[SECTOR][l] + unrest[EMPIRE][l]) * eff * govmod));
                out.system_planets
                    .push(calm(unrest[EMPIRE][l] * eff * govmod));
            }
            if let Some(t) = tl {
                out.empire.push(collect(COLLECTION, tax[EMPIRE][t] * eff));
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infrastructure_is_one_plus_the_adds_times_the_multipliers() {
        let mut m = Modifiers(Vec::new());
        assert_eq!(infrastructure(&m), Fixed::ONE);
        m.push(
            INFRASTRUCTURE,
            Combine::Add,
            Fixed::from_ratio(1, 4).unwrap(),
        );
        m.push(INFRASTRUCTURE, Combine::Mul, Fixed::from_int(2));
        assert_eq!(infrastructure(&m), Fixed::from_ratio(5, 2).unwrap());
        // Nothing caps it at three.
        m.push(INFRASTRUCTURE, Combine::Mul, Fixed::from_int(2));
        assert_eq!(infrastructure(&m), Fixed::from_int(5));
    }

    #[test]
    fn levels_come_from_capacity() {
        assert_eq!(level(Fixed::from_int(1)), Some(0));
        assert_eq!(level(Fixed::from_ratio(7, 2).unwrap()), Some(2));
        assert_eq!(level(Fixed::from_int(9)), Some(4));
        assert_eq!(level(Fixed::from_ratio(1, 2).unwrap()), None);
        // Slot 5 compares unsigned, so under 1 is the top row.
        assert_eq!(infrastructure_level(Fixed::from_ratio(1, 2).unwrap()), 4);
        assert_eq!(infrastructure_level(Fixed::from_int(2)), 1);
    }
}
