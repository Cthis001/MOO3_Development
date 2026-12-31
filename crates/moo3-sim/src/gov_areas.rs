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
//! anything. Each push goes onto a modifier list: the planet's own, the
//! owner's side of its system, the owner's side of each system one lane
//! away, or the owner's; a planet's lookups read its own list, then its
//! system's, then its empire's.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x678210: Empire slot 47: every planet's slot 48 (government areas, tax unrest), step 4 of
//   aging.
// - 0x699bb0: Planet slot 48: adds the tax unrest, then the areas' slot 5.

use moo3_core::Fixed;
use moo3_data::rules::dea::DeaTables;

use crate::economy::{self, AreaKind, Context};
use crate::modifiers::{Combine, Entry, Modifiers, Tag};
use crate::planet_buildings::{
    FALLEN_IMPERIAL_SEAT, FALLEN_SYSTEM_SEAT, IMPERIAL_SEAT, SYSTEM_SEAT,
};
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
    /// The list of the owner's side of the system (its `tSystemImp`),
    /// which the owner's planets there read.
    pub system: Vec<Entry>,
    /// The same lists of the owner's systems one star lane away.
    pub next_systems: Vec<Entry>,
    /// Calming that military and recreation areas send the same way, each
    /// still to be diminished by its system's count ([`far_calm`]).
    pub far: Vec<(AreaKind, Fixed)>,
    /// Lists of single regions, by the region's index.
    pub regions: Vec<(usize, Entry)>,
    /// The owner's list, which every planet of the empire reads.
    pub empire: Vec<Entry>,
    /// What each area keeps of it for the screen
    /// ([`crate::economy::AreaFigures`]), by its region's index and its
    /// slot.
    pub kept: Vec<(usize, usize, Kept)>,
}

/// What an area gives, over all the lists it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// Slot 5's infrastructure, as a share (area `+0x48`, less 1).
    Infrastructure(Fixed),
    /// Slot 4's calming (area `+0x40`).
    Calm(Fixed),
}

impl Pushes {
    /// Adds another planet's pushes after these.
    pub fn extend(&mut self, other: Pushes) {
        self.planet.extend(other.planet);
        self.system.extend(other.system);
        self.next_systems.extend(other.next_systems);
        self.far.extend(other.far);
        self.regions.extend(other.regions);
        self.empire.extend(other.empire);
        self.kept.extend(other.kept);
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

/// The seats in one area (building slot 4: `SystSeat` 1, `ImpeSeat` 2), those
/// destroyed this turn too: the original does not ask.
fn seats(region: &Region, slot: usize) -> (bool, bool) {
    let b = region.area_buildings.get(slot).map_or(&[][..], |b| &b[..]);
    let one = |standing: Tag, fallen: Tag| b.contains(&standing) || b.contains(&fallen);
    (
        one(SYSTEM_SEAT, FALLEN_SYSTEM_SEAT),
        one(IMPERIAL_SEAT, FALLEN_IMPERIAL_SEAT),
    )
}

/// Whether one of the planet's areas is the empire's seat.
pub(crate) fn holds_the_seat(planet: &Planet) -> bool {
    let mut regions = planet.body.regions.iter();
    regions.any(|r| (0..r.areas.0.len()).any(|slot| seats(r, slot).1))
}

/// The base efficiency of a government area (`BaseCapacity` row `Extra`,
/// `0x959910`).
fn base_efficiency(dea: &DeaTables) -> Fixed {
    Fixed::from_int(dea.base_capacity[GOVERNMENT][1])
}

/// The areas of one kind on a planet, each with its region and its own
/// context (its buildings' values first, then the region's list).
fn each_area<F: FnMut(&Context<'_>, usize, &Region, usize)>(
    cx: &Context<'_>,
    planet: &Planet,
    wanted: AreaKind,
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
            if *kind != Some(wanted) {
                continue;
            }
            rcx.in_area(region, i, slot, |acx| f(acx, i, region, slot));
        }
    }
}

/// Every government area's slot 5 on a planet (`0x66b730`). The
/// efficiency is the area's own (`0x669a70`, with `GovEff`), taken while
/// region `+0x40` is 1 (`0x6c0000` has just set it). `cx` holds the
/// planet's lists and its colony factor.
/// `counted` is how often each area is in the count (see
/// `GameState::areas_counted`).
pub fn infrastructure_pushes(cx: &Context<'_>, planet: &Planet, counted: usize) -> Pushes {
    let mut out = Pushes::default();
    let dim = diminishing(cx.dea, count(planet) * counted);
    let rows = &cx.dea.gov_infrastructure;
    each_area(cx, planet, AreaKind::Government, |acx, i, region, slot| {
        let acx = Context {
            conditions: crate::economy::Conditions {
                region_factor: Fixed::ONE,
                unrest: usize::from(region.unrest_state),
                ..acx.conditions
            },
            ..*acx
        };
        let eff = economy::efficiency(&acx, GOVERNMENT_EFFICIENCY, base_efficiency(cx.dea), planet);
        let l = infrastructure_level(corruption_capacity(&acx, economy::labourers(region, slot)));
        let mul = |v: Fixed| entry(INFRASTRUCTURE, Combine::Mul, Fixed::ONE + v);
        let mut all = rows[BASE][l] * eff * dim;
        out.planet.push(mul(all));
        let (system, imperial) = seats(region, slot);
        if system {
            let v = rows[SYSTEM][l] * eff;
            all += v;
            out.system.push(mul(v));
        }
        if imperial {
            let v = (rows[SECTOR][l] + rows[EMPIRE][l]) * eff;
            all += v;
            out.system.push(mul(v));
            out.next_systems.push(mul(rows[EMPIRE][l] * eff));
        }
        out.kept.push((i, slot, Kept::Infrastructure(all)));
    });
    out
}

/// Each area's staffing (area `+0x28`), by region and area slot. Area
/// slot 33 stores the planet's staffing there when planet slot 31 runs,
/// before the build queue, so an area finished this turn has 0 until next
/// turn's (row 9.8, pass 168's differences).
pub type Staffing<'a> = &'a dyn Fn(usize, usize) -> Fixed;

/// Every government area's slot 4 on a planet (`0x66bc60`). `cx` holds
/// the planet's lists after every slot 5, `staffing` is each area's and
/// `govmod` is `Governmod` `GovDEAUnrestReduction` for the owner's
/// government. The efficiency is `BaseCapacity` `Extra` plus the `GovEff`
/// adds, times its multipliers, the region's infrastructure and the
/// gravity's efficiency.
pub fn unrest_and_tax_pushes(
    cx: &Context<'_>,
    planet: &Planet,
    staffing: Staffing<'_>,
    govmod: Fixed,
    counted: usize,
) -> Pushes {
    let mut out = Pushes::default();
    let dim = diminishing(cx.dea, count(planet) * counted);
    let unrest = &cx.dea.gov_unrest_reduce;
    let tax = &cx.dea.gov_tax_money;
    each_area(cx, planet, AreaKind::Government, |acx, i, region, slot| {
        // The multipliers take the infrastructure before the base does
        // (`0x66bdce`, `0x66bde3`): each step rounds down.
        let eff = (base_efficiency(cx.dea) + acx.mods.add(GOVERNMENT_EFFICIENCY))
            * (acx.mods.mul(GOVERNMENT_EFFICIENCY) * region.infrastructure)
            * economy::gravity_efficiency(acx, planet);
        let labourers = economy::labourers(region, slot);
        let lv = level(government_capacity(acx, staffing(i, slot), labourers));
        let tl = level(corruption_capacity(acx, labourers));
        let (system, imperial) = seats(region, slot);
        let calm = |v: Fixed| entry(UNREST, Combine::Sub, v);
        let collect = |tag: Tag, v: Fixed| entry(tag, Combine::Mul, Fixed::ONE + v);
        let mut all = Fixed::ZERO;
        if let Some(l) = lv {
            let v = unrest[BASE][l] * govmod * (dim * eff);
            all += v;
            out.planet.push(calm(v));
        }
        if let Some(t) = tl {
            out.planet
                .push(collect(PLANET_COLLECTION, tax[BASE][t] * (dim * eff)));
        }
        if system {
            if let Some(l) = lv {
                let v = unrest[SYSTEM][l] * eff * govmod;
                all += v;
                out.system.push(calm(v));
            }
            if let Some(t) = tl {
                out.system.push(collect(COLLECTION, tax[SYSTEM][t] * eff));
            }
        }
        if imperial {
            if let Some(l) = lv {
                let v = (unrest[SECTOR][l] + unrest[EMPIRE][l]) * eff * govmod;
                all += v;
                out.system.push(calm(v));
                out.next_systems
                    .push(calm(unrest[EMPIRE][l] * eff * govmod));
            }
            if let Some(t) = tl {
                out.empire.push(collect(COLLECTION, tax[EMPIRE][t] * eff));
            }
        }
        out.kept.push((i, slot, Kept::Calm(all)));
    });
    out
}

/// The two kinds of area, besides government, that calm unrest.
pub const CALMING: [AreaKind; 2] = [AreaKind::Military, AreaKind::Recreation];

const MILITARY_EFFICIENCY: Tag = Tag::new("MilEff");
const RECREATION_EFFICIENCY: Tag = Tag::new("RecEff");

/// The column of `RecDEA` that recreation areas calm by. The original
/// reads `Tourism` (`0x95a2d0`) and never `UnrestRed` (`0x95a2c8`), a
/// slip the port keeps (`docs/original-bugs.md`).
const RECREATION_CALM: usize = 1;

/// How many areas of a calming kind share their work, for `MilDimRet` and
/// `RecDimRet`: on the planet, and at the two levels that reach the system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sharing {
    pub planet: usize,
    /// The owner's areas in the system at the first level that reaches it
    /// (`tSystemImp` `+0xdc`, `+0xd4`).
    pub system: usize,
    /// Those at the level that reaches one lane further, the neighbouring
    /// systems' among them (`+0xe0`, `+0xd8`).
    pub far: usize,
}

/// The levels (slot 18, truncated) at which an area of a calming kind
/// counts on its planet, reaches its system and reaches the next ones.
fn reach(kind: AreaKind) -> [i64; 3] {
    match kind {
        AreaKind::Military => [2, 4, 5],
        _ => [i64::MIN, 3, 4],
    }
}

/// What one planet's areas of `kind` count for (slot 3, `0x66da60` and
/// `0x66e9a0`): `far` holds only the planet's own.
pub fn sharing(
    cx: &Context<'_>,
    planet: &Planet,
    staffing: Staffing<'_>,
    kind: AreaKind,
) -> Sharing {
    let mut out = Sharing::default();
    let [own, system, far] = reach(kind);
    each_area(cx, planet, kind, |acx, i, region, slot| {
        let n = economy::labourers(region, slot);
        let level = economy::capacity_with(acx, kind, staffing(i, slot), n).trunc();
        out.planet += usize::from(level >= own);
        out.system += usize::from(level >= system);
        out.far += usize::from(level >= far);
    });
    out
}

/// What calming sent to a neighbouring system comes to there, with `n`
/// areas reaching it ([`Sharing::far`]).
pub fn far_calm(dea: &DeaTables, kind: AreaKind, v: Fixed, n: usize) -> Entry {
    let n = n.min(10);
    let v = match kind {
        AreaKind::Military => v * dea.mil_dim_ret[n][3],
        _ => v * dea.rec_dim_ret[n][3] * dea.rec_dea[RECREATION_CALM][3],
    };
    entry(UNREST, Combine::Sub, v)
}

/// Every military area's slot 4 on a planet (`0x66d1f0`), its unrest part.
/// Each calms its own region, from level 2 its planet, from level 4 the
/// owner's side of the system, and at 5 the owner's systems one lane away.
/// `govmod` is `Governmod`'s third row for the owner's government.
pub fn military_pushes(
    cx: &Context<'_>,
    planet: &Planet,
    staffing: Staffing<'_>,
    govmod: Fixed,
    n: Sharing,
) -> Pushes {
    let mut out = Pushes::default();
    let calm = |v: Fixed| entry(UNREST, Combine::Sub, v);
    let dim = &cx.dea.mil_dim_ret;
    each_area(cx, planet, AreaKind::Military, |acx, i, region, slot| {
        let eff = area_efficiency(acx, region, AreaKind::Military, MILITARY_EFFICIENCY)
            * economy::gravity_efficiency(acx, planet);
        let labourers = economy::labourers(region, slot);
        let level =
            economy::capacity_with(acx, AreaKind::Military, staffing(i, slot), labourers).trunc();
        let value = |row: usize| cx.dea.mil_dea[2][row] * govmod * eff;
        let mut all = value(0);
        out.regions.push((i, calm(all)));
        if level >= 2 {
            let v = value(1) * dim[n.planet.min(10)][0];
            all += v;
            out.planet.push(calm(v));
        }
        if level >= 3 {
            let v = value(2) * dim[n.planet.min(10)][1];
            all += v;
            out.planet.push(calm(v));
        }
        if level >= 4 {
            let v = value(3) * dim[n.system.min(10)][2];
            all += v;
            out.system.push(calm(v));
        }
        if level >= 5 {
            let far = far_calm(cx.dea, AreaKind::Military, value(4), n.far);
            all += far.value;
            out.system.push(far);
            out.far.push((AreaKind::Military, value(4)));
        }
        out.kept.push((i, slot, Kept::Calm(all)));
    });
    out
}

/// Every recreation area's slot 4 on a planet (`0x66e3d0`). Each calms its
/// planet, from level 3 the owner's side of the system, and from 4 the
/// owner's systems one lane away. Gravity does not touch it.
pub fn recreation_pushes(
    cx: &Context<'_>,
    planet: &Planet,
    staffing: Staffing<'_>,
    n: Sharing,
) -> Pushes {
    let mut out = Pushes::default();
    let calm = |v: Fixed| entry(UNREST, Combine::Sub, v);
    let dim = &cx.dea.rec_dim_ret;
    let rows = &cx.dea.rec_dea[RECREATION_CALM];
    each_area(cx, planet, AreaKind::Recreation, |acx, i, region, slot| {
        let eff = area_efficiency(acx, region, AreaKind::Recreation, RECREATION_EFFICIENCY);
        let labourers = economy::labourers(region, slot);
        let level =
            economy::capacity_with(acx, AreaKind::Recreation, staffing(i, slot), labourers).trunc();
        let mut own = eff * dim[n.planet.min(10)][0] * rows[0];
        if level >= 2 {
            own += eff * dim[n.planet.min(10)][1] * rows[1];
        }
        out.planet.push(calm(own));
        let mut all = own;
        if level >= 3 {
            let v = eff * dim[n.system.min(10)][2] * rows[2];
            all += v;
            out.system.push(calm(v));
        }
        if level >= 4 {
            let far = far_calm(cx.dea, AreaKind::Recreation, eff, n.far);
            all += far.value;
            out.system.push(far);
            out.far.push((AreaKind::Recreation, eff));
        }
        out.kept.push((i, slot, Kept::Calm(all)));
    });
    out
}

/// An area's efficiency in its slot 4: `BaseCapacity` `Extra` plus the
/// adds, times the multipliers and the region's infrastructure.
fn area_efficiency(cx: &Context<'_>, region: &Region, kind: AreaKind, tag: Tag) -> Fixed {
    let base = kind.column().map_or(0, |c| cx.dea.base_capacity[c][1]);
    cx.mods.apply(tag, Fixed::from_int(base)) * region.infrastructure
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
