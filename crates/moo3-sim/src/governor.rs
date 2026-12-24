//! The planet governor's economy areas (AI planet slot 18, `0x64f4a0`):
//! each turn it scores goals for the planet (`0x644c70`), prices each
//! area it could build (`0x649020`), draws a goal and then an area that
//! serves it (`0x64ab80`), and puts the area into the improvement queue
//! at the place its priority earns. See
//! `docs/reverse-engineering/planet-governor.md`.
//!
//! The goals the eight areas serve are scored, and the system and
//! imperial seats' own goals ([`system_seat`], [`imperial_seat`], pass
//! 102), and the empire's regional zoning ([`zone`], plan 9.32) and a
//! person's area requests ([`PlanetFacts::asked`]). Buildings are
//! priced by [`building_priority`] (pass 93).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x643190: Governor's finish: which goals to ask research for (crate::research_requests).

use moo3_core::{Fixed, GameRng};
use moo3_data::rules::PlanetAiValues;

use crate::economy::AreaKind;
use crate::modifiers::{Combine, Entry, Tag};

/// The goals the scoring names (`0x644c70`). A goal is a modifier tag; the
/// original's map holds every tag of `Modifiers.txt` but the `!` ones.
pub mod goal {
    use crate::economy::AreaKind;
    use crate::modifiers::Tag;

    pub const DEA_GOV: Tag = Tag::new("DEAGov");
    pub const DEA_MIL: Tag = Tag::new("DEAMil");
    pub const DEA_REC: Tag = Tag::new("DEARec");
    pub const GOV_CAP: Tag = Tag::new("GovCap");
    pub const GOV_EFF: Tag = Tag::new("GovEff");
    pub const MIL_CAP: Tag = Tag::new("MilCap");
    pub const MIL_EFF: Tag = Tag::new("MilEff");
    pub const REC_CAP: Tag = Tag::new("RecCap");
    pub const REC_EFF: Tag = Tag::new("RecEff");
    pub const CORR_CAP: Tag = Tag::new("CorrCap");
    pub const DEA_FARM: Tag = Tag::new("DEAFarm");
    pub const DEA_MANU: Tag = Tag::new("DEAManu");
    pub const DEA_MINE: Tag = Tag::new("DEAMine");
    pub const MINE_CAP: Tag = Tag::new("MineCap");
    pub const MINE_EFF: Tag = Tag::new("MineEff");
    pub const PLAN_DEF: Tag = Tag::new("PlanDef");
    pub const BIO_HA_CAP: Tag = Tag::new("BioHaCap");
    pub const BIO_HA_EFF: Tag = Tag::new("BioHaEff");
    pub const DEA_RESEARCH: Tag = Tag::new("DEAResea");
    pub const DEA_SPORT: Tag = Tag::new("DEASPort");
    pub const EMPLOYEE: Tag = Tag::new("Employee");
    pub const IMPE_SEAT: Tag = Tag::new("ImpeSeat");
    pub const MANUF_CAP: Tag = Tag::new("ManufCap");
    pub const MANUF_EFF: Tag = Tag::new("ManufEff");
    pub const POLLU_ABS: Tag = Tag::new("PolluAbs");
    pub const POLLU_CLN: Tag = Tag::new("PolluCln");
    pub const POLLUTIO: Tag = Tag::new("Pollutio");
    pub const RESEA_CAP: Tag = Tag::new("ReseaCap");
    pub const RESEA_EFF: Tag = Tag::new("ReseaEff");
    pub const SPORT_CAP: Tag = Tag::new("SPortCap");
    pub const SPORT_EFF: Tag = Tag::new("SPortEff");
    pub const SYST_SEAT: Tag = Tag::new("SystSeat");
    pub const M_ADD_GOLD: Tag = Tag::new("mAddGold");
    pub const M_TAX_COLL: Tag = Tag::new("mTaxColl");
    pub const BIO_RING: Tag = Tag::new("BioHRing");
    pub const BIO_OUT_PT: Tag = Tag::new("BioOutPt");
    pub const CRAFTSMAN: Tag = Tag::new("CraftsMa");
    pub const ECO_SYSTM: Tag = Tag::new("EcoSystm");
    pub const GRAV_PEN: Tag = Tag::new("GravPen");
    pub const INFRASTR: Tag = Tag::new("Infrastr");
    pub const MAX_POP: Tag = Tag::new("MaxPop");
    pub const MANUF_CAP_BIO: Tag = Tag::new("ManuCapB");
    pub const MANUF_CONV_BIO: Tag = Tag::new("ManuConB");
    pub const MANUF_CONV: Tag = Tag::new("ManuConv");
    pub const OVER_PROD: Tag = Tag::new("OverProd");
    pub const OVER_RSCH: Tag = Tag::new("OverRsch");
    pub const TERRAFORM_COST: Tag = Tag::new("TFormCst");
    pub const TUBES_PER_POP: Tag = Tag::new("TTperPop");
    pub const M_BUILD_AU: Tag = Tag::new("mBuildAU");
    pub const M_MAINT_AU: Tag = Tag::new("mMaintAU");
    pub const M_POP_GROW: Tag = Tag::new("mPopGrow");

    /// The area code whose own goal this is (`0x667a20`).
    pub fn dea(kind: AreaKind) -> Tag {
        match kind {
            AreaKind::Farm => DEA_FARM,
            AreaKind::Mine => DEA_MINE,
            AreaKind::Industry => DEA_MANU,
            AreaKind::Research => DEA_RESEARCH,
            AreaKind::Government => DEA_GOV,
            AreaKind::Military => DEA_MIL,
            AreaKind::Recreation => DEA_REC,
            AreaKind::Spaceport => DEA_SPORT,
        }
    }
}

/// The goals an area serves besides `Employee` (`0x648ed0` calls in
/// `0x649020`).
pub fn serves(kind: AreaKind) -> &'static [Tag] {
    match kind {
        AreaKind::Farm => &[goal::BIO_HA_CAP, goal::DEA_FARM],
        AreaKind::Mine => &[goal::MINE_CAP, goal::DEA_MINE],
        AreaKind::Industry => &[goal::MANUF_CAP, goal::DEA_MANU],
        AreaKind::Research => &[goal::RESEA_CAP, goal::DEA_RESEARCH],
        AreaKind::Government => &[
            goal::GOV_CAP,
            goal::M_TAX_COLL,
            goal::DEA_GOV,
            goal::CORR_CAP,
        ],
        AreaKind::Military => &[goal::MIL_CAP, goal::PLAN_DEF, goal::DEA_MIL],
        AreaKind::Recreation => &[goal::REC_CAP, goal::REC_EFF, goal::DEA_REC],
        AreaKind::Spaceport => &[goal::M_ADD_GOLD, goal::SPORT_CAP, goal::DEA_SPORT],
    }
}

/// Each goal's priority, in the order of their 8-character keys (padding
/// spaces come first).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Goals(Vec<(Tag, Fixed)>);

impl Goals {
    /// The goals before a planet is looked at (`0x6427e0`, `0x643af0`):
    /// every modifier of `Modifiers.txt` but the `!` ones, at its column for
    /// the empire's war footing (Peace and Prosperity to Holy War).
    pub fn start(priorities: &std::collections::BTreeMap<Tag, [i64; 5]>, war_footing: u8) -> Goals {
        let col = usize::from(war_footing.min(4));
        Goals(
            priorities
                .iter()
                .map(|(&t, v)| (t, Fixed::from_int(v[col])))
                .collect(),
        )
    }

    /// Every goal with its priority, in the map's order.
    pub fn iter(&self) -> impl Iterator<Item = (Tag, Fixed)> + '_ {
        self.0.iter().copied()
    }

    /// The goal's priority, 0 for one not in the map.
    pub fn get(&self, g: Tag) -> Fixed {
        self.find(g).unwrap_or(Fixed::ZERO)
    }

    /// The goal's priority when the map has it.
    pub fn find(&self, g: Tag) -> Option<Fixed> {
        self.0
            .binary_search_by_key(&g, |e| e.0)
            .ok()
            .map(|i| self.0[i].1)
    }

    fn at(&mut self, g: Tag) -> &mut Fixed {
        let i = match self.0.binary_search_by_key(&g, |e| e.0) {
            Ok(i) => i,
            Err(i) => {
                self.0.insert(i, (g, Fixed::ZERO));
                i
            }
        };
        &mut self.0[i].1
    }

    pub fn set(&mut self, g: Tag, v: Fixed) {
        *self.at(g) = v;
    }

    pub fn add(&mut self, g: Tag, v: Fixed) {
        *self.at(g) += v;
    }

    fn mul(&mut self, g: Tag, v: Fixed) {
        let e = self.at(g);
        *e = *e * v;
    }
}

/// One side of the planet's food or mineral balance, from the colony's
/// ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Supply {
    /// What the people eat (ledger `+0x0` or `+0x8`).
    pub eaten: Fixed,
    /// What industry asks for (`+0x10` or `+0x18`).
    pub industry: Fixed,
    /// What is produced (`+0x20` or `+0x28`).
    pub produced: Fixed,
    /// The balance (`+0xa0` or `+0xa8`).
    pub balance: Fixed,
}

impl Supply {
    fn needs(&self) -> Fixed {
        self.eaten + self.industry
    }

    /// Planet slot `0x3fc` or `0x3f8`: `(extra + balance + D) / D` with
    /// `D` the needs, at least 1.
    pub fn ratio(&self, extra: Fixed) -> Fixed {
        let d = self.needs().max(Fixed::ONE);
        (extra + self.balance + d)
            .checked_div(d)
            .unwrap_or(Fixed::ZERO)
    }

    /// Planet slot `0x404` or `0x410`: balance plus needs above what is
    /// produced.
    fn short(&self) -> bool {
        self.balance + self.needs() > self.produced
    }
}

/// A farm or mine as [`scrap`] looks at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Producer {
    pub region: usize,
    pub slot: usize,
    pub kind: AreaKind,
    /// What it made last turn (area `+0x40`, slot 26).
    pub made: Fixed,
    /// The farm efficiency its region's fertility gives (`0x6695e0`).
    pub yields: Fixed,
    /// The region's fertility level, 1 to 9.
    pub fertility: usize,
    /// The region's mineral level, 0 to 5.
    pub minerals: usize,
}

/// The farm or mine (`kind`) the governor marks to be pulled down
/// (`0x643e30`), if any. It looks for one when the planet's supply is
/// over `Scrp?Pct` percent of its needs and its balance over `Scrp?Amt`.
/// Farms in regions of poor fertility and mines in regions poor in
/// minerals may go when they make less than `Keep?Pct` percent of the
/// spare *food*: the original asks the mines about the food too
/// (`docs/original-bugs.md`). One is drawn, the least productive the
/// likeliest, against keeping them all.
pub fn scrap(
    v: &PlanetAiValues,
    kind: AreaKind,
    food: &Supply,
    minerals: &Supply,
    areas: &[Producer],
    rng: &mut GameRng,
) -> Option<(usize, usize)> {
    let farms = kind == AreaKind::Farm;
    let (supply, percent, amount, keep) = if farms {
        (food, "ScrpFPct", "ScrpFAmt", "KeepFPct")
    } else {
        (minerals, "ScrpMPct", "ScrpMAmt", "KeepMPct")
    };
    let plenty = supply.ratio(Fixed::ZERO).max(Fixed::ZERO) > v.get(percent).div_int(100)
        && supply.balance > v.get(amount)
        && !supply.short();
    if !plenty {
        return None;
    }
    let bar = (food.balance * v.get(keep)).div_int(100);
    let mut entries: Vec<(Option<(usize, usize)>, i64)> = areas
        .iter()
        .filter(|a| a.kind == kind && a.made < bar)
        .filter_map(|a| {
            let (poor, double) = if farms {
                (a.yields <= Fixed::from_int(5), a.minerals > 3)
            } else {
                (a.minerals < 3, a.fertility > 7)
            };
            let made = a.made.round();
            let weight = if double { made * -2 } else { -made };
            poor.then_some((Some((a.region, a.slot)), weight))
        })
        .collect();
    let least = entries.iter().map(|e| e.1).min().unwrap_or(0).min(0);
    for e in &mut entries {
        e.1 += 1 - least;
    }
    entries.push((None, 2 * (1 - least)));
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    crate::ground::weighted_pick(&entries, floor, rng).flatten()
}

/// What a queued factory counts for in the scoring (`0x648a90`): the
/// minerals and bio goods it will use and what it will make, from the
/// table's base efficiency and capacity for industry and the conversion
/// rates at the planet's `ManuConv` and `ManuConB` levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FactoryUse {
    pub minerals: Fixed,
    pub bio: Fixed,
    pub industry: Fixed,
}

/// [`FactoryUse`] for one factory (`0x648a90`). Minerals are `e x c x
/// rate / 10`; bio goods `e x b x rate / 10` with `b` the `ManuCapB`
/// capacity, when that is above 0; it makes `e x c` when it uses
/// minerals, and `e x b` more when it uses bio goods.
///
/// `base` is industry's `BaseCapacity` column (capacity, efficiency) and
/// `conversion` the `FactoryConversionRate` table.
pub fn queued_factory(
    base: [i64; 2],
    conversion: &[[Fixed; 2]],
    mods: &crate::modifiers::Modifiers,
) -> FactoryUse {
    let e = Fixed::from_int(base[1]);
    let c = Fixed::from_int(base[0]);
    let rate = |tag: &str, col: usize| {
        let level = mods.add(Tag::new(tag)).trunc();
        usize::try_from(level)
            .ok()
            .and_then(|l| conversion.get(l))
            .map_or(Fixed::ZERO, |r| r[col])
    };
    let mut out = FactoryUse {
        minerals: (e * c * rate("ManuConv", 0)).div_int(10),
        ..FactoryUse::default()
    };
    let b = mods.apply(Tag::new("ManuCapB"), Fixed::ZERO);
    if b > Fixed::ZERO {
        out.bio = (e * b * rate("ManuConB", 1)).div_int(10);
    }
    if out.minerals > Fixed::ZERO {
        out.industry += e * c;
    }
    if out.bio > Fixed::ZERO {
        out.industry += e * b;
    }
    out
}

/// What the scoring reads about a planet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlanetFacts {
    /// Planet slot 19.
    pub population: Fixed,
    /// The jobs its areas offer (slot `0x21c`).
    pub jobs: Fixed,
    pub food: Supply,
    pub minerals: Supply,
    /// Industry output (slot `0x2d4`), a whole number.
    pub industry: i64,
    /// The pollution not paid for, for each region (slot `0x1f0`).
    pub mess: i64,
    /// Areas of each kind (by code), built in a general slot or queued.
    pub counts: [u8; 9],
    /// Areas of each kind (by code) in the improvement queue.
    pub queued: [u8; 9],
    /// The area kinds (by code) its owner asked for that wait for their
    /// place ([`crate::zoning::asked`]).
    pub asked: [bool; 9],
    /// What the queued farms and mines would give, and the queued
    /// factories would make.
    pub queued_food: Fixed,
    pub queued_minerals: Fixed,
    pub queued_industry: Fixed,
    /// Some region with room for an area could grow food, or mine minerals
    /// (`0x645a6d` on: farms or mines there already make no difference).
    pub food_regions: bool,
    pub mineral_regions: bool,
    /// The worst region unrest, at least 0 (slot `0x2cc`).
    pub unrest: Fixed,
    /// The planet's `GovEff` times `GovCap` product, and the same for
    /// recreation and military (slot `0xb8`, `0x418440`).
    pub gov_mul: Fixed,
    pub rec_mul: Fixed,
    pub mil_mul: Fixed,
    /// Military areas in the rest of the planet's system (system slot
    /// `0x17c`).
    pub system_military: u8,
    /// The system and imperial seat values ([`system_seat`],
    /// [`imperial_seat`]), and whether the planet has a system seat.
    pub system_seat: Fixed,
    pub imperial_seat: Fixed,
    pub has_system_seat: bool,
    /// How many regions the planet has.
    pub regions: usize,
    /// General areas built and not marked to be pulled down (slot `0x48c`),
    /// and the research areas among them (slot `0x490`).
    pub built: usize,
    pub built_research: usize,
    /// A region with fertility above 7 (region slot `0x1c`), and one with
    /// minerals above 3 (slot `0x18`).
    pub lush: bool,
    pub rich: bool,
    /// The body's biodiversity (`+0x38`), 0 to 4.
    pub biodiversity: u8,
    /// Climate classes from the race's ideal (body slot `0x5c`).
    pub climate: u8,
    /// The regions' lowest ecosystem, at most 2.
    pub ecosystem: i8,
    /// Gravity levels between the planet and what the race likes.
    pub gravity: u8,
    /// The planet's population limit (slot `0x2ac`).
    pub max_population: Fixed,
    /// The empire's research points over its research capacity, over its
    /// `OverRsch` plus 1 ([`research_use`]).
    pub research_use: Fixed,
    /// The points its building money usually buys an AU (`0x643050`, see
    /// [`crate::spending::Budget::usual_yield`]).
    pub usual_yield: Fixed,
    /// Terraforming can go on: what finishing costs (slot `0x1e8`) and the
    /// money estimate (slot `0x1e4`).
    pub terraform: Option<(Fixed, Fixed)>,
    /// The planet's defence score (slot `0x460`).
    pub defence: i64,
    /// The empire's regional zoning is specialized (its slot `0x290(4)` is
    /// 0): lush and rich regions count for far more, and research is
    /// looked at sooner.
    pub specialized: bool,
}

/// How far the empire uses its research capacity (`0x644c70`): `points`
/// (empire `+0x110`) over `capacity` (`+0x118`), 0 without any, over the
/// empire's `OverRsch` adds plus 1 (1 when that is 0).
pub fn research_use(points: i64, capacity: i64, over: Fixed) -> Fixed {
    let over = over + Fixed::ONE;
    let over = if over == Fixed::ZERO {
        Fixed::ONE
    } else {
        over
    };
    Fixed::from_int(points)
        .checked_div(Fixed::from_int(capacity))
        .and_then(|x| x.checked_div(over))
        .unwrap_or(Fixed::ZERO)
}

/// What the seat values read about a planet and its system's main planet
/// (the empire's system `+0x1c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeatFacts {
    /// The planet is its system's main planet.
    pub is_main: bool,
    /// The planet is the empire's capital (empire slot 85).
    pub is_capital: bool,
    /// The planet is in the capital's system (planet slot 301,
    /// `0x6a62c0`).
    pub in_capital_system: bool,
    /// The main planet has the system seat, the imperial seat; it is the
    /// capital or has a Mobilization Center (what "has `MoblCent`" asks,
    /// planet slot 274).
    pub main_system_seat: bool,
    pub main_imperial_seat: bool,
    pub main_is_capital: bool,
    /// The planet has the imperial seat.
    pub imperial_seat: bool,
    /// People on the planet and on the main planet (slot 19).
    pub population: Fixed,
    pub main_population: Fixed,
    /// Some region has room for an area (slot 270 with `(0, 0, 1)`; the
    /// count of kind-5 buildings, slot 226, is not ported).
    pub room: bool,
}

/// The system seat's value (`0x64a330`); -100 when there is nothing to
/// gain. A planet over 5 people that is its system's main planet, or has
/// more than twice the main planet's people (while the main planet is not
/// the capital), and whose system has no seat, is worth 50 a person, 50
/// more with room for an area, 500 more with the imperial seat. With a
/// seat already on the main planet, a planet over twice its people (when
/// the main planet is neither the capital nor has the imperial seat) is
/// worth 300 a person above twice. Nothing in the capital's system but
/// the main planet.
pub fn system_seat(f: &SeatFacts) -> Fixed {
    let none = Fixed::from_int(-100);
    let pop = f.population;
    let twice = f.main_population * Fixed::from_int(2);
    let has_imperial = if f.is_main {
        f.main_imperial_seat
    } else {
        f.imperial_seat
    };
    let blocked = f.in_capital_system && f.main_imperial_seat && !f.is_main;
    if blocked || (f.main_system_seat && f.is_main) {
        return none;
    }
    let five = Fixed::from_int(5);
    if f.main_system_seat {
        if !f.main_imperial_seat && !f.main_is_capital && pop > five && pop > twice {
            return (pop - twice) * Fixed::from_int(300);
        }
        return none;
    }
    if f.main_is_capital && !f.is_main {
        return none;
    }
    if pop > five && (f.is_main || pop > twice) {
        let mut v = pop * Fixed::from_int(50);
        if f.room {
            v += Fixed::from_int(50);
        }
        if has_imperial {
            v += Fixed::from_int(500);
        }
        return v;
    }
    none
}

/// The imperial seat's value (`0x64a7a0`): 1000 for the capital without
/// it, else -1000.
pub fn imperial_seat(f: &SeatFacts) -> Fixed {
    if f.is_capital && !f.imperial_seat {
        Fixed::from_int(1000)
    } else {
        Fixed::from_int(-1000)
    }
}

fn count(f: &PlanetFacts, k: AreaKind) -> i64 {
    i64::from(f.counts[usize::from(k.code())])
}

/// The scoring's small constant, `1 / 10`.
fn k() -> Fixed {
    Fixed::ONE.div_int(10)
}

/// A food or mineral goal (the shape both blocks of `0x644c70` share).
fn supply_value(
    s: &Supply,
    r: Fixed,
    target: Fixed,
    need: Fixed,
    extra: Fixed,
    scrap_pct: Fixed,
) -> Fixed {
    let hundred = Fixed::from_int(100);
    let needy = s.short() || s.needs() == Fixed::ZERO;
    if needy {
        ((target - r) * hundred).max(k()) * need
    } else if s.balance < extra || r <= target {
        extra * Fixed::from_int(10) * need
    } else {
        (scrap_pct - r * hundred).max(Fixed::ONE)
    }
}

/// The goals of `0x644c70` with nothing to start from. A planet with
/// nobody scores nothing.
pub fn score(v: &PlanetAiValues, f: &PlanetFacts) -> Goals {
    score_from(Goals::default(), v, f)
}

/// [`score`] on top of what the goals start at ([`Goals::start`]), with the
/// development plans of the planet's classes added (`0x643c80`,
/// [`crate::classes::Plans::add_goals`]).
pub fn score_from(base: Goals, v: &PlanetAiValues, f: &PlanetFacts) -> Goals {
    let mut g = base;
    if f.population <= Fixed::ZERO {
        return g;
    }
    let val = |t: &str| v.get(t);
    // Unemployment.
    let mut u = (f.population - f.jobs)
        .checked_div(f.population)
        .unwrap_or(Fixed::ZERO);
    if u < Fixed::ZERO {
        u = u * Fixed::from_int(2);
    }
    g.add(goal::EMPLOYEE, u * val("UnemPri"));
    // Areas already queued.
    let any_queued = f.queued.iter().any(|&n| n > 0);
    let any_asked = f.asked.contains(&true);
    for code in 1..=8 {
        let Some(kind) = AreaKind::from_code(code) else {
            continue;
        };
        let n = i64::from(f.queued[code as usize]);
        // An area's own goal starts over at 0: what `Modifiers.txt` and the
        // development plans gave it is lost (`0x644c70`).
        g.set(goal::dea(kind), Fixed::ZERO);
        // What a person asked for comes before every other area.
        if f.asked[code as usize] {
            g.add(goal::dea(kind), val("PlayDEAI"));
        } else if any_asked {
            g.add(goal::dea(kind), -val("PlayDEAD"));
        }
        g.add(goal::dea(kind), -(val("DEARedNB") * Fixed::from_int(n)));
        if any_queued {
            g.add(goal::dea(kind), -val("DEARedAB"));
        }
    }
    if !f.food_regions {
        g.add(goal::DEA_FARM, -val("PlayDEAD"));
    }
    if !f.mineral_regions {
        g.add(goal::DEA_MINE, -val("PlayDEAD"));
    }
    // Food.
    let one = Fixed::ONE;
    let three_k = k() + k() + k();
    let rf = f.food.ratio(f.queued_food).max(k());
    let mut food = Fixed::from_int(5);
    if f.food.eaten > Fixed::ZERO || f.food.industry > Fixed::ZERO {
        food = supply_value(
            &f.food,
            rf,
            one + three_k,
            val("NeedFood"),
            val("XtraFood"),
            val("ScrpFPct"),
        );
        g.add(goal::DEA_FARM, food.div_int(count(f, AreaKind::Farm) + 1));
    }
    if count(f, AreaKind::Farm) > 0 {
        g.add(goal::BIO_HA_CAP, food);
        g.add(goal::BIO_HA_EFF, food);
        g.add(goal::BIO_OUT_PT, food);
    }
    // Specialized zoning squares what lush and rich regions add.
    let special = |x: Fixed| if f.specialized { x * x } else { x };
    // A lush region, by the planet's biodiversity.
    if f.lush {
        let lush = val("LushReg");
        let lush = match f.biodiversity {
            0 => lush.div_int(2),
            1 => (lush * Fixed::from_int(3)).div_int(4),
            n => (lush * Fixed::from_int(i64::from(n))).div_int(2),
        };
        g.add(goal::DEA_FARM, special(lush));
    }
    // Minerals.
    let rm = f.minerals.ratio(f.queued_minerals).max(k());
    let mut target = one + three_k;
    if f.minerals.eaten.round() > 0 {
        target += k();
        if f.food.eaten.round() < 1 {
            target += k();
        }
    }
    let mineral = supply_value(
        &f.minerals,
        rm,
        target,
        val("NeedMin"),
        val("XtraMin"),
        val("ScrpMPct"),
    );
    let mines = count(f, AreaKind::Mine);
    if mines > 0 {
        g.add(goal::MINE_CAP, mineral);
        g.add(goal::MINE_EFF, mineral);
    }
    g.add(goal::DEA_MINE, mineral.div_int(mines + 1));
    if f.rich {
        g.add(goal::DEA_MINE, special(val("RichReg")));
    }
    // Industry.
    let d = (rm - one) * Fixed::from_int(100);
    let needy_m = f.minerals.short() || f.minerals.needs() == Fixed::ZERO;
    if d > Fixed::ZERO || (needy_m && rm > one - k()) {
        let have = f.queued_industry.round() + f.industry;
        if have < 20 {
            g.add(goal::DEA_MANU, Fixed::from_int((20 - have) * 10));
        }
        if count(f, AreaKind::Industry) == 0 {
            g.add(goal::DEA_MANU, val("FrstFact"));
        } else {
            g.add(goal::MANUF_CAP, d * val("FactCap"));
        }
    } else if count(f, AreaKind::Industry) > 0 {
        // The minerals' value and the size of `d`, together.
        let short = mineral + Fixed::from_int(d.trunc().abs());
        g.add(goal::MANUF_EFF, short * val("FactEff"));
    }
    // Building money that buys less than a point an AU.
    if f.usual_yield < one {
        for goal in [goal::MANUF_EFF, goal::OVER_PROD] {
            g.add(
                goal,
                Fixed::from_int(((one - f.usual_yield) * val("FactEff")).round()),
            );
        }
    }
    g.add(goal::DEA_MANU, d * val("ManDEA"));
    g.add(goal::MANUF_CONV, val("FactCons"));
    g.add(goal::MANUF_CONV_BIO, val("BioCons"));
    if count(f, AreaKind::Industry) > 0 {
        g.add(goal::MANUF_CAP_BIO, (rf - (one - k())) * val("FactCap"));
        g.add(goal::CRAFTSMAN, mineral + food);
    }
    // Pollution: at least 70 even on a clean planet.
    let pollution = (Fixed::from_int(f.mess) * val("PolClean")).max(Fixed::from_int(70));
    for goal in [goal::POLLU_ABS, goal::POLLU_CLN, goal::POLLUTIO] {
        g.add(goal, pollution);
    }
    // Farms' reach: a climate out of reach on a hungry planet.
    let ring = val("FarmRing");
    let c = i64::from(f.climate);
    if c > 4 && f.food.ratio(Fixed::ZERO) < one - k() {
        g.add(goal::BIO_RING, ring * Fixed::from_int(c));
    } else if c < 5 {
        g.add(goal::BIO_RING, -ring);
    }
    let sparse = Fixed::from_int(2 - i64::from(f.ecosystem));
    let farm_cap = g.get(goal::BIO_HA_CAP);
    g.add(goal::ECO_SYSTM, sparse * farm_cap);
    g.add(
        goal::GRAV_PEN,
        Fixed::from_int(i64::from(f.gravity)) * val("GravPen"),
    );
    // Room for more people.
    if f.max_population > Fixed::ZERO {
        let full = f
            .population
            .checked_div(f.max_population)
            .unwrap_or(Fixed::ZERO);
        let seven = Fixed::from_int(7).div_int(10);
        if full > seven {
            let v = (full * val("PopCap")).trunc();
            g.add(goal::MAX_POP, Fixed::from_int(v));
        }
        let fed = |s: &Supply, r: Fixed| s.eaten == Fixed::ZERO || r >= one;
        if full < seven && fed(&f.food, rf) && fed(&f.minerals, rm) {
            let v = Fixed::from_int(3).div_int(4) - full;
            g.add(goal::M_POP_GROW, v * val("PopGrow"));
        }
    }
    if let Some((finish, estimate)) = f.terraform {
        if finish > Fixed::ZERO || estimate > Fixed::ZERO {
            g.add(goal::TERRAFORM_COST, Fixed::from_int(5) - estimate);
        }
    }
    // Every planet wants less upkeep, cheaper building and taxes collected.
    for goal in [goal::M_MAINT_AU, goal::M_BUILD_AU, goal::M_TAX_COLL] {
        g.add(goal, Fixed::from_int(5));
    }
    // Research, once the planet has as many areas as regions, by how far the
    // empire uses the capacity it has.
    let queued: usize = f.queued[1..8].iter().map(|&n| usize::from(n)).sum();
    // Specialized zoning counts each area twice here.
    let areas = (f.built + queued) * if f.specialized { 2 } else { 1 };
    if f.regions <= areas {
        if f.built_research > 0 {
            let v = val("ImpRes") * f.research_use;
            for goal in [goal::RESEA_CAP, goal::RESEA_EFF, goal::OVER_RSCH] {
                g.add(goal, v);
            }
        }
        let v = val("ResDEA") * f.research_use;
        g.add(
            goal::DEA_RESEARCH,
            v.div_int(i64::try_from(f.built_research).unwrap_or(0) + 1),
        );
    }
    g.add(goal::TUBES_PER_POP, val("TTPPop"));
    let eff = g.get(goal::RESEA_EFF)
        + g.get(goal::MANUF_EFF)
        + g.get(goal::BIO_HA_EFF)
        + g.get(goal::MINE_EFF);
    g.add(goal::INFRASTR, eff.div_int(3));
    g.add(goal::CORR_CAP, eff.div_int(12));
    // Unrest.
    let gov = count(f, AreaKind::Government);
    if gov == 1 {
        g.add(goal::DEA_GOV, val("GovDEA"));
    }
    let w = f.unrest;
    let blocks = [
        (
            gov,
            "UnrGov",
            goal::GOV_CAP,
            goal::GOV_EFF,
            goal::DEA_GOV,
            f.gov_mul,
        ),
        (
            count(f, AreaKind::Recreation),
            "UnrRec",
            goal::REC_CAP,
            goal::REC_EFF,
            goal::DEA_REC,
            f.rec_mul,
        ),
        (
            count(f, AreaKind::Military),
            "UnrMil",
            goal::MIL_CAP,
            goal::MIL_EFF,
            goal::DEA_MIL,
            f.mil_mul,
        ),
    ];
    for (n, tag, cap, eff, dea, mul) in blocks {
        let x = w * val(tag);
        if n > 0 {
            g.add(cap, x);
            g.add(eff, x);
        }
        g.add(dea, x.div_int(n + 1));
        g.mul(dea, mul);
    }
    // Spaceports.
    let sport = val("SPort");
    g.add(
        goal::DEA_SPORT,
        sport * Fixed::from_int(count(f, AreaKind::Recreation) + 1),
    );
    g.add(goal::SPORT_CAP, sport);
    g.add(goal::SPORT_EFF, sport);
    match i64::from(f.system_military) + count(f, AreaKind::Military) {
        0 => g.add(goal::DEA_MIL, val("SysMlDEA")),
        1 => g.add(goal::DEA_MIL, val("SysMilD2")),
        _ => {}
    }
    if f.defence > 124 {
        g.add(goal::DEA_MIL, val("MilUni"));
    }
    // Seats: a seat worth building is a goal of its own and, with no
    // government area, a reason for one. The imperial seat's worth also
    // counts for a system seat the planet lacks.
    let mut system = f.system_seat;
    if f.imperial_seat > Fixed::ZERO {
        g.set(goal::IMPE_SEAT, f.imperial_seat);
        if gov == 0 {
            g.add(goal::DEA_GOV, f.imperial_seat);
        }
        if !f.has_system_seat {
            system += f.imperial_seat;
        }
    }
    if system > Fixed::ZERO {
        g.set(goal::SYST_SEAT, system);
        if gov == 0 {
            g.add(goal::DEA_GOV, system);
        }
    }
    g
}

/// The kinds the regional zoning weighs: farms, mines, factories and
/// research (codes 1 to 4).
const ZONED: [AreaKind; 4] = [
    AreaKind::Farm,
    AreaKind::Mine,
    AreaKind::Industry,
    AreaKind::Research,
];

/// The scoring's step for the empire's regional zoning (`0x648354` in
/// `0x644c70`), over the areas built and queued: specialized adds
/// `SpecZone` to a kind the planet has most of, when that is more than one;
/// balanced adds `BalZone`, for each area the rarest kind is behind, to a
/// kind it has fewest of. Either draws the kind, even from a list of one
/// (from the game stream in the original, the governor's own here).
/// Natural, a planet with as many of every kind and an empty planet get
/// nothing.
pub fn zone(g: &mut Goals, v: &PlanetAiValues, f: &PlanetFacts, zoning: u8, rng: &mut GameRng) {
    if f.population <= Fixed::ZERO {
        return;
    }
    let counts = ZONED.map(|k| count(f, k));
    let most = counts.into_iter().max().unwrap_or(0);
    let fewest = counts.into_iter().min().unwrap_or(0);
    let (of, gain) = match zoning {
        crate::empire::ZONING_SPECIALIZED if most > 1 => (most, v.get("SpecZone")),
        crate::empire::ZONING_BALANCED => {
            (fewest, Fixed::from_int(most - fewest) * v.get("BalZone"))
        }
        _ => return,
    };
    if fewest >= most {
        return;
    }
    let kinds = ZONED.into_iter().zip(counts).filter(|c| c.1 == of);
    let kinds: Vec<AreaKind> = kinds.map(|c| c.0).collect();
    let at = rng.below(kinds.len() as u64) as usize;
    g.add(goal::dea(kinds[at]), gain);
}

/// An area's priority (`0x649020`, item type 2): `2 + Employee x jobs`
/// plus twice the goals it serves, then `10p / cost` (a cost of 0 counts
/// 1); a result between 0 and 1 becomes 5.
pub fn area_priority(g: &Goals, kind: AreaKind, jobs: Fixed, cost: i64) -> Fixed {
    let mut p = Fixed::from_int(2) + g.get(goal::EMPLOYEE) * jobs;
    for &goal in serves(kind) {
        p += Fixed::from_int(2) * g.get(goal);
    }
    let c = if cost == 0 { 1 } else { cost };
    let v = (p * Fixed::from_int(10)).div_int(c);
    if v > Fixed::ZERO && v < Fixed::ONE {
        Fixed::from_int(5)
    } else {
        v
    }
}

/// What one of a building's values is worth to the goal it names
/// (`0x418ab0`), from the tag's sign and scale factor in `Modifiers.txt`
/// (a tag the table lacks is worth 1). `+` and `=` give `scale x value`,
/// `-` its negative; `*` goes by the value alone: 0 is -10000, 1 is 0,
/// above 1 or at most -1 ten times the value, between -1 and 0 a hundred
/// times its inverse, between 0 and 1 minus ten times its inverse; `/`
/// is `*` of the inverse (0 stays 0). A tag whose sign is `-` turns the
/// result around.
pub fn value_worth(scale: Option<(char, Fixed)>, e: &Entry) -> Fixed {
    let Some((sign, factor)) = scale else {
        return Fixed::ONE;
    };
    let v = e.value;
    let ratio = |v: Fixed| -> Fixed {
        let ten = Fixed::from_int(10);
        if v == Fixed::ZERO {
            Fixed::from_int(-10000)
        } else if v == Fixed::ONE {
            Fixed::ZERO
        } else if v > Fixed::ONE || v <= -Fixed::ONE {
            v * ten
        } else {
            let inv = Fixed::ONE.checked_div(v).unwrap_or(Fixed::ZERO);
            if v < Fixed::ZERO {
                inv * Fixed::from_int(100)
            } else {
                -(inv * ten)
            }
        }
    };
    let r = match e.op {
        Combine::Add | Combine::Set => factor * v,
        Combine::Sub => -(factor * v),
        Combine::Mul => ratio(v),
        Combine::Div if v == Fixed::ZERO => Fixed::ZERO,
        Combine::Div => ratio(Fixed::ONE.checked_div(v).unwrap_or(Fixed::ZERO)),
    };
    if sign == '-' {
        -r
    } else {
        r
    }
}

/// `0x682a30`: the class of the `…Bots` buildings, which the governor
/// prices apart and scales the other way.
pub fn bots_class(id: &str) -> Option<u8> {
    Some(match id.trim() {
        "MineBots" => 0,
        "BioBots" => 1,
        "ComBots" => 2,
        "ManuBots" => 3,
        "MickBots" => 4,
        "EconBots" => 5,
        "GovBots" => 6,
        "HapyBots" => 7,
        "SciBots" => 8,
        _ => return None,
    })
}

/// `0x649020` for a building (any item that is not an area or a ship).
/// `p` starts at 1; class 5 bots add the `SPort` planet value, class 7
/// bots the greatest of 1, `RecCap`, `RecEff` and `  DEARec`.
/// Then `-5 x (turns - 1)`, and for each of the technology's own values
/// (not `Cost` or `MinTurn`) on a goal, the goal's priority times
/// [`value_worth`]; the building serves the goals where that is above 0.
/// A `mTaxColl` value then multiplies `p` by `cost / 5`. The result is
/// `10p / cost` (a cost of 0 counts 1); for bots one above 3 is divided
/// by 3, for the rest one between 0 and 1 becomes 5. Returns it and the
/// goals served.
///
/// A seat adds its own goal (and serves it) when that is above 0, and is
/// -10 otherwise.
pub fn building_priority(
    g: &Goals,
    planet_ai: &PlanetAiValues,
    scales: &std::collections::BTreeMap<Tag, (char, Fixed)>,
    id: &str,
    values: &[Entry],
    cost: i64,
    turns: i64,
) -> (Fixed, Vec<Tag>) {
    let mut p = Fixed::ONE;
    let mut goals = Vec::new();
    let class = bots_class(id);
    let c = if cost == 0 { 1 } else { cost };
    // A seat serves its own goal, and is -10 when that is not above 0.
    let seat = match id {
        "SystSeat" => Some(goal::SYST_SEAT),
        "ImpeSeat" => Some(goal::IMPE_SEAT),
        _ => None,
    };
    if let Some(goal) = seat {
        let v = g.get(goal);
        if v <= Fixed::ZERO {
            return (Fixed::from_int(-100).div_int(c), goals);
        }
        p += v;
        goals.push(goal);
    }
    match class {
        Some(5) => p += planet_ai.get("SPort"),
        Some(7) => {
            let fun = [goal::REC_CAP, goal::REC_EFF, goal::DEA_REC];
            p += fun.iter().fold(Fixed::ONE, |a, &goal| a.max(g.get(goal)));
            goals.extend(fun);
        }
        _ => {}
    }
    p -= Fixed::from_int(5 * (turns - 1));
    const COST: Tag = Tag::new("Cost");
    const MIN_TURN: Tag = Tag::new("MinTurn");
    for e in values {
        if e.tag == COST || e.tag == MIN_TURN {
            continue;
        }
        let Some(want) = g.find(e.tag) else {
            continue;
        };
        let worth = value_worth(scales.get(&e.tag).copied(), e);
        if worth > Fixed::ZERO {
            goals.push(e.tag);
        }
        p += want * worth;
        if e.tag == goal::M_TAX_COLL {
            p = p * Fixed::from_int(cost).div_int(5);
        }
    }
    let v = (p * Fixed::from_int(10)).div_int(c);
    let v = match class {
        Some(_) if v > Fixed::from_int(3) => v.div_int(3),
        None if v > Fixed::ZERO && v < Fixed::ONE => Fixed::from_int(5),
        _ => v,
    };
    (v, goals)
}

/// What the governor could add to the improvement queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Area(AreaKind),
    /// A building, by technology id.
    Building(Tag),
}

/// An item the planet could build now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub item: Item,
    /// [`area_priority`] or [`building_priority`].
    pub priority: Fixed,
    /// The goals it serves (`0x648ed0`).
    pub serves: Vec<Tag>,
}

/// An economy area as a candidate: it serves its kind's goals ([`serves`]),
/// and `Employee` when it has jobs and that goal is above 0.
pub fn area_candidate(g: &Goals, kind: AreaKind, jobs: Fixed, cost: i64) -> Candidate {
    let mut goals = serves(kind).to_vec();
    if jobs > Fixed::ZERO && g.get(goal::EMPLOYEE) > Fixed::ZERO {
        goals.push(goal::EMPLOYEE);
    }
    Candidate {
        item: Item::Area(kind),
        priority: area_priority(g, kind, jobs, cost),
        serves: goals,
    }
}

/// The draw of `0x64ab80`: a goal from those some candidate serves, by
/// priority (squared weights, the floor at 0.2 of the average), then one
/// of its candidates by priority, the same way. A goal whose priority is
/// under 1 is not in the draw, nor a candidate whose priority is 0 as a
/// whole number; one below 0 only lowers the average. `None` when nothing
/// has weight.
pub fn draw(g: &Goals, candidates: &[Candidate], rng: &mut GameRng) -> Option<Item> {
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let mut served: Vec<Tag> = candidates
        .iter()
        .flat_map(|c| c.serves.iter().copied())
        .collect();
    served.sort_unstable();
    served.dedup();
    let goals: Vec<(Tag, i64)> = served
        .iter()
        .map(|&goal| (goal, g.get(goal).trunc()))
        .filter(|&(_, w)| w > 0)
        .collect();
    let goal = crate::ground::weighted_pick(&goals, floor, rng)?;
    let items: Vec<(Item, i64)> = candidates
        .iter()
        .filter(|c| c.serves.contains(&goal))
        .map(|c| (c.item, c.priority.trunc()))
        .filter(|&(_, w)| w != 0)
        .collect();
    crate::ground::weighted_pick(&items, floor, rng)
}

/// A queued item's standing (`0x64a910`): its priority, plus
/// `max(500 x share, 1) + max(sqrt(turns) / 3, 1) x 100` while it is under
/// way, plus `max(3 - place, 1) x 300`, plus 500 when the governor did not
/// order it itself (`own`; no `+0x20`); at least 1. (The `+500` for the
/// item of the military queue that the empire asked for is not ported:
/// the governor does not fill that queue.)
pub fn queued_priority(
    priority: Fixed,
    own: bool,
    place: usize,
    share: Fixed,
    turns: i64,
) -> Fixed {
    let mut v = priority;
    if !own {
        v += Fixed::from_int(500);
    }
    if share > Fixed::ZERO && share < Fixed::ONE {
        v += (share * Fixed::from_int(500)).max(Fixed::ONE);
        let root = Fixed::from_int(isqrt(turns.max(0)));
        v += root.div_int(3).max(Fixed::ONE) * Fixed::from_int(100);
    }
    let bonus = 3i64
        .saturating_sub(i64::try_from(place).unwrap_or(i64::MAX))
        .max(1);
    v += Fixed::from_int(bonus * 300);
    v.max(Fixed::ONE)
}

fn isqrt(n: i64) -> i64 {
    let mut r = 0i64;
    while (r + 1) * (r + 1) <= n {
        r += 1;
    }
    r
}

/// Where a new item of priority `p` goes among the queue's first three
/// standings (`0x64ab80`): after the last one it is below, else first.
/// `None` at place 3 or later: the item is not queued. With more than
/// three items queued the original reads past its three standings; here
/// only they count.
pub fn place(p: Fixed, standings: &[Fixed], queued: usize) -> Option<usize> {
    let n = queued.min(3).min(standings.len());
    let mut at = 0;
    for d in (0..n).rev() {
        if p < standings[d] {
            at = d + 1;
            break;
        }
    }
    (at < 3).then_some(at)
}

/// Items of its own a governor keeps in the improvement queue
/// (`0x64ab80`, queue 2): with this many there, a new one only goes in
/// for one it beats.
pub const OWN_IMPROVEMENTS: usize = 2;

/// Where a new item of priority `p` takes another's place in the
/// improvement queue when the governor has [`OWN_IMPROVEMENTS`] there
/// already: the last of the first three it beats, which is taken out
/// (whoever ordered it). `None` when it beats none: it is not queued.
pub fn replace(p: Fixed, standings: &[Fixed]) -> Option<usize> {
    standings.iter().take(3).rposition(|&s| p > s)
}

/// Remember a new item's weight at place `at` of its queue
/// (`tAIPlanet +0x30`): its priority as a whole number, at least 1. The
/// later places are moved up from the front, so each takes the weight the
/// one before just got: both become the old weight of `at` (the
/// original's slip).
pub fn push_weight(weights: &mut [i64; 3], at: usize, p: Fixed) {
    for i in at + 1..3 {
        weights[i] = weights[i - 1];
    }
    if let Some(w) = weights.get_mut(at) {
        *w = p.trunc().max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&str, i64)]) -> PlanetAiValues {
        PlanetAiValues {
            values: pairs
                .iter()
                .map(|&(t, v)| (t.to_owned(), Fixed::from_int(v)))
                .collect(),
        }
    }

    #[test]
    fn a_planet_with_food_to_spare_pulls_down_poor_farms() {
        let v = values(&[
            ("ScrpFPct", 200),
            ("ScrpFAmt", 75),
            ("KeepFPct", 30),
            ("ScrpMPct", 150),
            ("ScrpMAmt", 75),
            ("KeepMPct", 50),
        ]);
        let n = Fixed::from_int;
        let supply = |eaten, balance| Supply {
            eaten: n(eaten),
            produced: n(eaten + balance),
            balance: n(balance),
            ..Supply::default()
        };
        let area = |slot, kind, made| Producer {
            region: 0,
            slot,
            kind,
            made: n(made),
            yields: n(5),
            fertility: 3,
            minerals: 2,
        };
        let (farm, mine) = (AreaKind::Farm, AreaKind::Mine);
        // 30% of 100 spare food is the bar for farms.
        let areas = [area(0, farm, 29), area(1, farm, 30)];
        let went = |food: &Supply, minerals: &Supply, areas: &[Producer], kind| {
            let mut went = [0; 3];
            for seed in 0..200 {
                let pick = scrap(&v, kind, food, minerals, areas, &mut GameRng::new(seed));
                went[pick.map_or(2, |p| p.1)] += 1;
            }
            went
        };
        let none = supply(10, 0);
        let g = went(&supply(50, 100), &none, &areas, farm);
        // The keeping has twice the largest weight, 60 to 1 here, and a
        // farm far below the average is left out of the draw.
        assert_eq!(g, [0, 0, 200]);
        // One that makes nothing against one that makes much.
        let areas = [area(0, farm, 0), area(1, farm, 29)];
        let g = went(&supply(50, 100), &none, &areas, farm);
        assert!(g[0] > 20 && g[1] == 0 && g[2] > g[0], "{g:?}");
        // Not enough to spare: by share, by amount.
        assert_eq!(went(&supply(100, 100), &none, &areas, farm)[2], 200);
        assert_eq!(went(&supply(10, 75), &none, &areas, farm)[2], 200);
        // Good soil is kept.
        let mut good = areas;
        good[0].yields = n(6);
        good[1].yields = n(6);
        assert_eq!(went(&supply(50, 100), &none, &good, farm)[2], 200);
        // Mines go by the spare food, so without any they all stay.
        let mines = [area(0, mine, 0), area(1, mine, 29)];
        let rich = supply(50, 100);
        assert_eq!(went(&none, &rich, &mines, mine)[2], 200);
        assert!(went(&supply(50, 100), &rich, &mines, mine)[0] > 20);
    }

    #[test]
    fn seats_are_worth_building_where_the_original_would() {
        let main = SeatFacts {
            is_main: true,
            population: Fixed::from_int(10),
            main_population: Fixed::from_int(10),
            room: true,
            ..SeatFacts::default()
        };
        // A main planet without a seat: 50 a person, 50 for room.
        assert_eq!(system_seat(&main), Fixed::from_int(550));
        // Five people are not enough.
        let small = SeatFacts {
            population: Fixed::from_int(5),
            main_population: Fixed::from_int(5),
            ..main
        };
        assert_eq!(system_seat(&small), Fixed::from_int(-100));
        // With the seat already there, nothing.
        let seated = SeatFacts {
            main_system_seat: true,
            ..main
        };
        assert_eq!(system_seat(&seated), Fixed::from_int(-100));
        // Another planet over twice the seat's people may take it over.
        let big = SeatFacts {
            is_main: false,
            main_system_seat: true,
            population: Fixed::from_int(25),
            main_population: Fixed::from_int(10),
            ..main
        };
        assert_eq!(system_seat(&big), Fixed::from_int(1500));
        // Not in the capital's system, where the capital holds the seat.
        let near = SeatFacts {
            in_capital_system: true,
            main_imperial_seat: true,
            ..big
        };
        assert_eq!(system_seat(&near), Fixed::from_int(-100));
        // The imperial seat: only the capital without one.
        let capital = SeatFacts {
            is_capital: true,
            ..main
        };
        assert_eq!(imperial_seat(&capital), Fixed::from_int(1000));
        assert_eq!(imperial_seat(&main), Fixed::from_int(-1000));
    }

    #[test]
    fn regional_zoning_adds_to_the_commonest_or_the_rarest_kind() {
        use crate::empire::{ZONING_BALANCED, ZONING_NATURAL, ZONING_SPECIALIZED};
        let v = PlanetAiValues {
            values: vec![
                ("SpecZone".into(), Fixed::from_int(20)),
                ("BalZone".into(), Fixed::from_int(10)),
            ],
        };
        let zoned = |counts: [u8; 4], zoning: u8| {
            let mut f = PlanetFacts {
                population: Fixed::from_int(10),
                ..PlanetFacts::default()
            };
            f.counts[1..5].copy_from_slice(&counts);
            let mut g = Goals::default();
            zone(&mut g, &v, &f, zoning, &mut GameRng::new(3));
            ZONED.map(|k| g.get(goal::dea(k)).trunc())
        };
        assert_eq!(zoned([0, 3, 1, 1], ZONING_NATURAL), [0; 4]);
        assert_eq!(zoned([0, 3, 1, 1], ZONING_SPECIALIZED), [0, 20, 0, 0]);
        // One of two as common, never a rarer kind.
        let tied = zoned([0, 2, 1, 2], ZONING_SPECIALIZED);
        assert!(tied == [0, 20, 0, 0] || tied == [0, 0, 0, 20], "{tied:?}");
        // A single area is no speciality, and even counts have none.
        assert_eq!(zoned([0, 1, 1, 0], ZONING_SPECIALIZED), [0; 4]);
        assert_eq!(zoned([2; 4], ZONING_SPECIALIZED), [0; 4]);
        assert_eq!(zoned([3, 3, 1, 2], ZONING_BALANCED), [0, 0, 20, 0]);
        assert_eq!(zoned([2; 4], ZONING_BALANCED), [0; 4]);
        let tied = zoned([3, 1, 1, 2], ZONING_BALANCED);
        assert!(tied == [0, 20, 0, 0] || tied == [0, 0, 20, 0], "{tied:?}");
    }

    #[test]
    fn specialized_zoning_squares_what_good_regions_add() {
        let v = PlanetAiValues {
            values: vec![
                ("LushReg".into(), Fixed::from_int(20)),
                ("RichReg".into(), Fixed::from_int(15)),
                ("ResDEA".into(), Fixed::from_int(7)),
            ],
        };
        let mut f = PlanetFacts {
            population: Fixed::from_int(10),
            lush: true,
            rich: true,
            regions: 4,
            built: 2,
            research_use: Fixed::ONE,
            ..PlanetFacts::default()
        };
        let wants = |f: &PlanetFacts| {
            let poor = PlanetFacts {
                lush: false,
                rich: false,
                regions: 9,
                ..f.clone()
            };
            let (g, plain) = (score(&v, f), score(&v, &poor));
            [goal::DEA_FARM, goal::DEA_MINE, goal::DEA_RESEARCH]
                .map(|t| (g.get(t) - plain.get(t)).trunc())
        };
        // Half of 20 on a barren planet, and no word on research yet.
        assert_eq!(wants(&f), [10, 15, 0]);
        f.specialized = true;
        assert_eq!(wants(&f), [100, 225, 7]);
    }

    #[test]
    fn a_seat_worth_building_is_a_goal_and_wants_a_government_area() {
        let v = PlanetAiValues::default();
        let f = PlanetFacts {
            population: Fixed::from_int(10),
            system_seat: Fixed::from_int(550),
            imperial_seat: Fixed::from_int(-1000),
            ..PlanetFacts::default()
        };
        let base = score(
            &v,
            &PlanetFacts {
                system_seat: Fixed::from_int(-100),
                ..f.clone()
            },
        );
        let g = score(&v, &f);
        assert_eq!(g.get(goal::SYST_SEAT), Fixed::from_int(550));
        assert_eq!(g.get(goal::IMPE_SEAT), Fixed::ZERO);
        assert_eq!(
            g.get(goal::DEA_GOV) - base.get(goal::DEA_GOV),
            Fixed::from_int(550)
        );
        // A seat is priced by its goal: (1 + 550) x 10 / 200.
        let (p, served) = building_priority(
            &g,
            &v,
            &std::collections::BTreeMap::new(),
            "SystSeat",
            &[],
            200,
            1,
        );
        assert_eq!(p, Fixed::from_int(5510).div_int(200));
        assert_eq!(served, [goal::SYST_SEAT]);
        // One worth nothing is -10 before the division.
        let (p, served) = building_priority(
            &base,
            &v,
            &std::collections::BTreeMap::new(),
            "SystSeat",
            &[],
            200,
            1,
        );
        assert_eq!(p, Fixed::from_int(-100).div_int(200));
        assert!(served.is_empty());
    }

    #[test]
    fn goals_start_at_the_war_footings_column() {
        let table = [
            (Tag::new("MaxPop"), [1, 1, 2, 3, 4]),
            (Tag::new("DEAFarm"), [1; 5]),
            (Tag::new("CemprPop"), [0; 5]),
        ]
        .into_iter()
        .collect();
        let g = Goals::start(&table, 3);
        assert_eq!(g.get(goal::MAX_POP), Fixed::from_int(3));
        assert_eq!(g.find(Tag::new("CemprPop")), Some(Fixed::ZERO));
        assert_eq!(g.find(goal::EMPLOYEE), None);
        // The scoring starts an area's own goal over.
        let f = PlanetFacts {
            population: Fixed::ONE,
            jobs: Fixed::ONE,
            food_regions: true,
            ..PlanetFacts::default()
        };
        let g = score_from(g, &values(&[("PopCap", 0)]), &f);
        assert_eq!(g.get(goal::DEA_FARM), Fixed::ZERO);
        assert_eq!(g.get(goal::MAX_POP), Fixed::from_int(3));
    }

    /// A kind the owner asked for gains `PlayDEAI`; every other kind loses
    /// `PlayDEAD`, and with nothing asked for none does.
    #[test]
    fn a_persons_requests_come_before_other_areas() {
        let v = values(&[("PlayDEAI", 500), ("PlayDEAD", 2000)]);
        let mut f = PlanetFacts {
            population: Fixed::ONE,
            jobs: Fixed::ONE,
            food_regions: true,
            mineral_regions: true,
            ..PlanetFacts::default()
        };
        let plain = score(&v, &f);
        f.asked[usize::from(AreaKind::Research.code())] = true;
        let asked = score(&v, &f);
        let gain = |g: Tag| asked.get(g) - plain.get(g);
        assert_eq!(gain(goal::DEA_RESEARCH), Fixed::from_int(500));
        assert_eq!(gain(goal::DEA_FARM), Fixed::from_int(-2000));
        assert_eq!(gain(goal::DEA_MINE), Fixed::from_int(-2000));
    }

    #[test]
    fn a_half_built_planet_wants_research() {
        let v = values(&[("ResDEA", 100), ("ImpRes", 20)]);
        // 90 points of a capacity of 100, at no `OverRsch` level.
        let used = research_use(90, 100, Fixed::ZERO);
        assert_eq!(used, Fixed::from_ratio(9, 10).unwrap());
        assert_eq!(research_use(90, 0, Fixed::ZERO), Fixed::ZERO);
        let mut f = PlanetFacts {
            population: Fixed::ONE,
            jobs: Fixed::ONE,
            regions: 4,
            built: 3,
            research_use: used,
            ..PlanetFacts::default()
        };
        assert_eq!(score(&v, &f).get(goal::DEA_RESEARCH), Fixed::ZERO);
        // The queue's areas count as built, but not for the share.
        f.queued[1] = 1;
        let base = -v.get("DEARedAB");
        let g = score(&v, &f);
        assert_eq!(g.get(goal::DEA_RESEARCH), base + used * v.get("ResDEA"));
        assert_eq!(g.get(goal::RESEA_CAP), Fixed::ZERO);
        f.built_research = 1;
        let g = score(&v, &f);
        assert_eq!(
            g.get(goal::DEA_RESEARCH),
            base + (used * v.get("ResDEA")).div_int(2)
        );
        assert_eq!(g.get(goal::RESEA_CAP), used * v.get("ImpRes"));
    }

    #[test]
    fn rich_and_lush_regions_want_mines_and_farms() {
        let v = values(&[("LushReg", 100), ("RichReg", 150)]);
        let f = PlanetFacts {
            population: Fixed::ONE,
            jobs: Fixed::ONE,
            food_regions: true,
            mineral_regions: true,
            ..PlanetFacts::default()
        };
        let plain = score(&v, &f);
        let farm = |n| {
            let f = PlanetFacts {
                lush: true,
                biodiversity: n,
                ..f.clone()
            };
            score(&v, &f).get(goal::DEA_FARM) - plain.get(goal::DEA_FARM)
        };
        assert_eq!(
            [0, 1, 2, 4].map(farm),
            [50, 75, 100, 200].map(Fixed::from_int)
        );
        let rich = PlanetFacts { rich: true, ..f };
        assert_eq!(
            score(&v, &rich).get(goal::DEA_MINE) - plain.get(goal::DEA_MINE),
            Fixed::from_int(150)
        );
    }

    #[test]
    fn empty_planets_score_nothing() {
        assert_eq!(
            score(&PlanetAiValues::default(), &PlanetFacts::default()),
            Goals::default()
        );
    }

    #[test]
    fn hungry_planets_want_farms() {
        let v = values(&[("NeedFood", 3), ("XtraFood", 5), ("DEARedNB", 20)]);
        let mut f = PlanetFacts {
            population: Fixed::from_int(10),
            jobs: Fixed::from_int(10),
            food_regions: true,
            ..PlanetFacts::default()
        };
        f.food = Supply {
            eaten: Fixed::from_int(10),
            produced: Fixed::from_int(10),
            ..Supply::default()
        };
        let g = score(&v, &f);
        // Balance 0 is under XtraFood: 10 x 5 x 3, over no farms + 1.
        assert_eq!(g.get(goal::DEA_FARM), Fixed::from_int(150));
        assert_eq!(g.get(goal::EMPLOYEE), Fixed::ZERO);
        // A farm in the queue takes 20 off, and every kind loses the
        // default 1 for DEARedAB.
        f.queued[1] = 1;
        f.counts[1] = 1;
        let g = score(&v, &f);
        assert_eq!(g.get(goal::DEA_FARM), Fixed::from_int(75 - 20 - 1));
        assert_eq!(g.get(goal::BIO_HA_CAP), Fixed::from_int(150));
    }

    #[test]
    fn unrest_scales_with_area_products() {
        let v = values(&[("UnrGov", 2), ("GovDEA", 7)]);
        let f = PlanetFacts {
            population: Fixed::from_int(4),
            jobs: Fixed::from_int(2),
            unrest: Fixed::from_int(10),
            gov_mul: Fixed::from_int(2),
            rec_mul: Fixed::ONE,
            mil_mul: Fixed::ONE,
            ..PlanetFacts::default()
        };
        let g = score(&v, &f);
        // Half the people have no job: Employee 0.5 x UnemPri (1).
        assert_eq!(g.get(goal::EMPLOYEE), Fixed::from_ratio(1, 2).unwrap());
        // A clean planet still wants less pollution, at 70; one left with
        // 9 for each region wants it at 9 x 10.
        assert_eq!(g.get(goal::POLLUTIO), Fixed::from_int(70));
        let dirty = PlanetFacts { mess: 9, ..f };
        let v10 = values(&[("PolClean", 10)]);
        assert_eq!(
            score(&v10, &dirty).get(goal::POLLU_CLN),
            Fixed::from_int(90)
        );
        // 10 x 2 over no government areas + 1, times the product 2.
        assert_eq!(g.get(goal::DEA_GOV), Fixed::from_int(40));
        assert_eq!(g.get(goal::GOV_CAP), Fixed::ZERO);
    }

    #[test]
    fn area_priority_counts_jobs_and_goals() {
        let mut g = Goals::default();
        g.set(goal::EMPLOYEE, Fixed::from_int(2));
        g.set(goal::DEA_FARM, Fixed::from_int(10));
        // (2 + 2 x 3 + 2 x 10) x 10 / 40 = 7.
        assert_eq!(
            area_priority(&g, AreaKind::Farm, Fixed::from_int(3), 40),
            Fixed::from_int(7)
        );
        // A small positive result becomes 5; a free area divides by 1.
        assert_eq!(
            area_priority(&Goals::default(), AreaKind::Spaceport, Fixed::ZERO, 1000),
            Fixed::from_int(5)
        );
        assert_eq!(
            area_priority(&Goals::default(), AreaKind::Spaceport, Fixed::ZERO, 0),
            Fixed::from_int(20)
        );
    }

    #[test]
    fn draw_picks_a_served_goal_then_its_area() {
        let mut g = Goals::default();
        g.set(goal::DEA_MINE, Fixed::from_int(50));
        // A larger goal no candidate serves is never drawn.
        g.set(goal::DEA_FARM, Fixed::from_int(500));
        let c = [AreaKind::Research, AreaKind::Mine].map(|k| area_candidate(&g, k, Fixed::ONE, 10));
        let mut rng = GameRng::new(7);
        for _ in 0..20 {
            assert_eq!(draw(&g, &c, &mut rng), Some(Item::Area(AreaKind::Mine)));
        }
        assert_eq!(draw(&Goals::default(), &c, &mut rng), None);
    }

    fn entry(tag: &str, op: Combine, v: Fixed) -> Entry {
        Entry {
            tag: Tag::new(tag),
            op,
            value: v,
        }
    }

    #[test]
    fn a_queued_factory_counts_what_it_will_use() {
        let conversion = [
            [Fixed::from_int(2), Fixed::ONE],
            [Fixed::from_int(4), Fixed::from_int(3)],
        ];
        let none = crate::modifiers::Modifiers::default();
        // 5 x 8 x 2 / 10 minerals, and it makes 5 x 8.
        let plain = queued_factory([8, 5], &conversion, &none);
        assert_eq!(plain.minerals, Fixed::from_int(8));
        assert_eq!(plain.bio, Fixed::ZERO);
        assert_eq!(plain.industry, Fixed::from_int(40));
        // A conversion level up, and capacity for bio goods.
        let mods = crate::modifiers::Modifiers(vec![
            entry("ManuConv", Combine::Add, Fixed::ONE),
            entry("ManuCapB", Combine::Add, Fixed::from_int(2)),
        ]);
        let both = queued_factory([8, 5], &conversion, &mods);
        assert_eq!(both.minerals, Fixed::from_int(16));
        assert_eq!(both.bio, Fixed::ONE);
        assert_eq!(both.industry, Fixed::from_int(50));
    }

    #[test]
    fn values_are_worth_their_scale() {
        let half = Fixed::from_ratio(1, 2).unwrap();
        let up = Some(('+', Fixed::from_int(20)));
        let down = Some(('-', Fixed::from_int(20)));
        let e = |op, v| entry("BioHaCap", op, v);
        assert_eq!(value_worth(None, &e(Combine::Add, half)), Fixed::ONE);
        assert_eq!(value_worth(up, &e(Combine::Add, half)), Fixed::from_int(10));
        assert_eq!(value_worth(up, &e(Combine::Set, half)), Fixed::from_int(10));
        assert_eq!(
            value_worth(up, &e(Combine::Sub, half)),
            Fixed::from_int(-10)
        );
        assert_eq!(
            value_worth(down, &e(Combine::Add, half)),
            Fixed::from_int(-10)
        );
        // `*` goes by the value alone.
        let ten = Fixed::from_int(10);
        assert_eq!(
            value_worth(up, &e(Combine::Mul, Fixed::ZERO)),
            Fixed::from_int(-10000)
        );
        assert_eq!(value_worth(up, &e(Combine::Mul, Fixed::ONE)), Fixed::ZERO);
        assert_eq!(
            value_worth(up, &e(Combine::Mul, Fixed::from_int(2))),
            Fixed::from_int(20)
        );
        assert_eq!(
            value_worth(up, &e(Combine::Mul, -Fixed::from_int(2))),
            Fixed::from_int(-20)
        );
        assert_eq!(
            value_worth(up, &e(Combine::Mul, half)),
            -(Fixed::from_int(2) * ten)
        );
        assert_eq!(
            value_worth(down, &e(Combine::Mul, half)),
            Fixed::from_int(20)
        );
        assert_eq!(
            value_worth(up, &e(Combine::Mul, -half)),
            Fixed::from_int(-200)
        );
        // `/` is `*` of the inverse.
        assert_eq!(value_worth(up, &e(Combine::Div, half)), Fixed::from_int(20));
        assert_eq!(value_worth(up, &e(Combine::Div, Fixed::ZERO)), Fixed::ZERO);
    }

    #[test]
    fn buildings_are_priced_by_their_goals() {
        let mut g = Goals::default();
        g.set(goal::BIO_HA_CAP, Fixed::from_int(3));
        g.set(goal::EMPLOYEE, Fixed::from_int(2));
        let scales: std::collections::BTreeMap<Tag, (char, Fixed)> = [
            (Tag::new("BioHaCap"), ('+', Fixed::from_int(20))),
            (Tag::new("Employee"), ('+', Fixed::from_int(100))),
        ]
        .into_iter()
        .collect();
        let pai = values(&[]);
        let half = Fixed::from_ratio(1, 2).unwrap();
        let vals = [
            entry("Cost", Combine::Set, Fixed::from_int(40)),
            entry("BioHaCap", Combine::Add, half),
            entry("Employee", Combine::Set, half),
            entry("Unscored", Combine::Add, Fixed::ONE),
        ];
        // p = 1 - 5 + 3 x 10 + 2 x 50 = 126; 10p / 40 = 31.5.
        let (p, goals) = building_priority(&g, &pai, &scales, "SoilEnrc", &vals, 40, 2);
        assert_eq!(p, Fixed::from_int(63).div_int(2));
        assert_eq!(goals, [goal::BIO_HA_CAP, goal::EMPLOYEE]);
        // Bots divide a result above 3 by 3.
        let (p, _) = building_priority(&g, &pai, &scales, "BioBots", &vals, 40, 2);
        assert_eq!(p, Fixed::from_int(63).div_int(6));
        // A small result becomes 5, for anything but bots.
        let (p, goals) = building_priority(&Goals::default(), &pai, &scales, "X", &[], 100, 1);
        assert_eq!((p, goals), (Fixed::from_int(5), Vec::new()));
    }

    #[test]
    fn new_items_go_after_higher_standings() {
        let s = [900, 600, 300].map(Fixed::from_int);
        assert_eq!(place(Fixed::from_int(50), &[], 0), Some(0));
        assert_eq!(place(Fixed::from_int(50), &s[..1], 1), Some(1));
        assert_eq!(place(Fixed::from_int(700), &s[..2], 2), Some(1));
        assert_eq!(place(Fixed::from_int(950), &s, 3), Some(0));
        assert_eq!(place(Fixed::from_int(50), &s, 3), None);
        assert_eq!(place(Fixed::from_int(50), &s, 5), None);
        assert_eq!(
            queued_priority(Fixed::from_int(7), true, 0, Fixed::ZERO, 0),
            Fixed::from_int(907)
        );
        // Someone else's order ranks 500 higher.
        assert_eq!(
            queued_priority(Fixed::from_int(7), false, 0, Fixed::ZERO, 0),
            Fixed::from_int(1407)
        );
        // Half built after 9 turns: + 250 + 100 (sqrt 9 / 3 = 1).
        assert_eq!(
            queued_priority(
                Fixed::from_int(7),
                true,
                4,
                Fixed::from_ratio(1, 2).unwrap(),
                9
            ),
            Fixed::from_int(7 + 250 + 100 + 300)
        );
    }

    #[test]
    fn a_full_improvement_queue_swaps_an_item_it_beats() {
        let s = [900, 600].map(Fixed::from_int);
        assert_eq!(replace(Fixed::from_int(600), &s), None);
        assert_eq!(replace(Fixed::from_int(601), &s), Some(1));
        // The last one it beats goes, even when it beats the first too.
        assert_eq!(replace(Fixed::from_int(950), &s), Some(1));
        assert_eq!(replace(Fixed::from_int(950), &s[..1]), Some(0));
    }

    #[test]
    fn a_new_items_weight_pushes_the_others_back() {
        let mut w = [40, 30, 20];
        push_weight(&mut w, 0, Fixed::from_ratio(19, 2).unwrap());
        assert_eq!(w, [9, 40, 40]);
        let mut w = [40, 30, 20];
        push_weight(&mut w, 1, Fixed::ZERO);
        assert_eq!(w, [40, 1, 30]);
        push_weight(&mut w, 2, Fixed::from_int(7));
        assert_eq!(w, [40, 1, 7]);
    }
}
