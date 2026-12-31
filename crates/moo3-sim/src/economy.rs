//! Planet economy: economy areas (DEAs), staffing, and what each region
//! produces each turn (plan item 3.6). See
//! `docs/reverse-engineering/economy-turn.md`.
//!
//! Ported so far: the areas a homeworld starts with, jobs and staffing,
//! area capacity and efficiency, the output of every producing area, each
//! region's per-population output, rare goods, pollution and food needs,
//! the food balance, industry against the planet's stocks, and the gross
//! product. Not yet: taxes, buildings, and the values the original keeps
//! on regions and colonies that start at 1 (see [`Conditions`]).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x669ea0: Area slot 14: counts its labourers by race and species.
// - 0x66aaa0: Farm area capacity (area slot 18).
// - 0x66c8b0: Industry area capacity (area slot 18).
// - 0x66c9c0: Industry area slot 44: the second input's capacity (ManuCapB).
// - 0x66d120: Military area capacity (area slot 18).
// - 0x66dc20: Mining area capacity (area slot 18), same shape as farm and industry.
// - 0x66e2d0: Recreation area capacity (area slot 18).
// - 0x6772a0: Empire slot 31: the same over its sectors.
// - 0x693010: Sets colony +0x1f8 (planet slot 136) to -1 each turn; the first read fills it.
// - 0x693430: Planet slot 9: clears the colony's turn tallies (ledger fields) before the turn.
// - 0x6b44f0: Zeroes the colony's +0x30 tally each turn.
// - 0x6b5e70: Clears a colony ledger before the turn's sums.
// - 0x6c4320: Sector slot 31: jobs filled over jobs, summed over its planets (planet slot 31).
// - 0x66eb80: Research area slot 18: its capacity.
// - 0x66ece0: Research area slot 29: its efficiency, from BaseCapacity row 2.
// - 0x582d60: Area base figures: jobs, capacity, employees and industry stream.
// - 0x5d6610: Area base figures: jobs, capacity, employees and industry stream.
// - 0x669510: Area base figures: jobs, capacity, employees and industry stream.
// - 0x669530: Area base figures: jobs, capacity, employees and industry stream.
// - 0x669550: Area base figures: jobs, capacity, employees and industry stream.
// - 0x6696e0: Area base figures: jobs, capacity, employees and industry stream.
// - 0x6a4410: Area base figures: jobs, capacity, employees and industry stream.
// - 0x6a44d0: Area base figures: jobs, capacity, employees and industry stream.

use moo3_core::{Fixed, StableHash, StateHasher};
use moo3_data::rules::dea::{DeaTables, READ_AREAS};
use moo3_data::rules::population::PopulationTables;

use crate::modifiers::{Entry, Modifiers, Tag};
use crate::population::NO_REGION;
use crate::system::{Body, Planet, Region};

/// An economy area's type, numbered as the original numbers them
/// (`0x669720`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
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

    /// The column in the per-area tables (`BaseCapacity`, `PopulationReq`).
    pub(crate) fn column(self) -> Option<usize> {
        let i = usize::from(self.code()) - 1;
        (i < READ_AREAS).then_some(i)
    }
}

/// A region's economy areas: two general slots and a spaceport slot
/// (region `+0x64`, `+0x68`, `+0x6c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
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
    pub surplus_mineral_value: Fixed,
    pub industrial_mineral_value: Fixed,
    pub mineral_food_value: Fixed,
    pub rare_mineral_tune: Fixed,
    pub mineral_per_pop: Fixed,
    pub surplus_bio_value: Fixed,
    pub industrial_bio_value: Fixed,
    pub bio_food_value: Fixed,
    pub rare_bio_tune: Fixed,
    pub bio_per_pop: Fixed,
    pub industry_au_per_output: Fixed,
    pub cement_per_pop: Fixed,
    pub research_per_pop: Fixed,
    pub pollution_per_pop: Fixed,
    pub pollution_per_mineral: Fixed,
    pub pollution_per_cement: Fixed,
}

impl BaseValues {
    pub fn new(t: &DeaTables) -> Self {
        let v = |row: usize| t.base_values.get(row).map_or(Fixed::ZERO, |&(_, x)| x);
        Self {
            surplus_mineral_value: v(0),
            industrial_mineral_value: v(1),
            mineral_food_value: v(2),
            rare_mineral_tune: v(3),
            mineral_per_pop: v(4),
            surplus_bio_value: v(5),
            industrial_bio_value: v(6),
            bio_food_value: v(7),
            rare_bio_tune: v(8),
            bio_per_pop: v(9),
            industry_au_per_output: v(10),
            cement_per_pop: v(11),
            research_per_pop: v(13),
            pollution_per_pop: v(14),
            pollution_per_mineral: v(15),
            pollution_per_cement: v(16),
        }
    }
}

/// What a planet produced and needs this turn: the sum of its regions'
/// ledgers (`0x6b5ba0`), then the food balance and industry. Fields carry
/// the original's ledger offsets (the ledger sits at colony `+0xd0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Ledger {
    /// `+0x00`: population × the race's `BioFood` share.
    pub bio_food_needed: Fixed,
    /// `+0x08`: population × the race's `MinFood` share.
    pub mineral_food_needed: Fixed,
    /// `+0x10`: bio goods industry asks for.
    pub industry_bio_wanted: Fixed,
    /// `+0x18`: minerals industry asks for.
    pub industry_minerals_wanted: Fixed,
    /// `+0x20`: bio goods produced.
    pub bio: Fixed,
    /// `+0x28`: minerals produced.
    pub minerals: Fixed,
    /// `+0x30`.
    pub research: Fixed,
    /// `+0x60`: industry output.
    pub industry: Fixed,
    /// `+0x68`: value in AU from rare goods and industry, a whole number.
    pub au: i64,
    /// `+0x70`, `+0x80`: food eaten.
    pub bio_eaten: Fixed,
    pub minerals_eaten: Fixed,
    /// `+0x78`, `+0x88`: used up by industry.
    pub bio_used: Fixed,
    pub minerals_used: Fixed,
    /// `+0x90`, `+0x98`: produced minus food needed when below 0, else 0.
    pub bio_shortage: Fixed,
    pub mineral_shortage: Fixed,
    /// `+0xa0`, `+0xa8`: produced minus food needed minus what industry
    /// asks for.
    pub bio_balance: Fixed,
    pub mineral_balance: Fixed,
    /// `+0xb0`, `+0xb8`: produced and shared, less what people ate (taken
    /// off in the sharing's second pass) and what industry used.
    pub bio_stock: Fixed,
    pub mineral_stock: Fixed,
    /// `+0xc0`.
    pub pollution_from_people: Fixed,
    /// `+0xc8`.
    pub pollution_from_mining: Fixed,
    /// `+0xd0`.
    pub pollution_from_industry: Fixed,
    /// `+0xd8`.
    pub pollution_absorbed: Fixed,
    /// Planet `+0x34` (planet slot 22): the planet's gross product.
    pub gross_product: i64,
    /// Planet `+0x38` (planet slot 23): what its spaceports earned by
    /// trade with others ([`crate::spaceports`]).
    pub trade: i64,
    /// Planet `+0x48` (planet slot 31): the idle share of people times the
    /// tax rate. Forced labour and the colony factor read it a turn later.
    pub idle: Fixed,
    /// Planet `+0x170` (slot 31): the smaller of people and jobs. The next
    /// turn's colony factor reads it.
    pub employed: Fixed,
    /// Slot 31's staffing, which each area keeps (`+0x28`); government
    /// areas read it the next turn.
    pub staffing: Fixed,
    /// Colony `+0x1f8`: the colony factor the turn worked with, which the
    /// original keeps (and saves) until the next turn clears it; 0 when not
    /// known. Only what a screen shows reads it, so it is not hashed.
    pub factor: Fixed,
}

/// Every fixed-point field of [`Ledger`], in offset order.
macro_rules! ledger_fixed {
    ($m:ident) => {
        $m!(
            bio_food_needed,
            mineral_food_needed,
            industry_bio_wanted,
            industry_minerals_wanted,
            bio,
            minerals,
            research,
            industry,
            bio_eaten,
            bio_used,
            minerals_eaten,
            minerals_used,
            bio_shortage,
            mineral_shortage,
            bio_balance,
            mineral_balance,
            bio_stock,
            mineral_stock,
            pollution_from_people,
            pollution_from_mining,
            pollution_from_industry,
            pollution_absorbed
        )
    };
}

impl Ledger {
    /// Sets every fixed-point field from `values`, in offset order (as a
    /// saved colony keeps them); missing values leave a field as it is.
    pub fn set_fixed(&mut self, values: &[Fixed]) {
        let mut it = values.iter().copied();
        macro_rules! set {
            ($($f:ident),*) => { $( if let Some(v) = it.next() { self.$f = v; } )* };
        }
        ledger_fixed!(set);
    }

    /// `0x6b5ba0`: add another ledger in.
    fn add(&mut self, o: &Ledger) {
        macro_rules! add {
            ($($f:ident),*) => { $( self.$f += o.$f; )* };
        }
        ledger_fixed!(add);
        self.au += o.au;
        self.gross_product += o.gross_product;
    }
}

impl StableHash for Ledger {
    fn stable_hash(&self, h: &mut StateHasher) {
        macro_rules! hash {
            ($($f:ident),*) => { $( h.value(&self.$f); )* };
        }
        ledger_fixed!(hash);
        h.i64(self.au);
        h.i64(self.gross_product);
        h.i64(self.trade);
        h.value(&self.idle);
        h.value(&self.employed);
        h.value(&self.staffing);
    }
}

/// The race living on a planet, as the economy sees it.
#[derive(Debug, Clone, Copy)]
pub struct Species {
    /// Species family, 0 to 20 for the shipped races.
    pub family: i64,
    /// Climate class of the planet for this race, 0 to 7.
    pub class: u8,
    /// The family the region's minerals are judged by (region slot 6):
    /// `family`, or -1 in an empty region, which has no skill with its
    /// terrain.
    pub mine_family: i64,
    /// Preferred gravity, 0 to 4.
    pub gravity: u8,
    /// `BioFood` and `MinFood` as shares (the table's percentages / 100).
    pub bio_food: Fixed,
    pub mineral_food: Fixed,
}

/// What a region's economy reads instead of the owner's race, where its
/// people are another people or it is empty.
///
/// The original's lookups (region slot 41, `0x6c0160`) take a flag. With
/// it clear, as economy areas, unrest and growth ask, the region's own
/// people's `racemodifiers` row counts, and an empty region has none.
/// With it set, as a region's output per person asks, the owner's row
/// counts whoever lives there (empire slot 46, `0x6763f0`).
#[derive(Debug, Clone)]
pub struct Local {
    /// The people here; in an empty region the planet's most numerous
    /// (region slot 24, `0x6bf9c0`).
    pub species: Species,
    /// Their own row of race modifiers; none in an empty region.
    pub row: Vec<Entry>,
    /// How many entries the owner's row has, at the head of the planet's
    /// modifiers, which `row` replaces.
    pub owner_row: usize,
}

impl Local {
    /// `mods`, a list that starts with the owner's row, with the people's
    /// row in its place.
    pub fn swap(&self, mods: &Modifiers) -> Modifiers {
        let rest = mods.0.get(self.owner_row..).unwrap_or_default();
        Modifiers(self.row.iter().chain(rest).copied().collect())
    }
}

/// Values the original keeps on regions and colonies that multiply
/// efficiency. All start at their neutral values; what changes them is not
/// ported yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conditions {
    /// Region slot 10: the region's infrastructure (region `+0x40`,
    /// [`crate::system::Region::infrastructure`]).
    pub region_factor: Fixed,
    /// Region slot 47 (`0x6be9c0`): 1 minus a share from the colony's
    /// pollution; 1 with none.
    pub pollution_factor: Fixed,
    /// Planet slot 136 (`0x698ba0`, [`planet_factor`]); 1 by default.
    pub colony_factor: Fixed,
    /// Region unrest level (region `+0x1c`), 0 content to 5 subjugated.
    pub unrest: usize,
    /// The planet's tax rate plus its parent's (planet slot 40, colony
    /// `+0x80`); 0 until government is ported.
    pub tax_rate: Fixed,
    /// The owner's slave oppression (empire `+0x204`): forced labourers
    /// add a tenth of it each to their area's capacity.
    pub slave_oppression: i64,
}

impl Default for Conditions {
    fn default() -> Self {
        Self {
            region_factor: Fixed::ONE,
            pollution_factor: Fixed::ONE,
            colony_factor: Fixed::ONE,
            unrest: 0,
            tax_rate: Fixed::ZERO,
            slave_oppression: 0,
        }
    }
}

/// Tags the economy reads.
mod tags {
    use super::Tag;
    pub const FARM_CAP: Tag = Tag::new("BioHaCap");
    pub const FARM_EFF: Tag = Tag::new("BioHaEff");
    pub const FARM_RING: Tag = Tag::new("BioHRing");
    pub const SPACEPORT_CAP: Tag = Tag::new("SPortCap");
    pub const MINE_CAP: Tag = Tag::new("MineCap");
    pub const MINE_EFF: Tag = Tag::new("MineEff");
    pub const INDUSTRY_CAP: Tag = Tag::new("ManufCap");
    pub const INDUSTRY_CAP_B: Tag = Tag::new("ManuCapB");
    pub const INDUSTRY_EFF: Tag = Tag::new("ManufEff");
    pub const INDUSTRY_CONV: Tag = Tag::new("ManuConv");
    pub const INDUSTRY_CONV_B: Tag = Tag::new("ManuConB");
    pub const RESEARCH_CAP: Tag = Tag::new("ReseaCap");
    pub const GOVERNMENT_CAP: Tag = Tag::new("GovCap");
    pub const MILITARY_CAP: Tag = Tag::new("MilCap");
    pub const RECREATION_CAP: Tag = Tag::new("RecCap");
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
    pub const CEMENT_PER_POP: Tag = Tag::new("CemprPop");
    pub const CRAFTS: Tag = Tag::new("CraftsMa");
    pub const BIO_SURPLUS: Tag = Tag::new("BioHaSur");
    pub const MINE_SURPLUS: Tag = Tag::new("MineSur");
    pub const ADD_GOLD: Tag = Tag::new("mAddGold");
}

/// Everything one turn of the economy reads.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub dea: &'a DeaTables,
    pub base: &'a BaseValues,
    pub population: &'a PopulationTables,
    pub species: Species,
    pub mods: &'a Modifiers,
    /// Extra modifiers a region gets in each unrest state
    /// (`UnrestEffects`, added by `0x686580`); empty for none.
    pub state_mods: &'a [Modifiers],
    pub conditions: Conditions,
    /// The technologies, for what buildings do.
    pub research: &'a crate::research::ResearchRules,
    /// For each region of the planet, who lives there when it is not the
    /// owner's own people; empty when every region is theirs.
    pub locals: &'a [Option<Local>],
}

impl Context<'_> {
    /// Who lives in region `index`, when not the owner's own people.
    fn local(&self, index: usize) -> Option<&Local> {
        self.locals.get(index)?.as_ref()
    }

    /// Runs `f` in the context of one economy area of region `index`: its
    /// buildings' values come first on the list (`0x667cb0` asks them
    /// before the region), and the region's own people's race counts
    /// ([`Local`]).
    pub(crate) fn in_area<R>(
        &self,
        region: &Region,
        index: usize,
        slot: usize,
        f: impl FnOnce(&Context<'_>) -> R,
    ) -> R {
        let buildings = region.area_buildings.get(slot).map_or(&[][..], |b| &b[..]);
        let local = self.local(index);
        if buildings.is_empty() && local.is_none() {
            return f(self);
        }
        let mut m = Modifiers(Vec::new());
        for &id in buildings {
            m.0.extend_from_slice(crate::planet_buildings::values(self.research, id));
        }
        match local {
            Some(l) => m.0.extend(l.swap(self.mods).0),
            None => m.0.extend_from_slice(&self.mods.0),
        }
        f(&Context {
            mods: &m,
            species: local.map_or(self.species, |l| l.species),
            ..*self
        })
    }
}

/// Jobs an area offers before its buildings: `PopulationReq` row 0 for
/// its type (area slot 32, `0x669880`, which adds its buildings'
/// `Employee` values; see [`planet_staffing`]).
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

/// Area slot 18 without its bonus: `(BaseCapacity + add) × mul ×
/// staffing`. See [`capacity_with`].
pub fn capacity(cx: &Context<'_>, kind: AreaKind, staffing: Fixed) -> Fixed {
    capacity_with(cx, kind, staffing, 0)
}

/// `0x66a790`: what an area's forced labourers add to its capacity, a
/// tenth of the owner's slave oppression each when that is above 0 (the
/// robots' term is left out: the shipped data makes none).
pub fn labour_bonus(cx: &Context<'_>, labourers: i64) -> Fixed {
    let o = cx.conditions.slave_oppression;
    if labourers <= 0 || o <= 0 {
        return Fixed::ZERO;
    }
    Fixed::from_ratio(labourers.saturating_mul(o), 10).unwrap_or(Fixed::ZERO)
}

/// Area slot 18 asked with its bonus (the output's way): `(BaseCapacity +
/// add) × mul × staffing`, plus [`labour_bonus`] for the area's
/// `labourers`. Farms clamp at 0 before the bonus, mines and industry
/// after it; research, government and recreation never clamp. Military
/// areas and spaceports take no bonus. A spaceport's capacity is how far
/// it trades ([`crate::spaceports::Port::range`]).
pub fn capacity_with(cx: &Context<'_>, kind: AreaKind, staffing: Fixed, labourers: i64) -> Fixed {
    let tag = match kind {
        AreaKind::Farm => tags::FARM_CAP,
        AreaKind::Mine => tags::MINE_CAP,
        AreaKind::Industry => tags::INDUSTRY_CAP,
        AreaKind::Research => tags::RESEARCH_CAP,
        AreaKind::Government => tags::GOVERNMENT_CAP,
        AreaKind::Military => tags::MILITARY_CAP,
        AreaKind::Recreation => tags::RECREATION_CAP,
        AreaKind::Spaceport => tags::SPACEPORT_CAP,
    };
    let base = kind.column().map_or(0, |c| cx.dea.base_capacity[c][0]);
    let cap = cx.mods.apply(tag, Fixed::from_int(base)) * staffing;
    let bonus = || labour_bonus(cx, labourers);
    match kind {
        AreaKind::Farm => cap.max(Fixed::ZERO) + bonus(),
        AreaKind::Mine | AreaKind::Industry => (cap + bonus()).max(Fixed::ZERO),
        AreaKind::Military | AreaKind::Spaceport => cap,
        _ => cap + bonus(),
    }
}

/// An area's capacity without its bonus, with its buildings' values: what
/// forced labour fills it up to.
pub fn area_capacity(
    cx: &Context<'_>,
    region: &Region,
    index: usize,
    slot: usize,
    staffing: Fixed,
) -> Fixed {
    let Some(kind) = region.areas.0.get(slot).copied().flatten() else {
        return Fixed::ZERO;
    };
    cx.in_area(region, index, slot, |cx| capacity(cx, kind, staffing))
}

/// `GravityPenalties` read as the original lays it out: the three
/// `Efficiency` values, then the three `Maintenance` values; past that, 0.
pub(crate) fn gravity_penalty(dea: &DeaTables, level: usize) -> Fixed {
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

/// `0x6692e0` without modifiers: the `GravityPenalties` efficiency for a
/// planet's gravity against the race's preferred one.
pub(crate) fn gravity_efficiency(cx: &Context<'_>, planet: &Planet) -> Fixed {
    let g = cx.dea.gravity_effects[usize::from(planet.body.gravity.min(4))]
        [usize::from(cx.species.gravity.min(4))];
    gravity_penalty(cx.dea, usize::from(g))
}

/// Region slot 7: the region's fertility level for the race, 1 to 9.
pub(crate) fn fertility(cx: &Context<'_>, region: &Region) -> usize {
    fertility_level(cx.population, region.ecosystem, cx.species.class)
}

/// Region slot 7 (`0x6bc3c0`) for a region's ecosystem and a species'
/// climate class on the planet.
pub fn fertility_level(tables: &PopulationTables, ecosystem: i8, class: u8) -> usize {
    if ecosystem == NO_REGION {
        return 1;
    }
    let d = (i64::from(ecosystem) + 2).clamp(0, 4) as usize;
    usize::from(tables.fertility[d][usize::from(class.min(7))])
}

/// Region slot 44 (`0x6bf8a0`): the jobs in a region, its own buildings'
/// and each economy area's with its buildings.
pub(crate) fn region_jobs(
    dea: &DeaTables,
    research: &crate::research::ResearchRules,
    region: &Region,
) -> Fixed {
    use crate::planet_buildings::jobs as building_jobs;
    let mut total = building_jobs(research, &region.buildings);
    for (slot, kind) in region.areas.0.iter().enumerate() {
        if let Some(kind) = *kind {
            total += jobs(dea, kind) + building_jobs(research, &region.area_buildings[slot]);
        }
    }
    total
}

/// Region slot 6 (`0x6694d0`): the mineral level, 0 to 5, from the planet's
/// minerals and the race's skill with the region's terrain.
pub(crate) fn mineral_level(cx: &Context<'_>, planet: &Planet, region: &Region) -> usize {
    level_of(cx, planet.body.minerals, region.terrain)
}

/// `0x6694d0` for a body's `minerals` and a region's `terrain`.
fn level_of(cx: &Context<'_>, minerals: u8, terrain: u8) -> usize {
    mineral_rating(cx.dea, minerals, cx.species.mine_family, terrain)
}

/// `0x6694d0`: how rich a region's minerals are, 0 to 5, for the species
/// that mines it. A number that is no species (the original's 255) leaves
/// the planet's own rating.
pub fn mineral_rating(dea: &DeaTables, minerals: u8, species: i64, terrain: u8) -> usize {
    let m = i64::from(minerals);
    if !(0..=20).contains(&species) {
        return m.clamp(0, 5) as usize;
    }
    let adj = by_species_terrain(&dea.mineral_terrain, species, terrain);
    (m + adj).clamp(0, 5) as usize
}

/// `0x6695e0`: a fertility level's farm efficiency, with the race's
/// terrain bonus from fertility 3 up (half at 3, double from 8).
pub(crate) fn farm_base(cx: &Context<'_>, f: usize, terrain: u8) -> Fixed {
    let e0 = cx
        .dea
        .fertility_efficiency
        .get(f.wrapping_sub(1))
        .copied()
        .unwrap_or(Fixed::ZERO);
    if e0 > Fixed::ZERO && f > 2 {
        let mut bonus = Fixed::from_int(by_species_terrain(
            &cx.dea.fertility_terrain,
            cx.species.family,
            terrain,
        ));
        if f == 3 {
            bonus = bonus.div_int(2);
        } else if f >= 8 {
            bonus = bonus * Fixed::from_int(2);
        }
        return e0 + bonus;
    }
    e0
}

/// `0x6692e0`: a body's gravity factor for the race, without `GravPen`.
fn body_gravity(cx: &Context<'_>, gravity: u8) -> Fixed {
    gravity_factor(cx.dea, gravity, cx.species.gravity)
}

/// `0x6692e0` without modifiers: the `GravityPenalties` efficiency of a
/// body's `gravity` (0 to 4) for a race that prefers `preferred`.
pub fn gravity_factor(dea: &DeaTables, gravity: u8, preferred: u8) -> Fixed {
    let g = dea.gravity_effects[usize::from(gravity.min(4))][usize::from(preferred.min(4))];
    gravity_penalty(dea, usize::from(g))
}

/// What a planet's moons add to its mines and farms (planet slot 47,
/// `0x699cf0`, then each moon's slot 33, `0x6b1a20`).
///
/// The planet's figure is the average over its regions of
/// `(MineEfficiency[level] + MineEff add) × MineEff mul × gravity` (and the
/// same for farms, with `BioHaEff`), read from the planet's own modifiers,
/// not the owner's. Farms count the race's own picks too (`race`), as
/// `0x66af20` asks `0x6cab60` for them; mines (`0x66df10`) do not. A moon's is the average of its regions' bare
/// `MineEfficiency` (farms: fertility efficiency) times its gravity factor,
/// with `class` the race's climate class there. When the moon's is higher,
/// the planet gets `MineEff` (or `BioHaEff`) `+= (moon - planet) × moon
/// regions / planet regions / 2`.
pub fn moon_bonus(
    cx: &Context<'_>,
    planet: &Planet,
    moons: &[(&Body, u8)],
    race: &[Entry],
) -> Vec<Entry> {
    use crate::modifiers::Combine;
    let n = i64::try_from(planet.body.regions.len()).unwrap_or(0);
    let mut out = Vec::new();
    if n == 0 {
        return out;
    }
    let m = cx.mods;
    let mut fm = m.clone();
    fm.0.extend_from_slice(race);
    let g = body_gravity(cx, planet.body.gravity);
    let (mut mine, mut farm) = (Fixed::ZERO, Fixed::ZERO);
    for r in &planet.body.regions {
        let base =
            Fixed::from_int(cx.dea.mine_efficiency[level_of(cx, planet.body.minerals, r.terrain)]);
        mine += ((base + m.add(tags::MINE_EFF)).max(Fixed::ZERO) * m.mul(tags::MINE_EFF) * g)
            .max(Fixed::ZERO);
        let base = farm_base(cx, fertility(cx, r), r.terrain);
        farm += ((base + fm.add(tags::FARM_EFF)).max(Fixed::ZERO) * fm.mul(tags::FARM_EFF) * g)
            .max(Fixed::ZERO);
    }
    let (mine, farm) = (mine.div_int(n), farm.div_int(n));
    for &(moon, class) in moons {
        let v = i64::try_from(moon.regions.len()).unwrap_or(0);
        if v == 0 {
            continue;
        }
        let mcx = Context {
            species: Species {
                class,
                ..cx.species
            },
            ..*cx
        };
        let (mut mm, mut mf) = (Fixed::ZERO, Fixed::ZERO);
        for r in &moon.regions {
            mm += Fixed::from_int(cx.dea.mine_efficiency[level_of(cx, moon.minerals, r.terrain)]);
            mf += farm_base(&mcx, fertility(&mcx, r), r.terrain);
        }
        let mg = body_gravity(cx, moon.gravity);
        for (sum, planet_figure, tag) in [(mm, mine, tags::MINE_EFF), (mf, farm, tags::FARM_EFF)] {
            let avg = (sum * mg).div_int(v);
            if avg > planet_figure {
                let value = ((avg - planet_figure) * Fixed::from_int(v))
                    .div_int(n)
                    .div_int(2);
                out.push(Entry {
                    tag,
                    op: Combine::Add,
                    value,
                });
            }
        }
    }
    out
}

/// A region's bare mining and farming efficiency (`0x66df10` and
/// `0x66af20`), as the planet screen gives them; `race` is as for
/// [`moon_bonus`].
pub fn region_rates(
    cx: &Context<'_>,
    planet: &Planet,
    region: &Region,
    race: &[Entry],
) -> (Fixed, Fixed) {
    let m = cx.mods;
    let mut fm = m.clone();
    fm.0.extend_from_slice(race);
    let g = body_gravity(cx, planet.body.gravity);
    let rate = |base: Fixed, m: &Modifiers, tag: Tag| {
        ((base + m.add(tag)).max(Fixed::ZERO) * m.mul(tag) * g).max(Fixed::ZERO)
    };
    let mine = cx.dea.mine_efficiency[level_of(cx, planet.body.minerals, region.terrain)];
    let farm = farm_base(cx, fertility(cx, region), region.terrain);
    (
        rate(Fixed::from_int(mine), m, tags::MINE_EFF),
        rate(farm, &fm, tags::FARM_EFF),
    )
}

/// What an economy area made on its last turn, as the area keeps it
/// (`+0x40` on; [`Region::kept`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct AreaFigures {
    /// Food, minerals, industry or test tubes, by the area's kind (slot
    /// 26); a spaceport's local travel and its share of the planet's trade.
    pub made: Fixed,
    /// The food and minerals industry used (slots 28 and 27).
    pub food: Fixed,
    pub minerals: Fixed,
    /// What a government area adds to infrastructure, as a share (slot 45,
    /// less 1).
    pub infrastructure: Fixed,
    /// The unrest a government, military or recreation area takes off (slot
    /// 35).
    pub calm: Fixed,
}

/// The unrest each of a planet's areas of `kind` is shown to take off
/// (`0x583430`): what they take off together, rounded, over their number.
pub fn shown_calm(planet: &Planet, kind: AreaKind) -> i64 {
    let of_kind = |r: &Region| {
        let mut out = (Fixed::ZERO, 0);
        for (area, kept) in r.areas.0.iter().zip(&r.kept) {
            if *area == Some(kind) {
                out = (out.0 + kept.calm, out.1 + 1);
            }
        }
        out
    };
    let regions = planet.body.regions.iter().map(of_kind);
    let (calm, n) = regions.fold((Fixed::ZERO, 0i64), |a, b| (a.0 + b.0, a.1 + b.1));
    calm.round().checked_div(n).unwrap_or(0)
}

/// What the farm or mine in `slot` of region `index` would make with last
/// turn's figures: the governor went by it once
/// ([`crate::PastRules::scraps_by_estimate`]).
pub(crate) fn area_makes(
    cx: &Context<'_>,
    planet: &Planet,
    (index, region): (usize, &Region),
    slot: usize,
    staffing: Fixed,
) -> Fixed {
    let Some(kind) = region.areas.0.get(slot).copied().flatten() else {
        return Fixed::ZERO;
    };
    let n = labourers(region, slot);
    cx.in_area(region, index, slot, |cx| {
        let mut l = Ledger::default();
        area_output(cx, kind, staffing, n, planet, region, &mut l);
        l.bio + l.minerals + l.research
    })
}

/// `0x66ac50`: farms work only within `4 + BioHRing` climate classes of
/// ideal (region slot `0xd4`, `0x6c04e0`, asks the same).
pub fn farms_reach(cx: &Context<'_>) -> bool {
    let reach = cx.mods.add(tags::FARM_RING).trunc() + 4;
    i64::from(cx.species.class) <= reach
}

/// A farm's efficiency in `region`: the fertility level's efficiency,
/// with the race's terrain bonus from fertility 3 up (half at 3, double
/// from 8).
fn farm_efficiency(cx: &Context<'_>, planet: &Planet, region: &Region) -> Fixed {
    let e0 = farm_base(cx, fertility(cx, region), region.terrain);
    efficiency(cx, tags::FARM_EFF, e0, planet)
}

/// A mine's efficiency in `region` (`0x66ddc0`): the region factor
/// applies here and again in the efficiency step.
fn mine_efficiency(cx: &Context<'_>, planet: &Planet, region: &Region) -> Fixed {
    let level = mineral_level(cx, planet, region);
    let e0 = Fixed::from_int(cx.dea.mine_efficiency[level]) * cx.conditions.region_factor;
    efficiency(cx, tags::MINE_EFF, e0, planet)
}

/// What a fully staffed farm and mine would give in `region`
/// (`0x66b0c0` and `0x66e080`): capacity times efficiency. The AI's
/// region score reads these. Unlike output, the farm figure does not ask
/// whether farms reach the region's climate.
pub fn potentials(cx: &Context<'_>, planet: &Planet, region: &Region) -> (Fixed, Fixed) {
    (
        farm_potential(cx, planet, region),
        mine_potential(cx, planet, region),
    )
}

/// The farm's half of [`potentials`].
pub(crate) fn farm_potential(cx: &Context<'_>, planet: &Planet, region: &Region) -> Fixed {
    capacity(cx, AreaKind::Farm, Fixed::ONE) * farm_efficiency(cx, planet, region)
}

/// The mine's half of [`potentials`].
pub(crate) fn mine_potential(cx: &Context<'_>, planet: &Planet, region: &Region) -> Fixed {
    capacity(cx, AreaKind::Mine, Fixed::ONE) * mine_efficiency(cx, planet, region)
}

/// The forced labourers working in a region's area.
pub(crate) fn labourers(region: &Region, slot: usize) -> i64 {
    region
        .labourers
        .get(slot)
        .map_or(0, |l| i64::try_from(l.len()).unwrap_or(i64::MAX))
}

/// One area's output into the region's ledger (area slot 29). Returns what
/// it made; `None` for a farm out of its climate's reach, which keeps its
/// last figure, and for the kinds that make nothing here.
fn area_output(
    cx: &Context<'_>,
    kind: AreaKind,
    staffing: Fixed,
    labourers: i64,
    planet: &Planet,
    region: &Region,
    ledger: &mut Ledger,
) -> Option<Fixed> {
    match kind {
        AreaKind::Farm if farms_reach(cx) => {
            let made =
                capacity_with(cx, kind, staffing, labourers) * farm_efficiency(cx, planet, region);
            ledger.bio += made;
            Some(made)
        }
        AreaKind::Mine => {
            let made =
                capacity_with(cx, kind, staffing, labourers) * mine_efficiency(cx, planet, region);
            ledger.minerals += made;
            Some(made)
        }
        AreaKind::Research => {
            let e0 = Fixed::from_int(cx.dea.base_capacity[3][1]);
            let e = efficiency(cx, tags::RESEARCH_EFF, e0, planet);
            let made = capacity_with(cx, kind, staffing, labourers) * e;
            ledger.research += made;
            Some(made)
        }
        AreaKind::Industry => {
            // `0x66cb40`: what industry asks for; it is used up in the
            // industry step (`industry_apply`).
            let a = industry_area(cx, staffing, labourers, planet);
            ledger.industry_minerals_wanted += a.minerals_wanted();
            if a.cap_bio > Fixed::ZERO {
                ledger.industry_bio_wanted += a.bio_wanted();
            }
            None
        }
        _ => None,
    }
}

/// What an industry area works with (area `+0x40` to `+0x60`).
struct IndustryArea {
    efficiency: Fixed,
    capacity: Fixed,
    /// `FactoryConversionRate` for minerals at the `ManuConv` level.
    mineral_rate: Fixed,
    /// Slot 44: capacity for bio goods from `ManuCapB`.
    cap_bio: Fixed,
    bio_rate: Fixed,
}

impl IndustryArea {
    fn minerals_wanted(&self) -> Fixed {
        (self.efficiency * self.capacity * self.mineral_rate).div_int(10)
    }

    fn bio_wanted(&self) -> Fixed {
        (self.efficiency * self.cap_bio * self.bio_rate).div_int(10)
    }
}

fn industry_area(
    cx: &Context<'_>,
    staffing: Fixed,
    labourers: i64,
    planet: &Planet,
) -> IndustryArea {
    let e0 = Fixed::from_int(cx.dea.base_capacity[2][1]);
    let rate = |tag: Tag, col: usize| {
        let level = cx.mods.add(tag).trunc().clamp(0, 6) as usize;
        cx.dea.factory_conversion[level][col]
    };
    IndustryArea {
        efficiency: efficiency(cx, tags::INDUSTRY_EFF, e0, planet),
        capacity: capacity_with(cx, AreaKind::Industry, staffing, labourers),
        mineral_rate: rate(tags::INDUSTRY_CONV, 0),
        cap_bio: (cx.mods.apply(tags::INDUSTRY_CAP_B, Fixed::ZERO) * staffing).max(Fixed::ZERO),
        bio_rate: rate(tags::INDUSTRY_CONV_B, 1),
    }
}

/// `min(stock, wanted)` as the original picks it.
fn take(stock: Fixed, wanted: Fixed) -> Fixed {
    if stock > wanted {
        wanted
    } else {
        stock
    }
}

/// Area slot 30 (`0x66cdb0`): an industry area takes what it asked for
/// from the planet's stocks and turns it into output, scaled down when the
/// stock fell short.
fn industry_apply(a: &IndustryArea, l: &mut Ledger) -> AreaFigures {
    let mut out = Fixed::ZERO;
    let mut kept = AreaFigures::default();
    let wanted = a.minerals_wanted();
    if wanted > Fixed::ZERO && l.mineral_stock > Fixed::ZERO {
        let used = take(l.mineral_stock, wanted);
        l.mineral_stock -= used;
        l.minerals_used += used;
        kept.minerals = used;
        out = a.efficiency * a.capacity;
        if used < wanted {
            out = out * used.checked_div(wanted).unwrap_or(Fixed::ZERO);
        }
        out = out.max(Fixed::ZERO);
    }
    if a.cap_bio > Fixed::ZERO && a.efficiency > Fixed::ZERO {
        let wanted = a.bio_wanted();
        let used = take(l.bio_stock, wanted);
        if used > Fixed::ZERO && wanted > Fixed::ZERO {
            l.bio_stock -= used;
            l.bio_used += used;
            kept.food = used;
            let mut b = a.efficiency * a.cap_bio;
            if used < wanted {
                b = b * used.checked_div(wanted).unwrap_or(Fixed::ZERO);
            }
            if b > Fixed::ZERO {
                out += b;
            }
        }
    }
    l.industry += out;
    kept.made = out;
    kept
}

/// Region slot 71 (`0x6bfc30`): the region's industry against the planet's
/// ledger: its industry areas, cement from its people, the AU that output
/// is worth, and the pollution it makes.
fn region_industry(
    cx: &Context<'_>,
    planet: &Planet,
    (index, region): (usize, &Region),
    staffing: Fixed,
    l: &mut Ledger,
    kept: &mut [AreaFigures; 3],
) {
    let m = cx.mods;
    let saved = l.industry;
    l.industry = Fixed::ZERO;
    for (slot, kind) in region.areas.0.iter().enumerate() {
        if *kind == Some(AreaKind::Industry) {
            let n = labourers(region, slot);
            let a = cx.in_area(region, index, slot, |cx| {
                industry_area(cx, staffing, n, planet)
            });
            kept[slot] = industry_apply(&a, l);
        }
    }
    l.industry += (cx.base.cement_per_pop + m.add(tags::CEMENT_PER_POP))
        * region.population
        * m.mul(tags::CEMENT_PER_POP);
    let au = (cx.base.industry_au_per_output + m.add(tags::CRAFTS)) * m.mul(tags::CRAFTS);
    l.au += (l.industry * au).trunc();
    l.pollution_from_industry += l.industry * cx.base.pollution_per_cement * m.mul(tags::POLLUTION);
    l.industry += saved;
}

/// Planet slot 21 (`0x69daf0`), step 4: what is eaten, and the balance
/// left for industry. Returns `(eaten, shortage, balance)`.
fn food_balance(produced: Fixed, needed: Fixed, industry_wants: Fixed) -> (Fixed, Fixed, Fixed) {
    let diff = produced - needed;
    let (eaten, shortage) = if diff > Fixed::ZERO {
        (needed, Fixed::ZERO)
    } else {
        (produced, diff)
    };
    (eaten, shortage, diff - industry_wants)
}

/// Planet slot 22 (`0x69e0c0`): the planet's gross product, from the AU of
/// its goods, food eaten, what industry used and what is left over.
pub fn gross_product(cx: &Context<'_>, l: &Ledger, idle: Fixed) -> i64 {
    let m = cx.mods;
    let b = cx.base;
    let mut v = Fixed::from_int(l.au);
    let keep = Fixed::ONE - idle;
    if l.bio_eaten > Fixed::ZERO {
        v += l.bio_eaten * b.bio_food_value;
    }
    if l.bio_used > Fixed::ZERO {
        v += l.bio_used * b.industrial_bio_value;
    }
    if l.bio_stock > Fixed::ZERO {
        v += l.bio_stock * b.surplus_bio_value * m.mul(tags::BIO_SURPLUS) * keep;
    }
    if l.minerals_eaten > Fixed::ZERO {
        v += l.minerals_eaten * b.mineral_food_value;
    }
    if l.minerals_used > Fixed::ZERO {
        v += l.minerals_used * b.industrial_mineral_value;
    }
    if l.mineral_stock > Fixed::ZERO {
        v += l.mineral_stock * b.surplus_mineral_value * m.mul(tags::MINE_SURPLUS) * keep;
    }
    let gold = m.add(tags::ADD_GOLD);
    if gold > Fixed::ZERO {
        v += gold;
    }
    v = v * m.mul(tags::ADD_GOLD);
    v.max(Fixed::ZERO).trunc()
}

/// What `p` people pollute (region slot 19's `+0xc0`): `p × (base +
/// PolprPop add) × PolprPop mul`. The original gathers the `PolprPop`
/// modifiers into the list that still holds the `Pollutio` ones it just
/// read for mining (`0x6bec50` does not clear it between), so the
/// `Pollutio` entries count here too (`original-bugs.md`, row 60).
fn people_pollution(p: Fixed, base: Fixed, m: &Modifiers) -> Fixed {
    p * (base + m.add(tags::POLLUTION_PER_POP) + m.add(tags::POLLUTION))
        * m.mul(tags::POLLUTION_PER_POP)
        * m.mul(tags::POLLUTION)
}

/// Region slot 19 (`0x6bec50`): one region's ledger, and what each of its
/// areas made ([`Region::kept`]).
fn region_ledger(
    cx: &Context<'_>,
    planet: &Planet,
    (index, region): (usize, &Region),
    staffing: Fixed,
    kept: &mut [AreaFigures; 3],
) -> Ledger {
    let m = cx.mods;
    let p = region.population;
    let people = cx.local(index).map_or(cx.species, |l| l.species);
    let mut l = Ledger {
        bio_food_needed: p * people.bio_food,
        mineral_food_needed: p * people.mineral_food,
        ..Ledger::default()
    };
    for (slot, kind) in region.areas.0.iter().enumerate() {
        let Some(kind) = *kind else { continue };
        let n = labourers(region, slot);
        let made = cx.in_area(region, index, slot, |cx| {
            area_output(cx, kind, staffing, n, planet, region, &mut l)
        });
        if let Some(made) = made {
            kept[slot].made = made;
        }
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
    l.au += bio_rare.trunc() + mine_rare.trunc();

    l.pollution_from_mining = l.minerals * cx.base.pollution_per_mineral * m.mul(tags::POLLUTION);
    l.pollution_from_people = people_pollution(p, cx.base.pollution_per_pop, m);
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

/// The share of a need met, from the shortage (planet slot 44): 1, or
/// `(needed + shortage) / needed` when short. Food shared from other
/// planets fills the shortage (see `crate::sharing`).
fn met_after(needed: Fixed, shortage: Fixed) -> Fixed {
    if shortage < Fixed::ZERO {
        (needed + shortage)
            .checked_div(needed)
            .unwrap_or(Fixed::ONE)
    } else {
        Fixed::ONE
    }
}

/// The food share growth reads (`0x6bccc0`): bio and mineral food met,
/// weighted by the race's `BioFood` and `MinFood`. With both weights 0 the
/// original divides by zero; the port takes the race as fed.
pub fn food_share(ledger: &Ledger, bio_weight: Fixed, mineral_weight: Fixed) -> Fixed {
    let x = met_after(ledger.bio_food_needed, ledger.bio_shortage);
    let y = met_after(ledger.mineral_food_needed, ledger.mineral_shortage);
    (x * bio_weight + y * mineral_weight)
        .checked_div(bio_weight + mineral_weight)
        .unwrap_or(Fixed::ONE)
}

/// The planet's population, jobs and staffing. Jobs (planet slot 135,
/// `0x698770`) are the planet's buildings' `Employee` values plus each
/// region's (`0x6bf8a0`): its own buildings' values, then each area's jobs
/// with its buildings' (`0x669880`).
pub fn planet_staffing(
    dea: &DeaTables,
    research: &crate::research::ResearchRules,
    planet: &Planet,
) -> (Fixed, Fixed, Fixed) {
    use crate::planet_buildings::jobs as building_jobs;
    let regions = &planet.body.regions;
    let people = regions.iter().fold(Fixed::ZERO, |a, r| a + r.population);
    let total = regions
        .iter()
        .fold(building_jobs(research, &planet.buildings), |a, r| {
            a + region_jobs(dea, research, r)
        });
    (people, total, staffing(people, total))
}

/// The staffing of a homeworld while its game is made (planet slot 31, run
/// for every empire by `0x4c62d0` once it has its government): the first
/// turn's colony factor, government areas and forced labour go by it. The
/// jobs are those of the areas and what stands in them. The planet's and the
/// regions' own buildings bring theirs through modifier lists that are first
/// built as the galaxy ages (`0x4ac140`), so they do not count yet.
pub(crate) fn first_staffing(
    dea: &DeaTables,
    research: &crate::research::ResearchRules,
    planet: &mut Planet,
    tax_rate: Fixed,
) {
    use crate::planet_buildings::jobs as building_jobs;
    let own = |r: &Region| building_jobs(research, &r.buildings);
    let regions = &planet.body.regions;
    let people = regions.iter().fold(Fixed::ZERO, |a, r| a + r.population);
    let jobs = regions.iter().fold(Fixed::ZERO, |a, r| {
        a + region_jobs(dea, research, r) - own(r)
    });
    planet.economy.employed = jobs.min(people);
    planet.economy.idle = idle_share(people, jobs, tax_rate);
    planet.economy.staffing = staffing(people, jobs);
}

/// Planet `+0x48` (planet slot 31): the idle share of people, times the
/// tax rate.
pub(crate) fn idle_share(people: Fixed, jobs: Fixed, tax_rate: Fixed) -> Fixed {
    if people > Fixed::ZERO && jobs <= people {
        (people - jobs).checked_div(people).unwrap_or(Fixed::ZERO) * tax_rate
    } else {
        Fixed::ZERO
    }
}

/// The colony factor a planet's areas work with. It is worked out when
/// first read in a turn, and kept. With a government area that is before
/// the turn's staffing ([`planet_factor`]); without one it is the first
/// area at work, after it, so the jobs and the idle are this turn's.
pub(crate) fn working_factor(
    dea: &DeaTables,
    research: &crate::research::ResearchRules,
    planet: &Planet,
    tax_rate: Fixed,
) -> Fixed {
    let mut areas = planet.body.regions.iter().flat_map(|r| &r.areas.0);
    if areas.any(|a| *a == Some(AreaKind::Government)) {
        return planet_factor(planet);
    }
    let (people, jobs, _) = planet_staffing(dea, research, planet);
    colony_factor(people, jobs.min(people), idle_share(people, jobs, tax_rate))
}

/// The colony factor of a planet with a government area this turn, from
/// what its last turn left ([`Ledger::employed`], [`Ledger::idle`]) and
/// the people it has now.
pub(crate) fn planet_factor(planet: &Planet) -> Fixed {
    let regions = planet.body.regions.iter();
    let people = regions.fold(Fixed::ZERO, |a, r| a + r.population);
    colony_factor(people, planet.economy.employed, planet.economy.idle)
}

/// The colony factor as the planet stands between turns: the one its turn
/// worked with, or what it would be now where that is not known.
pub fn standing_factor(planet: &Planet) -> Fixed {
    match planet.economy.factor {
        f if f > Fixed::ZERO => f,
        _ => planet_factor(planet),
    }
}

/// Planet slot 136 (`0x698ba0`, colony `+0x1f8`, filled by the first read
/// of a turn): with `u` the employed over the people (slot 133,
/// `0x698850`), `2 - u / (1 - idle)` when `u` is between 0 and 1, else 1.
/// On a planet with a government area the first read is that area's, before
/// the turn's staffing (slot 31), so the employed and the idle are last
/// turn's and the people are this turn's; on any other it comes after it
/// ([`working_factor`]). A planet whose people outnumber its jobs, or grew,
/// works its areas harder.
pub fn colony_factor(people: Fixed, employed: Fixed, idle: Fixed) -> Fixed {
    if people <= Fixed::ZERO {
        return Fixed::ONE;
    }
    let u = employed.checked_div(people).unwrap_or(Fixed::ONE);
    if u >= Fixed::ONE || u <= Fixed::ZERO {
        return Fixed::ONE;
    }
    // In the original's steps: `1 / ((1 - idle - u) / u + 1)`.
    let step = (Fixed::ONE - idle - u)
        .checked_div(u)
        .and_then(|v| Fixed::ONE.checked_div(v + Fixed::ONE));
    step.map_or(Fixed::ONE, |v| Fixed::from_int(2) - v)
}

/// One turn of a planet's economy, in the original's order: every
/// region's output (planet slot 21), the food balance, industry (planet
/// slot 42), then the gross product (planet slot 22).
///
/// Industry and the gross product come later ([`planet_industry`]), when
/// the empire's planets have shared their goods.
///
/// `meal` is what Harvesters there ate before anything was made. `kept`
/// takes what each region's areas made.
pub fn planet_ledger(
    cx: &Context<'_>,
    planet: &Planet,
    meal: &crate::harvesters::Meal,
    kept: &mut [[AreaFigures; 3]],
) -> Ledger {
    let (people, jobs, s) = planet_staffing(cx.dea, cx.research, planet);
    let mut l = Ledger {
        bio: meal.bio,
        minerals: meal.minerals,
        ..Ledger::default()
    };
    let idle = idle_share(people, jobs, cx.conditions.tax_rate);
    each_region(cx, planet, |rcx, at| {
        l.add(&region_ledger(rcx, planet, at, s, &mut kept[at.0]));
    });
    let (eaten, shortage, balance) = food_balance(l.bio, l.bio_food_needed, l.industry_bio_wanted);
    l.bio_stock = l.bio;
    l.bio_eaten = eaten;
    l.bio_shortage = shortage;
    l.bio_balance = balance;
    let (eaten, shortage, balance) = food_balance(
        l.minerals,
        l.mineral_food_needed,
        l.industry_minerals_wanted,
    );
    l.mineral_stock = l.minerals;
    l.minerals_eaten = eaten;
    l.mineral_shortage = shortage;
    l.mineral_balance = balance;
    l.idle = idle;
    l.employed = if jobs < people { jobs } else { people };
    l.staffing = s;
    l
}

/// What the region at `index` of `planet` researches (`+0x30` of region slot
/// 19's ledger), at the staffing its areas were last given.
pub(crate) fn region_research(cx: &Context<'_>, planet: &Planet, index: usize) -> Fixed {
    let mut research = Fixed::ZERO;
    each_region(cx, planet, |rcx, at| {
        if at.0 == index {
            let mut kept = at.1.kept;
            research = region_ledger(rcx, planet, at, planet.economy.staffing, &mut kept).research;
        }
    });
    research
}

/// The planet's industry (planet slot 42, `0x69fe90`) with the goods it
/// has after the empire shared them, then its gross product (slot 22).
/// `l` is the planet's [`planet_ledger`], and `cx` the context it was made
/// in; `kept` as there.
pub fn planet_industry(
    cx: &Context<'_>,
    planet: &Planet,
    l: &mut Ledger,
    kept: &mut [[AreaFigures; 3]],
) {
    let s = l.staffing;
    each_region(cx, planet, |rcx, at| {
        region_industry(rcx, planet, at, s, l, &mut kept[at.0]);
    });
    l.gross_product = gross_product(cx, l, l.idle);
}

/// A planet's spaceports (their slot 33, `0x66ee80`): for each, its
/// region's place, its worth and its range, with the people and the
/// staffing the planet has now and the taxes in `cx`.
pub(crate) fn ports(cx: &Context<'_>, planet: &Planet) -> Vec<(usize, Fixed, i64)> {
    let (_, _, staffing) = planet_staffing(cx.dea, cx.research, planet);
    let mut out = Vec::new();
    each_region(cx, planet, |rcx, (index, region)| {
        for (slot, kind) in region.areas.0.iter().enumerate() {
            if *kind == Some(AreaKind::Spaceport) {
                let range = area_capacity(rcx, region, index, slot, staffing).trunc();
                let worth =
                    crate::spaceports::worth(cx.dea, region.population, cx.conditions.tax_rate);
                out.push((index, worth, range));
            }
        }
    });
    out
}

/// Runs `f` for each region of `planet` in the region's own context: its
/// buildings' and unrest state's modifiers, its infrastructure (region
/// slot 10, `+0x40`), and its unrest.
fn each_region(
    cx: &Context<'_>,
    planet: &Planet,
    mut f: impl FnMut(&Context<'_>, (usize, &Region)),
) {
    for (i, region) in planet.body.regions.iter().enumerate() {
        let mods = crate::planet_buildings::region_modifiers(
            cx.research,
            region,
            cx.mods,
            cx.state_mods.get(usize::from(region.unrest_state)),
        );
        let rcx = Context {
            mods: mods.as_ref().unwrap_or(cx.mods),
            conditions: Conditions {
                region_factor: region.infrastructure,
                unrest: usize::from(region.unrest_state),
                ..cx.conditions
            },
            ..*cx
        };
        f(&rcx, (i, region));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_pollute_less_with_a_cleaner_pick() {
        use crate::modifiers::Combine;
        let f = Fixed::from_int;
        let ratio = |a, b| Fixed::from_ratio(a, b).unwrap_or(Fixed::ZERO);
        let base = ratio(3, 4);
        assert_eq!(people_pollution(f(4), base, &Modifiers::default()), f(3));
        // A race pick of `Pollutio *= 0.5` halves people's pollution as
        // well as mining's.
        let mut m = Modifiers::default();
        m.push(tags::POLLUTION, Combine::Mul, ratio(1, 2));
        assert_eq!(people_pollution(f(4), base, &m), ratio(3, 2));
        // The people's own tag still counts.
        m.push(tags::POLLUTION_PER_POP, Combine::Add, ratio(1, 4));
        assert_eq!(people_pollution(f(4), base, &m), f(2));
    }

    #[test]
    fn fewer_jobs_than_people_work_areas_harder() {
        let f = Fixed::from_int;
        // Enough jobs, or no people: 1.
        assert_eq!(colony_factor(f(10), f(12), Fixed::ZERO), Fixed::ONE);
        assert_eq!(colony_factor(Fixed::ZERO, f(1), Fixed::ZERO), Fixed::ONE);
        // 8 jobs for 10 people, nobody idle: 2 - 0.8.
        let v = colony_factor(f(10), f(8), Fixed::ZERO);
        assert!(
            (v - Fixed::from_ratio(6, 5).unwrap()).raw().abs() < 4,
            "{v}"
        );
        // Idle people (times the tax rate) bring it down: 2 - 0.8 / 0.9.
        let v = colony_factor(f(10), f(8), Fixed::from_ratio(1, 10).unwrap());
        assert!(
            (v - Fixed::from_ratio(10, 9).unwrap()).raw().abs() < 4,
            "{v}"
        );
        // No jobs at all: 1.
        assert_eq!(colony_factor(f(10), Fixed::ZERO, Fixed::ZERO), Fixed::ONE);
    }

    #[test]
    fn idle_people_count_by_the_tax_rate() {
        let f = Fixed::from_int;
        let half = Fixed::from_ratio(1, 2).unwrap();
        // 5 of 10 have no work, at a rate of a half.
        assert_eq!(
            idle_share(f(10), f(5), half),
            Fixed::from_ratio(1, 4).unwrap()
        );
        assert_eq!(idle_share(f(10), Fixed::ZERO, half), half);
        assert_eq!(idle_share(f(10), f(11), half), Fixed::ZERO);
        assert_eq!(idle_share(Fixed::ZERO, Fixed::ZERO, half), Fixed::ZERO);
    }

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
            bio_shortage: f(-3),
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
    fn food_balance_cases() {
        let f = Fixed::from_int;
        // Enough: the need is eaten, no shortage.
        assert_eq!(food_balance(f(10), f(6), f(1)), (f(6), f(0), f(3)));
        // Short: everything is eaten, the shortage is negative.
        assert_eq!(food_balance(f(4), f(6), f(1)), (f(4), f(-2), f(-3)));
    }

    #[test]
    fn industry_uses_up_stock() {
        let f = Fixed::from_int;
        let a = IndustryArea {
            efficiency: f(20),
            capacity: f(1),
            mineral_rate: f(4),
            cap_bio: Fixed::ZERO,
            bio_rate: Fixed::ZERO,
        };
        // Wants 20 × 1 × 4 / 10 = 8 minerals.
        let mut l = Ledger {
            mineral_stock: f(4),
            ..Ledger::default()
        };
        industry_apply(&a, &mut l);
        assert_eq!(l.minerals_used, f(4));
        assert_eq!(l.mineral_stock, Fixed::ZERO);
        // Half the minerals, half the output.
        assert_eq!(l.industry, f(10));
        let mut l = Ledger {
            mineral_stock: f(100),
            ..Ledger::default()
        };
        industry_apply(&a, &mut l);
        assert_eq!(
            (l.minerals_used, l.mineral_stock, l.industry),
            (f(8), f(92), f(20))
        );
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
