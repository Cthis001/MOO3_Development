//! Governments and taxes (plan item 3.8): the starting government, the
//! empire's tax split, the viceroy that sets each planet's tax rate, and
//! the taxes each planet pays. See
//! `docs/reverse-engineering/government-unrest-research.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x672c30: Empire slot 74: the starting government.
// - 0x4be430: The new-game screen sets the difficulty that DifficultyModifiers reads.
// - 0x66b6d0: The government area joins its empire's list, which its Tag_Values read.

use moo3_core::{Fixed, GameRng, StableHash, StateHasher};
use moo3_data::rules::government::{GovernmentTables, GOVERNMENTS};

use crate::modifiers::{Combine, Modifiers, Tag};
use crate::system::Region;

/// Government names, by index (the column order of the tables).
pub const NAMES: [&str; GOVERNMENTS] = [
    "Unique",
    "Despotism",
    "Monarchy",
    "Oligarchy",
    "Constitutional Monarchy",
    "Corporate",
    "Democracy",
    "Parliamentary",
    "Republicanism",
    "Hive",
    "Unification",
];

/// The governments each series allows, first to last (hard-coded at
/// `0x9283a0`): Unique; Absolutist; Representative; Collectivist.
const SERIES: [(u8, u8); 4] = [(0, 0), (1, 4), (5, 8), (9, 10)];

/// The series a government belongs to (`0x9283c0`, empire slot 97).
pub fn series(government: u8) -> u8 {
    SERIES
        .iter()
        .position(|&(a, b)| (a..=b).contains(&government))
        .unwrap_or(0) as u8
}

/// Highest planet tax rate the viceroy sets, in thousandths (`0x922e78`).
pub const MAX_PLANET_TAX: i64 = 450;

/// Most the viceroy moves a planet's tax rate in one turn, in thousandths.
const VICEROY_STEP: i64 = 10;

/// The empire's tax rates (empire `+0xa0`, `+0xa8`, `+0xb0`), as shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TaxRates {
    /// The empire's own rate, on every planet.
    pub empire: Fixed,
    /// The system's rate, on every planet (returned by each system).
    pub system: Fixed,
    /// The part of the normal total left for planets.
    pub planet: Fixed,
}

impl TaxRates {
    /// The starting split for a government (`0x685140`): the empire and
    /// system take their percent of the total, and planets the rest.
    pub fn new(tables: &GovernmentTables, government: u8) -> Self {
        let g = usize::from(government).min(GOVERNMENTS - 1);
        let total = tables.total_tax[g];
        let empire = Fixed::from_int(tables.empire_tax[g] * total).div_int(10000);
        let system = Fixed::from_int(tables.system_tax[g] * total).div_int(10000);
        let planet = Fixed::from_int(total).div_int(100) - (empire + system);
        Self {
            empire,
            system,
            planet,
        }
    }
}

impl StableHash for TaxRates {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.empire);
        h.value(&self.system);
        h.value(&self.planet);
    }
}

/// The starting government (`0x685140`): a draw among the governments the
/// race's series allows, each weighted by the square of how much the
/// species likes it (`SpecGovernment`). Governments it does not like
/// (weight 0 or less) are never drawn; if it likes none, the series' first
/// government. A race with no series draws from all eleven.
pub fn starting_government(
    tables: &GovernmentTables,
    species: i64,
    series: Option<u8>,
    rng: &mut GameRng,
) -> u8 {
    let (first, last) = series
        .and_then(|s| SERIES.get(usize::from(s)))
        .copied()
        .unwrap_or((0, GOVERNMENTS as u8 - 1));
    let prefs = usize::try_from(species)
        .ok()
        .and_then(|s| tables.preference.get(s));
    // The original's weighted list (`0x4201c0`) inserts each entry at the
    // front, so the draw walks the governments last to first.
    let weights: Vec<(u8, i64)> = (first..=last)
        .rev()
        .filter_map(|g| {
            let w = prefs.map_or(0, |p| p[usize::from(g)]);
            (w > 0).then_some((g, w))
        })
        .collect();
    let total: i64 = weights.iter().map(|&(_, w)| w * w).sum();
    if total == 0 {
        return first;
    }
    let r = rng.range_i64(0, total);
    let mut sum = 0;
    for &(g, w) in &weights {
        sum += w * w;
        if r < sum {
            return g;
        }
    }
    first
}

/// The viceroy's new tax rate for a planet, in thousandths (`0x6436d0`).
///
/// It compares how far the planet's total rate (planet, system and empire)
/// is above the government's normal total with how far unrest allows
/// (`UnrestTaxAdjustment`), and moves the planet's rate toward that by at
/// most 1 % a turn, never above 45 %.
///
/// `kept` is the empire's record of a person's tax order for the planet
/// ([`KeptOrder`], [`kept_step`]): its rate and how far the viceroy may move
/// this turn. A step of 0 leaves the rate alone; a smaller step than the
/// usual 10 also keeps the rate within that step of the person's. When
/// the result is the current rate the viceroy gives no order, so the
/// caller leaves the planet's rate as it is.
pub fn viceroy_rate(
    tables: &GovernmentTables,
    government: u8,
    rates: &TaxRates,
    planet_rate: Fixed,
    unrest: i64,
    kept: Option<(i64, i64)>,
) -> i64 {
    let current = (planet_rate * Fixed::from_int(1000)).trunc();
    let step = kept.map_or(VICEROY_STEP, |(_, s)| s.min(VICEROY_STEP));
    if step == 0 {
        return current;
    }
    let total = planet_rate + rates.system + rates.empire;
    let normal = tables
        .total_tax
        .get(usize::from(government))
        .copied()
        .unwrap_or(0);
    let over = (total * Fixed::from_int(1000) - Fixed::from_int(normal * 10)).trunc();
    let allowed = tables.tax_adjustment(unrest) * 10;
    let mut next = match allowed.cmp(&over) {
        std::cmp::Ordering::Equal => return current,
        std::cmp::Ordering::Less => current - (over - allowed).min(step),
        std::cmp::Ordering::Greater => current + (allowed - over).min(step),
    };
    if let Some((base, _)) = kept.filter(|_| next != current && step != VICEROY_STEP) {
        next = next.min(base + step).max(base - step);
    }
    next.min(MAX_PLANET_TAX)
}

/// How long the empire keeps a person's planet tax order (order 4's row
/// of the AI's order table, `0x9c5360`, set up by `0x61d270`): 10 turns.
pub const KEPT_TAX_TURNS: i8 = 10;
/// How long it keeps a person's order for a planet's spending share (order
/// 6's row): 12 turns.
pub const KEPT_SHARE_TURNS: i8 = 12;
/// What a kept order's weight loses each turn (the row's `-` and 2, the
/// default of every row, `0x61d8f0`).
const KEPT_FADE: i64 = 2;
/// A kept order's weight with no ruler (the rows' default, 22).
const KEPT_WEIGHT: i64 = 22;
/// What the ruler's job adds to its ability for a kept order's weight
/// (leader slot 21, `0x68f310`: the table at `0x9291a0` by the job's
/// class gives 5 for the ruler's).
const KEPT_RULER: i64 = 5;

/// A person's order for one planet's tax rate or one of its spending
/// shares, as the empire's AI keeps it
/// (`tAICommerce`, the records at `+0x1c`): the record (`0x6420d0`)
/// is made when the order is carried out (`tAICommandOneArg` slot 11,
/// `0x61ce10`) if it was not the viceroy's own (the order's `+0x10` is 0,
/// as the planet screen's spinner leaves it, `0x4225d0`). The viceroy then
/// holds back for a while ([`kept_step`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KeptOrder {
    pub star: moo3_core::StarId,
    pub orbit: u8,
    /// The spending category (order 6), or none for the tax rate (order
    /// 4).
    pub category: Option<u8>,
    /// The rate or share the person ordered, in thousandths (record
    /// `+0x00`, or `+0x08` of order 6).
    pub value: i64,
    /// Record `+0x40`: twice the ruler's ability and 5, or 22 with no
    /// ruler, less 2 each turn.
    pub weight: Fixed,
    /// Record `+0x51`: turns left; the record goes when it is below 1.
    pub turns: i8,
}

impl KeptOrder {
    /// Its weight rounded up (`0x6f3bb0`).
    fn rounded_weight(&self) -> i64 {
        let raw = self.weight.raw();
        raw.div_euclid(65536) + i64::from(raw & 0xffff != 0)
    }
}

impl StableHash for KeptOrder {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.star.0);
        h.u8(self.orbit);
        h.u8(self.category.unwrap_or(u8::MAX));
        h.i64(self.value);
        h.i64(self.weight.raw());
        h.u8(self.turns as u8);
    }
}

/// A kept tax order's starting weight: `2 x (ability + 5)` with the
/// empire's ruler (`0x61ce10`, its leader slots 19 and 21), else 22.
/// The autosaves' records start at 30 for a ruler of ability 10 and 28
/// for one of 9.
pub fn kept_weight(ruler_ability: Option<u8>) -> Fixed {
    Fixed::from_int(ruler_ability.map_or(KEPT_WEIGHT, |a| 2 * (i64::from(a) + KEPT_RULER)))
}

/// Keep a person's order for a planet (`tAICommerce` slot 4, `0x641f90`):
/// a record for the same planet goes first (order 4's row compares only
/// the order and its target, order 6's the category too), and the new one
/// is last.
pub fn keep_order(kept: &mut Vec<KeptOrder>, order: KeptOrder) {
    let same = |k: &KeptOrder| (k.star, k.orbit, k.category);
    kept.retain(|k| same(k) != same(&order));
    kept.push(order);
}

/// One turn of the kept orders (`tAICommerce` slot 15, `0x61b3e0`): those
/// with no turns left go (`0x61bc10` with `0x642430`), then each loses a
/// turn and 2 of its weight (`0x61bb30`).
pub fn age_kept_orders(kept: &mut Vec<KeptOrder>) {
    kept.retain(|k| k.turns >= 1);
    for k in kept.iter_mut() {
        k.turns -= 1;
        k.weight -= Fixed::from_int(KEPT_FADE);
    }
}

/// The viceroy's limit for a planet with a kept order (`0x6436d0`, the
/// last record of order 4 for the planet, `tAICommerce` slot 7): the
/// ordered rate and `10 - weight` rounded up (`0x6f3bb0`), at least 0.
pub fn kept_step(kept: &[KeptOrder], star: moo3_core::StarId, orbit: u8) -> Option<(i64, i64)> {
    let k = kept
        .iter()
        .rev()
        .find(|k| (k.star, k.orbit, k.category) == (star, orbit, None))?;
    let step = VICEROY_STEP - k.rounded_weight();
    Some((k.value, step.clamp(0, VICEROY_STEP)))
}

/// The person's kept spending shares for a planet, as the governor's
/// spending split reads them (`0x61b720` with order 6).
pub fn kept_shares(
    kept: &[KeptOrder],
    star: moo3_core::StarId,
    orbit: u8,
) -> Vec<crate::spending_ai::Request> {
    kept.iter()
        .filter(|k| (k.star, k.orbit) == (star, orbit))
        .filter_map(|k| {
            Some(crate::spending_ai::Request {
                category: k.category?,
                share: k.value,
                weight: k.rounded_weight(),
            })
        })
        .collect()
}

/// Tags taxes read.
pub mod tags {
    use super::Tag;

    /// Tax collection on the planet.
    pub const PLANET_COLLECTION: Tag = Tag::new("mTaxColl");
    /// Tax collection from the system and empire.
    pub const COLLECTION: Tag = Tag::new("gTaxColl");
    /// Unrest.
    pub const UNREST: Tag = Tag::new("MdUnrest");
    /// Oppression a region's people expect, on top of the table's.
    pub const OPPRESSION: Tag = Tag::new("OptOpres");
}

/// The highest species row the oppression table is read at (`0x92841c`).
const MAX_OPPRESSION_SPECIES: i64 = 20;

/// The oppression a species expects under a government (`0x684fc0`):
/// `Oppressometer`, with the species row capped at 20.
pub fn expected_oppression(tables: &GovernmentTables, species: i64, government: u8) -> i64 {
    usize::try_from(species.clamp(0, MAX_OPPRESSION_SPECIES))
        .ok()
        .and_then(|s| tables.oppression.get(s))
        .and_then(|r| r.get(usize::from(government)))
        .copied()
        .unwrap_or(0)
}

/// The empire's slave oppression (empire `+0x204`, set with `+0x200` at
/// game start): `SlaveOppress` for its species family and government,
/// where `-1` (slaves not allowed) counts as 0.
pub fn slave_oppression(tables: &GovernmentTables, species: i64, government: u8) -> i64 {
    usize::try_from(species.clamp(0, MAX_OPPRESSION_SPECIES))
        .ok()
        .and_then(|s| tables.slave_oppression.get(s))
        .and_then(|r| r.get(usize::from(government)))
        .copied()
        .unwrap_or(0)
        .max(0)
}

/// What an empire's government, footing, oppression and difficulty add to
/// its modifiers each turn (`tEmpire` slot 47, `0x685450`):
///
/// * `SpeciesGType` for its species family and government;
/// * `EconSettingMods` for its war footing (empire `+0x14c`);
/// * `AgentOppress` for its oppression (`+0x200`);
/// * `GovChange` for five turns after a change of government (`+0x94`
///   counts the turns since, from 0; it starts at 5), its row picked by
///   whether the new government is in the old one's series (`+0x98`);
/// * `DifficultyModifiers` for the game's difficulty (`0x9c7100`, 0 to
///   3), for computer empires only (a slot that is not the local person's
///   and whose player type is above 2). The local person's never gets
///   it, nor under auto-run, when its type is a computer's
///   ([`crate::Empire::auto_run`]).
pub fn empire_modifiers(
    tables: &GovernmentTables,
    s: &EmpireSettings,
) -> Vec<crate::modifiers::Entry> {
    use crate::modifiers::Entry;
    let species_row = usize::try_from(s.species)
        .ok()
        .and_then(|i| tables.species_government.get(i))
        .and_then(|r| r.get(usize::from(s.government)));
    let footing = tables.economy_settings.get(usize::from(s.footing));
    let oppressed = usize::try_from(s.oppression)
        .ok()
        .and_then(|o| tables.agent_oppression.get(o));
    let change = (s.change_turns < CHANGE_TURNS)
        .then(|| {
            tables
                .government_change
                .get(usize::from(s.other_series))
                .and_then(|r| r.get(s.change_turns as usize))
        })
        .flatten();
    let hard = s
        .computer
        .then(|| tables.difficulty.get(s.difficulty))
        .flatten();
    [species_row, footing, oppressed, change, hard]
        .into_iter()
        .flatten()
        .flat_map(|l| l.iter().filter_map(Entry::from_data))
        .collect()
}

/// Turns of `GovChange` unrest after a change of government.
pub const CHANGE_TURNS: u32 = 5;

/// What [`empire_modifiers`] reads about an empire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmpireSettings {
    /// Its species family (empire slot `0x174`).
    pub species: i64,
    /// `+0x90`.
    pub government: u8,
    /// The war footing (`+0x14c`).
    pub footing: u8,
    /// `+0x200`.
    pub oppression: i64,
    /// Turns since its government last changed (`+0x94`).
    pub change_turns: u32,
    /// Whether that change left its series (`+0x98`).
    pub other_series: bool,
    /// A computer player's, and not a person's under auto-run.
    pub computer: bool,
    pub difficulty: usize,
}

/// Unrest from a planet's taxes (`0x685620`): how many points its total
/// rate is over the government's normal total, priced by
/// `UnrestTaxMod`. An `MdUnrest` entry, `+` when over and `-` when under.
pub fn tax_unrest(
    tables: &GovernmentTables,
    government: u8,
    total_rate: Fixed,
) -> Option<(Combine, Fixed)> {
    let normal = tables
        .total_tax
        .get(usize::from(government))
        .copied()
        .unwrap_or(0);
    let points = (total_rate * Fixed::from_int(100) - Fixed::from_int(normal)).round();
    let unrest = tables.tax_unrest(points);
    match unrest.cmp(&0) {
        std::cmp::Ordering::Greater => Some((Combine::Add, Fixed::from_int(unrest))),
        std::cmp::Ordering::Less => Some((Combine::Sub, Fixed::from_int(-unrest))),
        std::cmp::Ordering::Equal => None,
    }
}

/// Unrest from oppression in one region (same function): each step the
/// empire's oppression differs from what the region's species expects.
/// Oppressing less than expected calms (`+` a negative amount); more
/// angers (`-` a negative amount, which adds).
pub fn oppression_unrest(
    tables: &GovernmentTables,
    species: i64,
    government: u8,
    setting: i64,
    mods: &Modifiers,
) -> Option<(Combine, Fixed)> {
    let expected = Fixed::from_int(expected_oppression(tables, species, government))
        + mods.add(tags::OPPRESSION);
    let d = (expected - Fixed::from_int(setting)).checked_div(tables.oppression_step)?;
    if d > Fixed::ZERO {
        Some((Combine::Add, d * tables.oppression_amount))
    } else if d < Fixed::ZERO {
        Some((Combine::Sub, d * -tables.oppression_amount))
    } else {
        None
    }
}

/// `UnrestBad` rows.
pub const STARVATION: usize = 0;

/// Unrest from hunger in one region (`0x6bccc0`, through `0x685c50` kind
/// 0): `(1 - food) x Starvation / 100` while less than all the region's
/// food needs are met, where `food` is the share met.
pub fn starvation_unrest(tables: &GovernmentTables, food: Fixed) -> Option<Fixed> {
    let per = tables.unrest_bad.get(STARVATION)?.div_int(100);
    let unrest = (Fixed::ONE - food) * per;
    (food < Fixed::ONE && unrest > Fixed::ZERO).then_some(unrest)
}

/// Unrest states.
pub const REVOLT: u8 = 4;
pub const SUBJUGATED: u8 = 5;

/// One turn of a region's unrest (region slot 3, `0x6be820`). The score is
/// what raises unrest times the `MdUnrest` multipliers, plus what lowers
/// it. Then, unless the region is calm and content, two dice (1 to 15
/// each) and `UnrestCheck` move its state up or down, between Content and
/// Revolt. A subjugated region is left alone; an empty one is content.
pub fn update_unrest(
    tables: &GovernmentTables,
    region: &mut Region,
    mods: &Modifiers,
    rng: &mut GameRng,
) {
    if region.unrest_state >= SUBJUGATED {
        return;
    }
    if region.population <= Fixed::ZERO {
        region.unrest_state = 0;
        region.unrest = Fixed::ZERO;
        return;
    }
    region.unrest =
        mods.raising(tags::UNREST) * mods.mul(tags::UNREST) + mods.lowering(tags::UNREST);
    if region.unrest >= Fixed::ZERO || region.unrest_state != 0 {
        let dice = rng.range_i64(1, 16) + rng.range_i64(1, 16);
        let change = tables.unrest_change(region.unrest.trunc(), dice as u8);
        if change != 0 {
            let next = i64::from(region.unrest_state) + change;
            region.unrest_state = next.clamp(0, i64::from(REVOLT)) as u8;
        }
    }
}

/// What raises unrest on a planet, by the name the original gives each
/// cause (`0x685c50`, `0x685620`), for the planet screen's UNREST tab.
#[derive(Debug, Clone, Default)]
pub struct Causes {
    /// What every region with people feels.
    pub everywhere: Vec<(&'static str, Fixed)>,
    /// The unrest modifiers that reach every region from a source with a
    /// name of its own ([`Causes::source`]).
    named: Vec<(&'static str, crate::modifiers::Entry)>,
    sums: Vec<(String, Fixed)>,
}

impl Causes {
    /// Adds a cause's points, when it has any.
    pub fn add(&mut self, cause: &str, points: Fixed) {
        if points <= Fixed::ZERO {
            return;
        }
        match self.sums.iter_mut().find(|(c, _)| c == cause) {
            Some((_, sum)) => *sum += points,
            None => self.sums.push((cause.to_owned(), points)),
        }
    }

    /// Names what raises unrest among `effects`: the empire's leaders
    /// (`LEADER`) and the events it or the planet lives through (`EvEmpMod`,
    /// `EvPltMod`). The original keeps such a name with every modifier
    /// (`+0x20`) and shows its text.
    pub fn source(&mut self, name: &'static str, effects: &[crate::modifiers::Entry]) {
        let unrest = effects.iter().filter(|e| e.tag == tags::UNREST);
        self.named.extend(unrest.map(|e| (name, *e)));
    }

    /// One more region with people.
    pub fn region(&mut self) {
        for (cause, points) in self.everywhere.clone() {
            self.add(cause, points);
        }
    }

    /// A region's own causes: its people's restlessness under their race's
    /// name, hunger with `food` the share met, and oppression against what
    /// their species expects (`family`, the government and the empire's
    /// setting). What hunger and oppression do goes on `mods` too.
    pub fn of_region(
        &mut self,
        tables: &GovernmentTables,
        who: crate::homeworld::RaceInfo<'_>,
        food: Fixed,
        (family, government, setting): (i64, u8, i64),
        mods: &mut Modifiers,
    ) {
        self.add(&who.race.name, who.modifiers(&[]).raising(tags::UNREST));
        if let Some(v) = starvation_unrest(tables, food) {
            mods.push(tags::UNREST, Combine::Add, v);
            self.add("Starve", v);
        }
        let oppressed = oppression_unrest(tables, family, government, setting, mods);
        if let Some((op, value)) = oppressed {
            mods.push(tags::UNREST, op, value);
            // Below 0 either way when it calms them.
            let raises = Modifiers(vec![crate::modifiers::Entry {
                tag: tags::UNREST,
                op,
                value,
            }]);
            self.add("OppBad", raises.raising(tags::UNREST));
        }
        // A multiplier counts for what it adds to all that raises unrest
        // there (region slot 5, `0x6be540`).
        self.name_sources(mods.raising(tags::UNREST));
    }

    /// Adds what each named source does in a region where `raised` is all
    /// that raises unrest.
    fn name_sources(&mut self, raised: Fixed) {
        for (name, e) in self.named.clone() {
            match e.op {
                Combine::Add => self.add(name, e.value),
                Combine::Mul => self.add(name, raised * e.value - raised),
                _ => {}
            }
        }
    }

    /// The causes, the most points first (planet slot 176, `0x6997f0`).
    pub fn sorted(mut self) -> Vec<(String, Fixed)> {
        self.sums.sort_by_key(|c| std::cmp::Reverse(c.1));
        self.sums
    }
}

/// The target class a revolt aims at (` CollatCl` 2).
pub const REVOLT_CLASS: i64 = 2;

/// A revolt (the end of region slot 3, `0x6be950`): a region with people
/// in revolt after its unrest update rolls two dice of `[1, 51)` on the
/// game stream and takes collateral damage (region slot 64, `0x6c0620`)
/// of that strength, aimed at class 2: its buildings and areas
/// ([`crate::planet_buildings::collateral`]), then its people
/// ([`crate::ground::bombard_population`], with `max` the region's room
/// for the planet owner's race). No empire is blamed. Returns how many
/// buildings and areas went, for the planet's `RevoltDestroyBuildings`.
pub fn revolt(
    rules: &crate::research::ResearchRules,
    planet: &mut crate::system::Planet,
    region: usize,
    max: Fixed,
    ruins: crate::planet_buildings::Leaves,
    rng: &mut GameRng,
) -> u32 {
    let Some(r) = planet.body.regions.get(region) else {
        return 0;
    };
    if r.population <= Fixed::ZERO || r.unrest_state != REVOLT {
        return 0;
    }
    let strength = rng.range_i64(1, 51) + rng.range_i64(1, 51);
    let strength = u32::try_from(strength).unwrap_or(0);
    let class = REVOLT_CLASS;
    let gone =
        crate::planet_buildings::collateral(rules, planet, region, class, strength, ruins, rng);
    if let Some(r) = planet.body.regions.get_mut(region) {
        r.population = crate::ground::bombard_population(r.population, max, strength);
    }
    gone
}

/// A planet's unrest (`0x699a20`): the highest of its regions', at least 0.
pub fn planet_unrest(regions: &[Region]) -> Fixed {
    regions
        .iter()
        .map(|r| r.unrest)
        .fold(Fixed::ZERO, |a, u| if u > a { u } else { a })
}

/// An empire's unrest (empire slot 98, `0x679880`, over planet slot 178,
/// `0x699ae0`): the mean of the unrest of its regions that hold people;
/// 0 with none.
pub fn empire_unrest(
    systems: &[Option<crate::system::StarSystem>],
    owner: moo3_core::EmpireId,
) -> Fixed {
    let planets = systems.iter().flatten().flat_map(|s| &s.planets);
    mean_unrest(
        planets
            .filter(|p| p.owner == Some(owner))
            .map(|p| p.body.regions.as_slice()),
    )
}

/// The unrest of a planet's regions with people, added up and at least 0,
/// and how many there are (planet slot 178, `0x699ae0`): what the planet
/// screen's UNREST tab counts (`0x57d4b0`).
pub fn unrest_count(regions: &[Region]) -> (Fixed, usize) {
    let mut sum = Fixed::ZERO;
    let mut count = 0;
    for r in regions.iter().filter(|r| r.population > Fixed::ZERO) {
        sum += r.unrest;
        count += 1;
    }
    (sum.max(Fixed::ZERO), count)
}

/// The mean unrest of the regions with people of some planets, each
/// planet's sum kept at 0 or more.
fn mean_unrest<'a>(planets: impl Iterator<Item = &'a [Region]>) -> Fixed {
    let mut sum = Fixed::ZERO;
    let mut count = 0i64;
    for regions in planets {
        let (own, peopled) = unrest_count(regions);
        sum += own;
        count += peopled as i64;
    }
    if count == 0 {
        Fixed::ZERO
    } else {
        sum.div_int(count)
    }
}

/// The tax collection multipliers a planet's lists give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Collection {
    /// On the planet's own tax: `mTaxColl` times `gTaxColl`.
    pub planet: Fixed,
    /// On its system's tax: `gTaxColl` alone.
    pub system: Fixed,
}

impl Collection {
    pub fn of(mods: &Modifiers) -> Self {
        let system = mods.mul(tags::COLLECTION);
        Self {
            planet: mods.mul(tags::PLANET_COLLECTION) * system,
            system,
        }
    }
}

/// What a planet raises in taxes at its own rate this turn (`tPlanet`
/// slot 41, `0x6b4ab0`): its gross product times its own tax rate, times
/// the collection multipliers, truncated. A planet's tax recipient
/// (`+0x1c`) is the planet itself (`0x693500`), so this goes to its own
/// balance. The original also taxes a second planet value (planet
/// `+0x38`) the same way; it is 0 for a planet.
pub fn planet_taxes(gross_product: i64, trade: i64, rate: Fixed, at: Collection) -> i64 {
    let base = Fixed::from_raw(
        gross_product
            .saturating_add(trade)
            .saturating_mul(rate.raw()),
    );
    (base * at.planet).trunc()
}

/// What a system raises at the system rate (the same slot 41 on
/// `tSystemImp`): the gross product of the empire's planets there, times
/// the rate and the collection multipliers of the system and empire,
/// truncated. It goes to the planet that collects for the system
/// ([`crate::system::collector`]).
pub fn system_taxes(gross_product: i64, trade: i64, rate: Fixed, at: Collection) -> i64 {
    let base = Fixed::from_raw(
        gross_product
            .saturating_add(trade)
            .saturating_mul(rate.raw()),
    );
    (base * at.system).trunc()
}

/// What the empire raises at the empire rate (empire slot 41,
/// `0x678350`): its children's gross product summed down to the planets
/// (`0x6b49a0`), times the rate, rounded, then their trade (`0x6b4a60`)
/// the same way, into the treasury. The system
/// rate's tax goes to a planet in each system ([`system_taxes`]).
pub fn empire_taxes(gross_product: i64, trade: i64, rate: Fixed) -> i64 {
    let part = |x: i64| Fixed::from_raw(x.saturating_mul(rate.raw())).round();
    part(gross_product) + part(trade)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrest_causes_add_up_by_region() {
        let mut c = Causes::default();
        c.everywhere.push(("HighTax", Fixed::ONE));
        c.region();
        c.region();
        c.add("Starve", Fixed::from_int(5));
        c.add("Piracy", Fixed::from_int(-1));
        let want = [("Starve", 5), ("HighTax", 2)];
        let want = want.map(|(n, v)| (n.to_owned(), Fixed::from_int(v)));
        assert_eq!(c.sorted(), want);
    }

    /// A leader's `MdUnrest*=1.05` counts for a twentieth of what raises
    /// unrest; one that calms is no cause.
    #[test]
    fn a_leaders_multiplier_is_a_cause() {
        let times = |v| crate::modifiers::Entry {
            tag: tags::UNREST,
            op: Combine::Mul,
            value: v,
        };
        let half = Fixed::ONE.div_int(2);
        let mut c = Causes::default();
        c.source("LEADER", &[times(Fixed::ONE + half)]);
        c.source("EvPltMod", &[times(half)]);
        c.name_sources(Fixed::from_int(16));
        c.name_sources(Fixed::from_int(4));
        assert_eq!(c.sorted(), [("LEADER".to_owned(), Fixed::from_int(10))]);
    }

    #[test]
    fn empire_tax_rounds() {
        // 1000 x 0.1149 (raw 7530) = 114.9, rounded.
        assert_eq!(empire_taxes(1000, 0, Fixed::from_raw(7530)), 115);
        assert_eq!(empire_taxes(0, 0, Fixed::from_raw(7530)), 0);
        // Trade is rounded on its own: 1.4 and 1.4 make 2, not 3.
        let tenth = Fixed::from_ratio(1, 10).unwrap();
        assert_eq!(empire_taxes(14, 14, tenth), 2);
    }

    fn tables() -> GovernmentTables {
        let mut prefs = [0; GOVERNMENTS];
        prefs[5] = 1;
        prefs[6] = 3;
        GovernmentTables {
            preference: vec![prefs],
            total_tax: [40; GOVERNMENTS],
            empire_tax: [25; GOVERNMENTS],
            system_tax: [15; GOVERNMENTS],
            race_series: Vec::new(),
            unrest_tax_adjustment: vec![(0, 3), (20, -1)],
            oppression: vec![[4; GOVERNMENTS]],
            slave_oppression: Vec::new(),
            oppression_step: Fixed::ONE,
            oppression_amount: Fixed::from_int(-10),
            heavy_foot: [Fixed::ZERO; 2],
            unrest_tax_mod: vec![(0, 0), (5, 6), (10, 10)],
            unrest_check: vec![
                vec![0; 30],
                std::iter::once(100)
                    .chain(std::iter::once(0))
                    .chain(std::iter::repeat(2).take(28))
                    .collect(),
            ],
            unrest_bad: vec![Fixed::from_int(5)],
            unrest_effects: Vec::new(),
            species_government: Vec::new(),
            economy_settings: Vec::new(),
            agent_oppression: Vec::new(),
            difficulty: Vec::new(),
            government_change: Vec::new(),
            transfer_loss: Vec::new(),
            governmod: Vec::new(),
        }
    }

    #[test]
    fn tax_split() {
        let r = TaxRates::new(&tables(), 6);
        assert_eq!(r.empire, Fixed::from_ratio(1, 10).unwrap());
        assert_eq!(r.system, Fixed::from_ratio(6, 100).unwrap());
        // 0.40 - 0.16, each rounded down to 1/65536 first.
        assert_eq!(
            r.planet,
            Fixed::from_int(40).div_int(100) - (r.empire + r.system)
        );
    }

    #[test]
    fn government_draw_follows_squared_weights() {
        let t = tables();
        let mut counts = [0u32; GOVERNMENTS];
        let mut rng = GameRng::new(7);
        for _ in 0..10_000 {
            counts[usize::from(starting_government(&t, 0, Some(2), &mut rng))] += 1;
        }
        // Weights 1 and 3: one in ten Corporate, nine in ten Democracy.
        assert_eq!(counts[5] + counts[6], 10_000);
        assert!((800..1200).contains(&counts[5]), "{counts:?}");
        // A series the species likes nothing in gives its first government.
        assert_eq!(starting_government(&t, 0, Some(3), &mut rng), 9);
        // An unknown species likes nothing.
        assert_eq!(starting_government(&t, 5, Some(1), &mut rng), 1);
    }

    #[test]
    fn viceroy_steps_toward_allowed_rate() {
        let t = tables();
        let r = TaxRates::new(&t, 6);
        // Total 16 %, normal 40 %, allowed 3 points over: raise by 1 %.
        assert_eq!(viceroy_rate(&t, 6, &r, Fixed::ZERO, 0, None), 10);
        // Within a step of the target: land on it.
        let near = Fixed::from_int(265).div_int(1000);
        let at = viceroy_rate(&t, 6, &r, near, 0, None);
        assert!((269..=270).contains(&at), "{at}");
        // High unrest: lower it. 0.30 is stored a little under, so it reads
        // back as 299 thousandths, as in the original.
        let high = Fixed::from_int(30).div_int(100);
        assert_eq!(viceroy_rate(&t, 6, &r, high, 50, None), 289);
        // Never above 45 %.
        let mut big = t.clone();
        big.unrest_tax_adjustment = vec![(0, 90)];
        let top = Fixed::from_int(445).div_int(1000);
        assert_eq!(viceroy_rate(&big, 6, &r, top, 0, None), MAX_PLANET_TAX);
    }

    #[test]
    fn tax_and_oppression_unrest() {
        let t = tables();
        // Normal 40 %: 42 % is 2 points over, at 6 each.
        let over = Fixed::from_int(42).div_int(100);
        assert_eq!(
            tax_unrest(&t, 6, over),
            Some((Combine::Add, Fixed::from_int(12)))
        );
        assert_eq!(tax_unrest(&t, 6, Fixed::from_int(40).div_int(100)), None);
        let none = Modifiers::default();
        assert_eq!(oppression_unrest(&t, 0, 6, 4, &none), None);
        // Oppressing one step more than expected: 10 more unrest.
        assert_eq!(
            oppression_unrest(&t, 0, 6, 5, &none),
            Some((Combine::Sub, Fixed::from_int(-10)))
        );
        assert_eq!(
            oppression_unrest(&t, 0, 6, 2, &none),
            Some((Combine::Add, Fixed::from_int(-20)))
        );
    }

    #[test]
    fn an_empires_unrest_is_the_mean_of_its_settled_regions() {
        let region = |people: i64, unrest: i64| Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::from_int(people),
            people: None,
            areas: Default::default(),
            unrest: Fixed::from_int(unrest),
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
            infrastructure: Fixed::ONE,
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
            eco_raised: Default::default(),
            eco_new: 0,
        };
        // An empty region counts for nothing, however restless.
        let one = [region(3, 6), region(0, 90), region(1, 3)];
        let two = [region(2, 3)];
        let mean = |p: &[&[Region]]| mean_unrest(p.iter().copied());
        assert_eq!(mean(&[&one, &two]), Fixed::from_int(4));
        // A planet below 0 counts as 0, with its regions.
        assert_eq!(mean(&[&two, &[region(1, -9)]]).to_f64(), 1.5);
        assert_eq!(mean(&[]), Fixed::ZERO);
        assert_eq!(empire_unrest(&[], moo3_core::EmpireId(1)), Fixed::ZERO);
        // The planet screen's count: the scores' sum over peopled regions
        // (KLACKON turn 202: Achird I 0.0, Achird II 8.9 across 4).
        let calm = [region(6, -2), region(6, -2), region(0, 50)];
        assert_eq!(unrest_count(&calm), (Fixed::ZERO, 2));
        assert_eq!(unrest_count(&one), (Fixed::from_int(9), 2));
    }

    #[test]
    fn starving_regions_are_unhappy() {
        let t = tables();
        assert_eq!(starvation_unrest(&t, Fixed::ONE), None);
        assert_eq!(starvation_unrest(&t, Fixed::from_int(2)), None);
        // Half fed: 0.5 x 0.05 (5 / 100, stored a little low).
        let half = starvation_unrest(&t, Fixed::from_ratio(1, 2).unwrap()).unwrap();
        assert_eq!(half, Fixed::from_raw(1638));
    }

    #[test]
    fn unrest_score_and_state() {
        let t = tables();
        let mut r = Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::from_int(5),
            people: None,
            areas: Default::default(),
            unrest: Fixed::ZERO,
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
            eco_raised: 0,
            eco_new: 0,
            infrastructure: Fixed::ONE,
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
        };
        let mut m = Modifiers::default();
        m.push(tags::UNREST, Combine::Add, Fixed::from_int(30));
        m.push(tags::UNREST, Combine::Mul, Fixed::from_int(2));
        m.push(tags::UNREST, Combine::Sub, Fixed::from_int(5));
        let mut rng = GameRng::new(1);
        update_unrest(&t, &mut r, &m, &mut rng);
        // 30 x 2 - 5, the multiplier only on what raises it.
        assert_eq!(r.unrest, Fixed::from_int(55));
        // Row 100: dice 2 gives 0, anything else 2.
        assert!(
            r.unrest_state == 0 || r.unrest_state == 2,
            "{}",
            r.unrest_state
        );
        for _ in 0..20 {
            update_unrest(&t, &mut r, &m, &mut rng);
        }
        assert_eq!(r.unrest_state, REVOLT);
        r.population = Fixed::ZERO;
        update_unrest(&t, &mut r, &m, &mut rng);
        assert_eq!((r.unrest, r.unrest_state), (Fixed::ZERO, 0));
        r.unrest_state = SUBJUGATED;
        r.population = Fixed::ONE;
        update_unrest(&t, &mut r, &m, &mut rng);
        assert_eq!(r.unrest_state, SUBJUGATED);
    }

    #[test]
    fn a_kept_tax_order_holds_the_viceroy_back() {
        use moo3_core::StarId;
        let (t, r) = (tables(), TaxRates::default());
        let order = |rate, weight: i64| KeptOrder {
            star: StarId(3),
            orbit: 2,
            category: None,
            value: rate,
            weight: Fixed::from_int(weight),
            turns: KEPT_TAX_TURNS,
        };
        // Twice the ruler's ability and 5, else 22 (the autosaves: 30 for
        // ability 10, 28 for 9).
        assert_eq!(kept_weight(Some(10)), Fixed::from_int(30));
        assert_eq!(kept_weight(Some(9)), Fixed::from_int(28));
        assert_eq!(kept_weight(None), Fixed::from_int(22));
        let mut kept = Vec::new();
        keep_order(&mut kept, order(80, 30));
        keep_order(&mut kept, order(120, 22));
        assert_eq!(kept.len(), 1, "one record a planet, the last kept");
        assert_eq!(kept_step(&kept, StarId(3), 2), Some((120, 0)));
        assert_eq!(kept_step(&kept, StarId(3), 1), None);
        // A weight of 10 or more: the viceroy leaves the rate alone.
        let rate = Fixed::from_int(120).div_int(1000);
        let cur = (rate * Fixed::from_int(1000)).trunc();
        assert_eq!(viceroy_rate(&t, 6, &r, rate, 0, Some((120, 0))), cur);
        assert_ne!(viceroy_rate(&t, 6, &r, rate, 0, None), cur);
        // Each turn a record loses a turn and 2 of its weight; it goes once
        // no turns are left, after its eleventh ageing.
        for _ in 0..6 {
            age_kept_orders(&mut kept);
        }
        assert_eq!((kept[0].turns, kept[0].weight), (4, Fixed::from_int(10)));
        age_kept_orders(&mut kept);
        // Weight 8: a step of 2, around the person's 120.
        assert_eq!(kept_step(&kept, StarId(3), 2), Some((120, 2)));
        // Far under the normal total: up by the step, then pulled to
        // within the step of the person's rate, however far that is.
        assert_eq!(viceroy_rate(&t, 6, &r, Fixed::ZERO, 0, Some((120, 2))), 118);
        assert_eq!(viceroy_rate(&t, 6, &r, Fixed::ZERO, 0, Some((5, 2))), 3);
        let high = Fixed::from_int(300).div_int(1000);
        assert_eq!(viceroy_rate(&t, 6, &r, high, 0, Some((120, 2))), 122);
        for _ in 0..3 {
            age_kept_orders(&mut kept);
        }
        assert_eq!(kept[0].turns, 0);
        // Weight 2 in its last turn: a step of 8.
        assert_eq!(kept_step(&kept, StarId(3), 2), Some((120, 8)));
        age_kept_orders(&mut kept);
        assert!(kept.is_empty());
        // A weight with a fraction rounds up (`0x6f3bb0`).
        let mut odd = order(50, 0);
        odd.weight = Fixed::from_raw(9 * 65536 + 1);
        assert_eq!(kept_step(&[odd], StarId(3), 2), Some((50, 0)));
    }

    #[test]
    fn taxes_on_gross_product() {
        let rate = Fixed::from_int(2).div_int(10);
        assert_eq!(
            planet_taxes(1000, 0, rate, Collection::of(&Modifiers::default())),
            199
        );
        assert_eq!(
            planet_taxes(0, 0, rate, Collection::of(&Modifiers::default())),
            0
        );
        // The system's, on the same terms.
        assert_eq!(
            system_taxes(1000, 0, rate, Collection::of(&Modifiers::default())),
            199
        );
    }
}
