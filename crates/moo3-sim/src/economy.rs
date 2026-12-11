//! Planet economy: economy areas (DEAs), staffing, and what each region
//! produces each turn (plan item 3.6). See
//! `docs/reverse-engineering/economy-turn.md`.
//!
//! Ported so far: the areas a homeworld starts with, jobs and staffing,
//! area capacity and efficiency, the output of farms, mines and research
//! areas, what industry asks for, and each region's per-population output,
//! rare goods, pollution and food needs. Not yet: industry using up
//! minerals (it needs the planet's stocks), buildings, and the values the
//! original keeps on regions and colonies that start at 1 (see
//! [`Conditions`]).

use moo3_core::{Fixed, StableHash, StateHasher};
use moo3_data::rules::dea::{DeaTables, READ_AREAS};
use moo3_data::rules::population::PopulationTables;

use crate::modifiers::{Modifiers, Tag};
use crate::population::NO_REGION;
use crate::system::{Planet, Region};

/// An economy area's type, numbered as the original numbers them
/// (`0x669720`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AreaKind {
    Farm = 1,
    Mine = 2,
    Industry = 3,
    Research = 4,
    Government = 5,
    Military = 6,
    Recreation = 7,
    Spaceport = 8,
}

impl AreaKind {
    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            1 => Self::Farm,
            2 => Self::Mine,
            3 => Self::Industry,
            4 => Self::Research,
            5 => Self::Government,
            6 => Self::Military,
            7 => Self::Recreation,
            8 => Self::Spaceport,
            _ => return None,
        })
    }

    pub fn code(self) -> u8 {
        self as u8
    }

    /// The column in the per-area tables (`BaseCapacity`, `PopulationReq`);
    /// Spaceport has none.
    fn column(self) -> Option<usize> {
        let i = usize::from(self.code()) - 1;
        (i < READ_AREAS).then_some(i)
    }
}

/// A region's economy areas: two general slots and a spaceport slot
/// (region `+0x64`, `+0x68`, `+0x6c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Areas(pub [Option<AreaKind>; 3]);

impl Areas {
    /// Add an area the way region slot 28 (`0x6bc870`) does: a spaceport
    /// takes the third slot, anything else the first free general slot.
    /// Returns false when there is no room. Code 9 claims a general slot
    /// without making an area (the original stores a null there); other
    /// codes do nothing.
    pub fn add(&mut self, code: i64) -> bool {
        let kind = AreaKind::from_code(code);
        if kind == Some(AreaKind::Spaceport) {
            if self.0[2].is_some() {
                return false;
            }
            self.0[2] = kind;
            return true;
        }
        if kind.is_none() && code != 9 {
            return false;
        }
        // The original tests the first slot for a stored pointer, so code 9
        // there leaves it free for the next area.
        if self.0[0].is_none() {
            self.0[0] = kind;
            return true;
        }
        if self.0[1].is_some() {
            return false;
        }
        self.0[1] = kind;
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = AreaKind> + '_ {
        self.0.iter().flatten().copied()
    }
}

impl StableHash for Areas {
    fn stable_hash(&self, h: &mut StateHasher) {
        for a in &self.0 {
            h.u8(a.map_or(0, AreaKind::code));
        }
    }
}

/// The `BaseValues` constants the economy reads. The original stores each
/// row in its own global by position, whatever the row is called, so they
/// are read by position here too (see `economy-tables.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseValues {
    pub rare_mineral_tune: Fixed,
    pub mineral_per_pop: Fixed,
    pub rare_bio_tune: Fixed,
    pub bio_per_pop: Fixed,
    pub research_per_pop: Fixed,
    pub pollution_per_pop: Fixed,
    pub pollution_per_mineral: Fixed,
}

impl BaseValues {
    pub fn new(t: &DeaTables) -> Self {
        let v = |row: usize| t.base_values.get(row).map_or(Fixed::ZERO, |&(_, x)| x);
        Self {
            rare_mineral_tune: v(3),
            mineral_per_pop: v(4),
            rare_bio_tune: v(8),
            bio_per_pop: v(9),
            research_per_pop: v(13),
            pollution_per_pop: v(14),
            pollution_per_mineral: v(15),
        }
    }
}

/// What a planet produced and needs this turn: the sum of its regions'
/// ledgers (`0x6b5ba0`). Fields carry the original's ledger offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ledger {
    /// `+0x00`: population × the race's `BioFood` share.
    pub bio_food_needed: Fixed,
    /// `+0x08`: population × the race's `MinFood` share.
    pub mineral_food_needed: Fixed,
    /// `+0x10`: bio goods industry asks for.
    pub industry_bio_wanted: Fixed,
    /// `+0x18`: minerals industry asks for.
    pub industry_minerals_wanted: Fixed,
    /// `+0x20`.
    pub bio: Fixed,
    /// `+0x28`.
    pub minerals: Fixed,
    /// `+0x30`.
    pub research: Fixed,
    /// `+0x68`: rare goods, a whole number.
    pub rare: i64,
    /// `+0xc0`.
    pub pollution_from_people: Fixed,
    /// `+0xc8`.
    pub pollution_from_mining: Fixed,
    /// `+0xd8`.
    pub pollution_absorbed: Fixed,
}

impl Ledger {
    fn add(&mut self, o: &Ledger) {
        self.bio_food_needed += o.bio_food_needed;
        self.mineral_food_needed += o.mineral_food_needed;
        self.industry_bio_wanted += o.industry_bio_wanted;
        self.industry_minerals_wanted += o.industry_minerals_wanted;
        self.bio += o.bio;
        self.minerals += o.minerals;
        self.research += o.research;
        self.rare += o.rare;
        self.pollution_from_people += o.pollution_from_people;
        self.pollution_from_mining += o.pollution_from_mining;
        self.pollution_absorbed += o.pollution_absorbed;
    }
}

impl StableHash for Ledger {
    fn stable_hash(&self, h: &mut StateHasher) {
        for v in [
            self.bio_food_needed,
            self.mineral_food_needed,
            self.industry_bio_wanted,
            self.industry_minerals_wanted,
            self.bio,
            self.minerals,
            self.research,
            self.pollution_from_people,
            self.pollution_from_mining,
            self.pollution_absorbed,
        ] {
            h.value(&v);
        }
        h.i64(self.rare);
    }
}

/// The race living on a planet, as the economy sees it.
#[derive(Debug, Clone, Copy)]
pub struct Species {
    /// Species family, 0 to 20 for the shipped races.
    pub family: i64,
    /// Climate class of the planet for this race, 0 to 7.
    pub class: u8,
    /// Preferred gravity, 0 to 4.
    pub gravity: u8,
    /// `BioFood` and `MinFood` as shares (the table's percentages / 100).
    pub bio_food: Fixed,
    pub mineral_food: Fixed,
}

/// Values the original keeps on regions and colonies that multiply
/// efficiency. All start at their neutral values; what changes them is not
/// ported yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conditions {
    /// Region `+0x40` (region slot 10), reset to 1 each turn (`0x6c0000`).
    pub region_factor: Fixed,
    /// Region slot 47 (`0x6be9c0`): 1 minus a share from the colony's
    /// pollution; 1 with none.
    pub pollution_factor: Fixed,
    /// Planet slot 136 (`0x698ba0`), kept on the colony; 1 by default.
    pub colony_factor: Fixed,
    /// Region unrest level (region `+0x1c`), 0 content to 5 subjugated.
    pub unrest: usize,
}

impl Default for Conditions {
    fn default() -> Self {
        Self {
            region_factor: Fixed::ONE,
            pollution_factor: Fixed::ONE,
            colony_factor: Fixed::ONE,
            unrest: 0,
        }
    }
}

/// Tags the economy reads.
mod tags {
    use super::Tag;
    pub const FARM_CAP: Tag = Tag::new("BioHaCap");
    pub const FARM_EFF: Tag = Tag::new("BioHaEff");
    pub const FARM_RING: Tag = Tag::new("BioHRing");
    pub const MINE_CAP: Tag = Tag::new("MineCap");
    pub const MINE_EFF: Tag = Tag::new("MineEff");
    pub const INDUSTRY_CAP: Tag = Tag::new("ManufCap");
    pub const INDUSTRY_CAP_B: Tag = Tag::new("ManuCapB");
    pub const INDUSTRY_EFF: Tag = Tag::new("ManufEff");
    pub const INDUSTRY_CONV: Tag = Tag::new("ManuConv");
    pub const INDUSTRY_CONV_B: Tag = Tag::new("ManuConB");
    pub const RESEARCH_CAP: Tag = Tag::new("ReseaCap");
    pub const RESEARCH_EFF: Tag = Tag::new("ReseaEff");
    pub const GRAVITY: Tag = Tag::new("GravPen");
    pub const MINERALS_PER_POP: Tag = Tag::new("MinprPop");
    pub const BIO_PER_POP: Tag = Tag::new("BioprPop");
    pub const BIO_OUTPUT: Tag = Tag::new("BioOutPt");
    pub const RESEARCH_PER_POP: Tag = Tag::new("TTperPop");
    pub const BIO_RARE: Tag = Tag::new("BioHRare");
    pub const MINE_RARE: Tag = Tag::new("MineRare");
    pub const POLLUTION: Tag = Tag::new("Pollutio");
    pub const POLLUTION_PER_POP: Tag = Tag::new("PolprPop");
    pub const POLLUTION_ABSORBED: Tag = Tag::new("PolluAbs");
}

/// Everything one turn of the economy reads.
pub struct Context<'a> {
    pub dea: &'a DeaTables,
    pub base: &'a BaseValues,
    pub population: &'a PopulationTables,
    pub species: Species,
    pub mods: &'a Modifiers,
    pub conditions: Conditions,
}

/// Jobs an area offers: `PopulationReq` row 0 for its type (area slot 32,
/// `0x669880`); building `Employee` modifiers are not ported.
pub fn jobs(dea: &DeaTables, kind: AreaKind) -> Fixed {
    kind.column()
        .map_or(Fixed::ZERO, |c| dea.population_req[c][0])
}

/// Planet slot 31 (`0x6988e0`): the share of jobs filled. 0 with nobody,
/// 1 when there are more people than jobs, else people / jobs.
pub fn staffing(people: Fixed, jobs: Fixed) -> Fixed {
    if people == Fixed::ZERO {
        Fixed::ZERO
    } else if jobs < people {
        Fixed::ONE
    } else {
        people.checked_div(jobs).unwrap_or(Fixed::ONE)
    }
}

/// Area slot 18: `(BaseCapacity + add) × mul × staffing`. Farms, mines and
/// industry clamp at 0; research does not. (The bonus some areas add when
/// asked is not ported.)
pub fn capacity(cx: &Context<'_>, kind: AreaKind, staffing: Fixed) -> Fixed {
    let (tag, clamp) = match kind {
        AreaKind::Farm => (tags::FARM_CAP, true),
        AreaKind::Mine => (tags::MINE_CAP, true),
        AreaKind::Industry => (tags::INDUSTRY_CAP, true),
        AreaKind::Research => (tags::RESEARCH_CAP, false),
        _ => return Fixed::ZERO,
    };
    let base = kind.column().map_or(0, |c| cx.dea.base_capacity[c][0]);
    let cap = cx.mods.apply(tag, Fixed::from_int(base)) * staffing;
    if clamp {
        cap.max(Fixed::ZERO)
    } else {
        cap
    }
}

/// `GravityPenalties` read as the original lays it out: the three
/// `Efficiency` values, then the three `Maintenance` values; past that, 0.
fn gravity_penalty(dea: &DeaTables, level: usize) -> Fixed {
    let p = &dea.gravity_penalties;
    match level {
        0..=2 => p[level][0],
        3..=5 => p[level - 3][1],
        _ => Fixed::ZERO,
    }
}

/// `0x669a70`: an area's efficiency from its starting value `e` and tag.
pub fn efficiency(cx: &Context<'_>, tag: Tag, e: Fixed, planet: &Planet) -> Fixed {
    let mut e = (e + cx.mods.add(tag)).max(Fixed::ZERO);
    e = e * cx.mods.mul(tag);
    e = e * cx.conditions.region_factor;
    let g = cx.dea.gravity_effects[usize::from(planet.body.gravity.min(4))]
        [usize::from(cx.species.gravity.min(4))];
    let mut level = i64::from(g);
    if level > 0 {
        level = (level + cx.mods.add(tags::GRAVITY).trunc()).max(0);
    }
    e = e * gravity_penalty(cx.dea, level as usize);
    let unrest = cx
        .dea
        .unrest_penalties
        .get(cx.conditions.unrest)
        .copied()
        .unwrap_or(Fixed::ZERO);
    e = e * unrest;
    e = e * cx.conditions.pollution_factor;
    e = e * cx.conditions.colony_factor;
    e.max(Fixed::ZERO)
}

/// A `[species][terrain]` table read as the original reads it: one flat
/// run of 63 integers, so terrain 3 is the next species' terrain 0.
fn by_species_terrain(t: &[[i64; 3]; 21], species: i64, terrain: u8) -> i64 {
    usize::try_from(species)
        .ok()
        .map(|s| s * 3 + usize::from(terrain))
        .and_then(|i| t.get(i / 3).map(|row| row[i % 3]))
        .unwrap_or(0)
}

/// Region slot 7: the region's fertility level for the race, 1 to 9.
fn fertility(cx: &Context<'_>, region: &Region) -> usize {
    if region.ecosystem == NO_REGION {
        return 1;
    }
    let d = (i64::from(region.ecosystem) + 2).clamp(0, 4) as usize;
    usize::from(cx.population.fertility[d][usize::from(cx.species.class.min(7))])
}

/// Region slot 6 (`0x6694d0`): the mineral level, 0 to 5, from the planet's
/// minerals and the race's skill with the region's terrain.
fn mineral_level(cx: &Context<'_>, planet: &Planet, region: &Region) -> usize {
    let m = i64::from(planet.body.minerals);
    if !(0..=20).contains(&cx.species.family) {
        return m.clamp(0, 5) as usize;
    }
    let adj = by_species_terrain(&cx.dea.mineral_terrain, cx.species.family, region.terrain);
    (m + adj).clamp(0, 5) as usize
}

/// One area's output into the region's ledger (area slot 29).
fn area_output(
    cx: &Context<'_>,
    kind: AreaKind,
    staffing: Fixed,
    planet: &Planet,
    region: &Region,
    ledger: &mut Ledger,
) {
    match kind {
        AreaKind::Farm => {
            // `0x66ac50`: farms work only within `4 + BioHRing` climate
            // classes of ideal.
            let reach = cx.mods.add(tags::FARM_RING).trunc() + 4;
            if i64::from(cx.species.class) > reach {
                return;
            }
            let f = fertility(cx, region);
            let e0 = cx
                .dea
                .fertility_efficiency
                .get(f.wrapping_sub(1))
                .copied()
                .unwrap_or(Fixed::ZERO);
            let mut mods = cx.mods.clone();
            if e0 > Fixed::ZERO && f > 2 {
                let mut bonus = Fixed::from_int(by_species_terrain(
                    &cx.dea.fertility_terrain,
                    cx.species.family,
                    region.terrain,
                ));
                if f == 3 {
                    bonus = bonus.div_int(2);
                } else if f >= 8 {
                    bonus = bonus * Fixed::from_int(2);
                }
                mods.push(tags::FARM_EFF, crate::modifiers::Combine::Add, bonus);
            }
            let cx2 = Context { mods: &mods, ..*cx };
            let e = efficiency(&cx2, tags::FARM_EFF, e0, planet);
            ledger.bio += capacity(cx, kind, staffing) * e;
        }
        AreaKind::Mine => {
            // `0x66ddc0`: the region factor applies here and again in the
            // efficiency step.
            let level = mineral_level(cx, planet, region);
            let e0 = Fixed::from_int(cx.dea.mine_efficiency[level]) * cx.conditions.region_factor;
            let e = efficiency(cx, tags::MINE_EFF, e0, planet);
            ledger.minerals += capacity(cx, kind, staffing) * e;
        }
        AreaKind::Research => {
            let e0 = Fixed::from_int(cx.dea.base_capacity[3][1]);
            let e = efficiency(cx, tags::RESEARCH_EFF, e0, planet);
            ledger.research += capacity(cx, kind, staffing) * e;
        }
        AreaKind::Industry => {
            // `0x66cb40`: what industry asks for; it is used up against the
            // planet's stocks in the industry step, not ported yet.
            let e0 = Fixed::from_int(cx.dea.base_capacity[2][1]);
            let e = efficiency(cx, tags::INDUSTRY_EFF, e0, planet);
            let cap = capacity(cx, kind, staffing);
            let conv = |tag: Tag, col: usize| {
                let level = cx.mods.add(tag).trunc().clamp(0, 6) as usize;
                cx.dea.factory_conversion[level][col]
            };
            ledger.industry_minerals_wanted += (e * cap * conv(tags::INDUSTRY_CONV, 0)).div_int(10);
            // Slot 44: a second input when `ManuCapB` gives capacity.
            let cap_b =
                (cx.mods.apply(tags::INDUSTRY_CAP_B, Fixed::ZERO) * staffing).max(Fixed::ZERO);
            if cap_b > Fixed::ZERO {
                ledger.industry_bio_wanted +=
                    (e * cap_b * conv(tags::INDUSTRY_CONV_B, 1)).div_int(10);
            }
        }
        _ => {}
    }
}

/// Region slot 19 (`0x6bec50`): one region's ledger.
pub fn region_ledger(
    cx: &Context<'_>,
    planet: &Planet,
    region: &Region,
    staffing: Fixed,
) -> Ledger {
    let m = cx.mods;
    let p = region.population;
    let mut l = Ledger {
        bio_food_needed: p * cx.species.bio_food,
        mineral_food_needed: p * cx.species.mineral_food,
        ..Ledger::default()
    };
    for kind in region.areas.iter() {
        area_output(cx, kind, staffing, planet, region, &mut l);
    }
    l.minerals += (cx.base.mineral_per_pop + m.add(tags::MINERALS_PER_POP))
        * p
        * m.mul(tags::MINERALS_PER_POP);
    l.bio += (cx.base.bio_per_pop + m.add(tags::BIO_PER_POP)) * p * m.mul(tags::BIO_PER_POP);
    l.bio += m.add(tags::BIO_OUTPUT) * m.mul(tags::BIO_OUTPUT);
    l.research += (cx.base.research_per_pop + m.add(tags::RESEARCH_PER_POP))
        * p
        * m.mul(tags::RESEARCH_PER_POP);

    // Rare goods (`0x669400`, `0x6692c0`).
    let eco = i64::from(region.ecosystem);
    let eco_row = (eco > -3).then(|| (eco + 2).clamp(0, 4) as usize);
    let mut bio_rare = cx.dea.biodiversity[usize::from(planet.body.biodiversity.min(4))];
    if let Some(r) = eco_row {
        bio_rare = bio_rare * cx.dea.ecosystem[r][0];
    }
    let bio_rare =
        (l.bio * bio_rare * cx.base.rare_bio_tune * m.mul(tags::BIO_RARE)).max(Fixed::ZERO);
    let mine_eff =
        Fixed::from_int(cx.dea.mine_efficiency[usize::from(planet.body.minerals.min(5))]);
    let mine_rare = (l.minerals * mine_eff * cx.base.rare_mineral_tune * m.mul(tags::MINE_RARE))
        .max(Fixed::ZERO);
    l.rare += bio_rare.trunc() + mine_rare.trunc();

    l.pollution_from_mining = l.minerals * cx.base.pollution_per_mineral * m.mul(tags::POLLUTION);
    l.pollution_from_people = p
        * (cx.base.pollution_per_pop + m.add(tags::POLLUTION_PER_POP))
        * m.mul(tags::POLLUTION_PER_POP);
    let mut absorbed = m.add(tags::POLLUTION_ABSORBED);
    if absorbed > Fixed::ZERO {
        absorbed = absorbed * p;
    }
    let eco_absorbed = eco_row.map_or(Fixed::ZERO, |r| cx.dea.ecosystem[r][1]);
    l.pollution_absorbed = (eco_absorbed + absorbed) * m.mul(tags::POLLUTION_ABSORBED);
    l
}

/// The share of a need that was met (`0x699100`): 1 unless production fell
/// short, then produced / needed.
pub fn met(produced: Fixed, needed: Fixed) -> Fixed {
    if produced < needed {
        produced.checked_div(needed).unwrap_or(Fixed::ONE)
    } else {
        Fixed::ONE
    }
}

/// The food share growth reads (`0x6bccc0`): bio and mineral food met,
/// weighted by the race's `BioFood` and `MinFood`. With both weights 0 the
/// original divides by zero; the port takes the race as fed.
pub fn food_share(ledger: &Ledger, bio_weight: Fixed, mineral_weight: Fixed) -> Fixed {
    let x = met(ledger.bio, ledger.bio_food_needed);
    let y = met(ledger.minerals, ledger.mineral_food_needed);
    (x * bio_weight + y * mineral_weight)
        .checked_div(bio_weight + mineral_weight)
        .unwrap_or(Fixed::ONE)
}

/// The planet's population, jobs and staffing.
pub fn planet_staffing(dea: &DeaTables, planet: &Planet) -> (Fixed, Fixed, Fixed) {
    let regions = &planet.body.regions;
    let people = regions.iter().fold(Fixed::ZERO, |a, r| a + r.population);
    let jobs = regions
        .iter()
        .flat_map(|r| r.areas.iter())
        .fold(Fixed::ZERO, |a, k| a + jobs(dea, k));
    (people, jobs, staffing(people, jobs))
}

/// One turn of a planet's economy: staffing, then every region's ledger,
/// summed.
pub fn planet_ledger(cx: &Context<'_>, planet: &Planet) -> Ledger {
    let (_, _, s) = planet_staffing(cx.dea, planet);
    let mut total = Ledger::default();
    for region in &planet.body.regions {
        total.add(&region_ledger(cx, planet, region, s));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_fill_like_the_original() {
        let mut a = Areas::default();
        assert!(a.add(1));
        assert!(a.add(8));
        assert!(a.add(4));
        assert!(!a.add(2));
        assert!(!a.add(8));
        assert_eq!(
            a.0,
            [
                Some(AreaKind::Farm),
                Some(AreaKind::Research),
                Some(AreaKind::Spaceport)
            ]
        );
        let mut b = Areas::default();
        assert!(!b.add(0));
        assert!(b.add(9));
        assert!(b.add(2));
        assert_eq!(b.0, [Some(AreaKind::Mine), None, None]);
    }

    #[test]
    fn food_met() {
        let f = Fixed::from_int;
        let half = Fixed::from_ratio(1, 2).unwrap();
        let l = Ledger {
            bio: f(3),
            bio_food_needed: f(6),
            minerals: f(9),
            mineral_food_needed: f(2),
            ..Ledger::default()
        };
        assert_eq!(met(f(3), f(6)), half);
        assert_eq!(met(f(9), f(2)), Fixed::ONE);
        assert_eq!(met(Fixed::ZERO, Fixed::ZERO), Fixed::ONE);
        // (0.5 × 3 + 1 × 1) / 4
        assert_eq!(food_share(&l, f(3), f(1)), Fixed::from_ratio(5, 8).unwrap());
        assert_eq!(food_share(&l, Fixed::ZERO, Fixed::ZERO), Fixed::ONE);
    }

    #[test]
    fn staffing_shares() {
        let f = Fixed::from_int;
        assert_eq!(staffing(Fixed::ZERO, f(5)), Fixed::ZERO);
        assert_eq!(staffing(f(10), f(5)), Fixed::ONE);
        assert_eq!(staffing(f(5), f(5)), Fixed::ONE);
        assert_eq!(staffing(f(1), f(4)), Fixed::from_ratio(1, 4).unwrap());
        assert_eq!(staffing(f(3), Fixed::ZERO), Fixed::ONE);
    }

    #[test]
    fn flat_species_terrain_lookup() {
        let mut t = [[0i64; 3]; 21];
        t[1] = [1, 2, 3];
        t[2][0] = 7;
        assert_eq!(by_species_terrain(&t, 1, 2), 3);
        assert_eq!(by_species_terrain(&t, 1, 3), 7);
        assert_eq!(by_species_terrain(&t, 20, 3), 0);
        assert_eq!(by_species_terrain(&t, -1, 0), 0);
    }
}
