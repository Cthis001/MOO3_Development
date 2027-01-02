//! Regional and planetary specials: volcanoes, rare gems, ruins, hostile
//! microbes and the rest, which galaxy creation scatters over the planets
//! (`0x6c8240`, run for each planet by `0x404780`) from `Specials.txt`.
//! See `docs/reverse-engineering/planet-specials.md`.
//!
//! This part places them and keeps them on their regions and planets;
//! what they do comes later.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6c4910: Special slot 7: its modifier tags of one key.
// - 0x6c4a20: Special slot 23: all its modifier tags.
// - 0x6c4b10: Special slot 8: a planet special's effect on its region.
// - 0x6c4d30: Special slot 9: a planet special's Effect each turn.
// - 0x43c9a0: What a planet special does when found, taken or used up.
// - 0x6c5ed0: What a planet special does when found, taken or used up.
// - 0x6c5f00: What a planet special does when found, taken or used up.
// - 0x6c5f60: What a planet special does when found, taken or used up.
// - 0x6c5fe0: What a planet special does when found, taken or used up.
// - 0x6ca8f0: What a planet special does when found, taken or used up.

use std::sync::Arc;

use moo3_core::Fixed;
use moo3_core::GameRng;
use moo3_data::rules::population::PopulationTables;
use moo3_data::rules::specials::planet::{
    PlanetSpecials, RollValue, Rollable, SpecialRow, SpecialTable,
};
use moo3_data::rules::GameRules;

use crate::modifiers::{Combine, Entry, Tag};
use crate::system::{Planet, Region, StarSystem};
use moo3_core::{StableHash, StateHasher};

/// The class ids in the order of the original's table at `0x92d680`.
pub const CLASS_IDS: [&str; 12] = [
    "SpGenerc", "SpTerfrm", "SpPrtDep", "SpDeplet", "SpRuins", "SpCache", "SpEvent", "SpAbnCol",
    "SpSplCol", "SpFLUGen", "SpAntarX", "SpGuardn",
];

/// A row that rolls on another table instead of being a special itself.
pub const JUMP: &str = "SpJumpTb";

/// What kind of special it is, which says what else it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Class {
    Generic,
    Terraform,
    PortDeplete,
    Deplete,
    Ruins,
    Cache,
    Event,
    AbandonedColony,
    SplinterColony,
    FluGenerator,
    AntaranX,
    Guardian,
}

impl Class {
    const ALL: [Class; 12] = [
        Class::Generic,
        Class::Terraform,
        Class::PortDeplete,
        Class::Deplete,
        Class::Ruins,
        Class::Cache,
        Class::Event,
        Class::AbandonedColony,
        Class::SplinterColony,
        Class::FluGenerator,
        Class::AntaranX,
        Class::Guardian,
    ];

    /// The class with this id (`SpGenerc` ...), ignoring the spaces the
    /// saves pad it with; `None` for anything else.
    pub fn from_id(id: &str) -> Option<Class> {
        let id = id.trim();
        CLASS_IDS
            .iter()
            .position(|&c| c == id)
            .map(|i| Class::ALL[i])
    }

    pub fn id(self) -> &'static str {
        CLASS_IDS[Class::ALL.iter().position(|&c| c == self).unwrap_or(0)]
    }
}

/// A modifier with its value rolled, as the original keeps it
/// (`tTagValueOperator`: the tag, the value, the operator's character).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Effect {
    pub tag: Tag,
    pub op: u8,
    pub value: Fixed,
}

/// What a special's class keeps besides the shared fields.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Extra {
    None,
    /// `tSpecTerraformRemove`: what removing it costs (`ElimCost`,
    /// `+0x40`) and whether that takes the military (`MilCost`, `+0x44`
    /// 1) or terraforming (`TerrCost`, 0).
    Terraform {
        elim_cost: i64,
        military: bool,
    },
    /// `tSpecDeplete` and `tSpecPortDeplete`: `Deplete` (`+0x40`); -1
    /// never runs out.
    Deplete(i64),
    /// `tSpecRuin`: `+0x40` (-1 when made) and `Deplete` (`+0x44`).
    Ruins {
        field_40: i64,
        deplete: i64,
    },
    /// `tSpecEvent`: the event effect's index (`effIdx`, `+0x48`; its tag
    /// at `+0x40` comes from the event effect table) and `duration`
    /// (`+0x4c`, 1 unless given).
    Event {
        effect: Option<i64>,
        duration: i64,
    },
    /// `tSpecSplinterColony`: `MaxPop` (`+0x40`, 1 unless given) and a
    /// number in `0..12` (`+0x48`).
    Splinter {
        max_pop: Fixed,
        field_48: i64,
    },
    /// The FLU generator's slave race: `Species` (`+0x40`), `Race`
    /// (`+0x44`) and a value drawn from `MinValue - 1` to 8 (`+0x48`).
    Flu {
        species: i64,
        race: i64,
        value: i64,
    },
    /// `tSpecAntaranX`: the artifact (`+0x40`).
    AntaranX(u8),
    /// `tSpecGuardian`: `+0x40` and the guardian's name.
    Guardian {
        field_40: u8,
        name: String,
    },
}

/// A special on a region or a planet (`tSpecialImp`, `0x6c4490`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Special {
    pub class: Class,
    /// `Unicode` (`+0x8`) and `UnicodeD` (`+0x10`): the string ids of its
    /// name and description, such as `spVolc`.
    pub name: Tag,
    pub description: Tag,
    /// `Guard` (`+0x1c`, 0 when made) and `Durable` (`+0x20`, 50 when
    /// made): the chance in 100 that terraforming leaves it.
    pub guard: i64,
    pub durable: i64,
    /// `Outreach` (`+0x24`): [`outreach::REGION`] unless the row says.
    pub outreach: u8,
    /// `Effect` (`+0x28`) and `DiscoverEffect` (`+0x34`), rolled.
    pub effect: Vec<Effect>,
    pub discover: Vec<Effect>,
    /// `+0x18` and `+0x19`, 0 when made.
    pub flags: [u8; 2],
    pub extra: Extra,
}

/// What a special reaches (`+0x24`).
pub mod outreach {
    pub const REGION: u8 = 0;
    pub const PLANET: u8 = 1;
    pub const SYSTEM: u8 = 2;
    pub const EMPIRE: u8 = 3;
}

/// A string id as the original keeps it (`0x6f0960` with its flag
/// clear): the first 8 characters, padded with zero bytes.
pub fn name_tag(s: &str) -> Tag {
    let mut b = [0u8; 8];
    for (o, c) in b.iter_mut().zip(s.bytes()) {
        *o = c;
    }
    Tag(b)
}

/// Roll a cell's items (`0x418880`, `0x418560`): a range rolls in
/// `[low, high)` and is divided by its scale; without a generator a range
/// is left out, as the original does when it passes none.
pub fn roll(items: &[Rollable], rng: Option<&mut GameRng>) -> Vec<Effect> {
    let mut rng = rng;
    let mut out = Vec::new();
    for m in items {
        let value = match m.value {
            RollValue::Number(v) => v,
            RollValue::Range { low, high, scale } => match rng.as_deref_mut() {
                Some(r) => Fixed::from_int(r.range_i64(low, high)).div_int(scale.max(1)),
                None => continue,
            },
        };
        out.push(Effect {
            tag: Tag::new(&m.tag),
            op: m.op,
            value,
        });
    }
    out
}

/// The rules galaxy creation places specials by, for one specials
/// setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialRules {
    pub tables: PlanetSpecials,
    /// The region chances by climate row, scaled for the setting
    /// (`0x95ff8c`, 3 a row): two specials, one, none.
    pub region_chance: Vec<[i64; 3]>,
    /// The planetary modifier for the setting (`0x95fff0`).
    pub planetary: i64,
    /// The draws: each row's index `SpecChnc` times (`0x95fb98`,
    /// `0x95fba4`).
    pub regional_draw: Vec<usize>,
    pub planetary_draw: Vec<usize>,
    /// `PlanetRings`, for the climate class.
    pub ring_limits: [i64; 8],
}

fn draw_list(t: &SpecialTable) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, r) in t.rows.iter().enumerate() {
        for _ in 0..r.chance.max(0) {
            out.push(i);
        }
    }
    out
}

impl SpecialRules {
    /// For the specials setting (`moo3_data::rules::specials::FEWER`,
    /// `AVERAGE` or `MORE`).
    pub fn new(rules: &GameRules, setting: u8) -> Arc<Self> {
        Self::from_tables(&rules.planet_specials, &rules.population, setting)
    }

    pub fn from_tables(
        tables: &PlanetSpecials,
        population: &PopulationTables,
        setting: u8,
    ) -> Arc<Self> {
        Arc::new(SpecialRules {
            region_chance: tables.region_chance_for(setting),
            planetary: tables.planetary_for(setting),
            regional_draw: draw_list(&tables.regional),
            planetary_draw: draw_list(&tables.planetary),
            ring_limits: population.ring_limits,
            tables: tables.clone(),
        })
    }
}

/// Odds of a planetary special: `rng[1, n)` must come up at most the
/// planetary modifier plus 4, with `n` by how many specials the planet
/// has already (`0x92d740`).
pub const PLANETARY_ODDS: [i64; 4] = [21, 11, 9, 7];

/// Most specials a planet gets as the galaxy is made.
pub const MOST: usize = 2;

/// What making a special needs besides its row.
pub struct Maker<'a> {
    pub rules: &'a SpecialRules,
    /// Whether the galaxy has its Antaran X already (`0x95fff4`): only
    /// one is made.
    pub antaran_x: bool,
    /// The artifacts taken (`0x9e3788`): an Antaran X takes one nobody
    /// has as it is made.
    pub artifacts: crate::antarans::Antarans,
}

impl Maker<'_> {
    fn table(&self, name: &str) -> Option<&SpecialTable> {
        let t = &self.rules.tables;
        if name == t.regional.name {
            Some(&t.regional)
        } else if name == t.planetary.name {
            Some(&t.planetary)
        } else {
            t.jump(name)
        }
    }

    /// `0x6c7c10`: the special a row makes, or `None` when its class is
    /// not one the original knows (`SpRefu`, `SpSenPla`, ...), when it
    /// would be a second Antaran X, or when a jump finds nothing.
    pub fn make(&mut self, table: &SpecialTable, row: usize, rng: &mut GameRng) -> Option<Special> {
        let r = table.rows.get(row)?;
        if r.class.trim() == JUMP {
            return self.jump(r, rng);
        }
        let class = Class::from_id(&r.class)?;
        if class == Class::AntaranX {
            if self.antaran_x {
                return None;
            }
            self.antaran_x = true;
        }
        let mut s = construct(class, &r.params, rng);
        if class == Class::AntaranX {
            // `0x6c5e80`: an artifact nobody has (`0x4648c0`), taken by
            // no one (`0x464d10` with `0xff`); `0xff` when none is left.
            let k = self.artifacts.pick(rng);
            if let Some(k) = k {
                self.artifacts.claimed[k] = true;
            }
            s.extra = Extra::AntaranX(k.map_or(0xff, |k| k as u8));
        }
        s.name = name_tag(&r.unicode);
        s.description = name_tag(&r.unicode_d);
        if let Some(g) = r.guard {
            s.guard = g;
        }
        if let Some(d) = r.durable {
            s.durable = d;
        }
        if let Some(o) = &r.outreach {
            match o.as_str() {
                "Planet" => s.outreach = outreach::PLANET,
                "Region" => s.outreach = outreach::REGION,
                "System" => s.outreach = outreach::SYSTEM,
                "Empire" => s.outreach = outreach::EMPIRE,
                _ => {}
            }
        }
        s.effect.extend(roll(&r.effect, Some(rng)));
        s.discover.extend(roll(&r.discover, Some(rng)));
        Some(s)
    }

    /// `SpJumpTb`: roll `NumDice` dice of `DieSize` plus `JumpMod` and
    /// make the row headed by that number (the first row when none is;
    /// `0x6c7ae0`), or draw a row by `SpecChnc` when there are no dice.
    /// The special keeps the jumping row's `Guard` and `Durable`.
    fn jump(&mut self, r: &SpecialRow, rng: &mut GameRng) -> Option<Special> {
        let table = self.table(&r.jump_table)?.clone();
        let mods = roll(&r.jump_mods, Some(rng));
        let get = |t: &str| {
            mods.iter()
                .rev()
                .find(|m| m.tag == Tag::new(t))
                .map_or(0, |m| m.value.trunc())
        };
        let (dice, size, add) = (get("NumDice"), get("DieSize"), get("JumpMod"));
        let mut roll_total = -1;
        if dice > 0 && size > 0 {
            roll_total = 0;
            for _ in 0..dice {
                roll_total += rng.range_i64(1, size + 1);
            }
            roll_total += add;
        }
        let row = if roll_total < 0 {
            let entries: Vec<(usize, i64)> = table
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| (i, r.chance))
                .collect();
            plain_lottery(&entries, rng)
        } else {
            table
                .rows
                .iter()
                .position(|r| moo3_data::sheet::Cell(&r.name).as_i64() == Some(roll_total))
                .unwrap_or(0)
        };
        let mut s = self.make(&table, row, rng)?;
        if let Some(g) = r.guard {
            s.guard = g;
        }
        if let Some(d) = r.durable {
            s.durable = d;
        }
        Some(s)
    }
}

/// The original's plain weighted list (`0x409140`, `0x4201c0` mode 0,
/// `0x420760`): one roll in `[0, total)`, the entries walked last to
/// first; zero weights are not added, and with nothing to draw it is the
/// first entry, with no roll.
fn plain_lottery(entries: &[(usize, i64)], rng: &mut GameRng) -> usize {
    let list: Vec<(usize, i64)> = entries.iter().copied().filter(|&(_, w)| w > 0).collect();
    let total: i64 = list.iter().map(|&(_, w)| w).sum();
    if total <= 0 {
        return 0;
    }
    let roll = rng.range_i64(0, total);
    let mut acc = 0;
    for &(key, w) in list.iter().rev() {
        acc += w;
        if roll < acc {
            return key;
        }
    }
    0
}

fn number(items: &[Effect], tag: &str) -> Option<Fixed> {
    items
        .iter()
        .rev()
        .find(|m| m.tag == Tag::new(tag))
        .map(|m| m.value)
}

/// The class's constructor (the factories at `0x92d684`), with what it
/// reads from `Params`.
pub(crate) fn construct(class: Class, params: &[Rollable], rng: &mut GameRng) -> Special {
    let mut s = Special {
        class,
        name: Tag([0; 8]),
        description: Tag([0; 8]),
        guard: 0,
        durable: 50,
        outreach: outreach::REGION,
        effect: Vec::new(),
        discover: Vec::new(),
        flags: [0; 2],
        extra: Extra::None,
    };
    let int = |items: &[Effect], tag: &str| number(items, tag).map(|v| v.trunc());
    match class {
        // No `Params`, and no roll.
        Class::Generic | Class::Cache | Class::AntaranX | Class::Guardian => {}
        Class::Terraform => {
            // `0x6c4e90`: in the order given, `MilCost` sets and
            // `TerrCost` clears.
            let p = roll(params, Some(rng));
            let mut military = false;
            for m in &p {
                if m.tag == Tag::new("MilCost") {
                    military = true;
                } else if m.tag == Tag::new("TerrCost") {
                    military = false;
                }
            }
            s.extra = Extra::Terraform {
                elim_cost: int(&p, "ElimCost").unwrap_or(0),
                military,
            };
        }
        Class::PortDeplete | Class::Deplete => {
            let p = roll(params, Some(rng));
            s.extra = Extra::Deplete(int(&p, "Deplete").unwrap_or(0));
        }
        Class::Ruins => {
            let p = roll(params, Some(rng));
            s.extra = Extra::Ruins {
                field_40: -1,
                deplete: int(&p, "Deplete").unwrap_or(0),
            };
        }
        Class::Event => {
            // `0x6c5c00` reads its `Params` with no generator.
            let p = roll(params, None);
            s.extra = Extra::Event {
                effect: int(&p, "effIdx"),
                duration: int(&p, "duration").unwrap_or(1),
            };
        }
        Class::AbandonedColony => {
            // `0x6c51f0`: the chances of a small, middling or large
            // colony and their multipliers; `mAddGold` goes on the
            // discovery list, multiplied by the size rolled in
            // `[1, total]` (under `SmChance` small, then under `SmChance +
            // MdChance` middling, else large).
            let p = roll(params, Some(rng));
            let one = Fixed::ONE;
            let (mut sm, mut md, mut lg) = (0, 0, 0);
            let (mut sm_x, mut md_x, mut lg_x) = (one, one, one);
            for m in &p {
                let t = m.tag;
                if t == Tag::new("SmChance") {
                    sm = m.value.trunc();
                } else if t == Tag::new("MdChance") {
                    md = m.value.trunc();
                } else if t == Tag::new("LgChance") {
                    lg = m.value.trunc();
                } else if t == Tag::new("SmMulti") {
                    sm_x = m.value;
                } else if t == Tag::new("MdMulti") {
                    md_x = m.value;
                } else if t == Tag::new("LgMulti") {
                    lg_x = m.value;
                } else if t == Tag::new("mAddGold") {
                    s.discover.push(*m);
                }
            }
            let u = rng.range_i64(1, lg + sm + md + 1);
            let x = if u < sm {
                sm_x
            } else if u < sm + md {
                md_x
            } else {
                lg_x
            };
            if let Some(first) = s.discover.first_mut() {
                first.value = first.value * x;
            }
        }
        Class::SplinterColony => {
            let p = roll(params, Some(rng));
            s.extra = Extra::Splinter {
                max_pop: number(&p, "MaxPop").unwrap_or(Fixed::ONE),
                field_48: rng.range_i64(0, 12),
            };
        }
        Class::FluGenerator => {
            // `0x6c62e0`: read with no generator; `MinValue` draws a
            // value from `MinValue - 1` to 8, each as likely.
            let p = roll(params, None);
            let mut value = 0;
            if let Some(min) = int(&p, "MinValue") {
                let entries: Vec<(usize, i64)> = (min - 1..9)
                    .filter(|&v| v >= 0)
                    .map(|v| (v as usize, 1))
                    .collect();
                value = plain_lottery(&entries, rng) as i64;
            }
            s.extra = Extra::Flu {
                species: int(&p, "Species").unwrap_or(0),
                race: int(&p, "Race").unwrap_or(0),
                value,
            };
        }
    }
    s
}

/// The climate class specials go by (`0x6ca800` with the point 50, 50):
/// 0 to 7.
pub fn climate_class(rules: &SpecialRules, body: &crate::system::Body) -> u8 {
    let [t, a] = crate::population::climate(body);
    let d = crate::population::distance([50, 50], t, a);
    (0..7)
        .rev()
        .find(|&i| rules.ring_limits[i] < d)
        .map_or(0, |i| i as u8 + 1)
}

/// `0x6c8240`: a planet's specials. Each region rolls `[1, 100]` against
/// its climate row: at most the first chance, two tries; at most the
/// second, one. Then, with fewer than two, a planetary special on
/// `rng[1, n) <= modifier + 4` ([`PLANETARY_ODDS`]). At most [`MOST`]
/// in all.
pub fn place_on(maker: &mut Maker<'_>, planet: &mut Planet, rng: &mut GameRng) {
    let rules = maker.rules;
    let class = climate_class(rules, &planet.body).max(1);
    let chance = rules.region_chance.get(usize::from(class) - 1).copied();
    let mut count = 0;
    for ri in 0..planet.body.regions.len() {
        if count >= MOST {
            break;
        }
        let u = rng.range_i64(1, 101);
        let Some(row) = chance else { continue };
        let tries = if u <= row[0] {
            2
        } else if u <= row[1] {
            1
        } else {
            0
        };
        for _ in 0..tries {
            if count >= MOST {
                break;
            }
            if let Some(s) = regional(maker, rng) {
                planet.body.regions[ri].specials.push(s);
                count += 1;
            }
        }
    }
    if count < MOST {
        let v = rng.range_i64(1, PLANETARY_ODDS[count]);
        if v <= rules.planetary + 4 && !rules.planetary_draw.is_empty() {
            let i = rng.range_i64(0, rules.planetary_draw.len() as i64) as usize;
            let row = rules.planetary_draw[i];
            if let Some(s) = maker.make(&rules.tables.planetary, row, rng) {
                planet.specials.push(s);
            }
        }
    }
}

/// `0x6c8460`: a regional special, drawn evenly from the weighted list.
fn regional(maker: &mut Maker<'_>, rng: &mut GameRng) -> Option<Special> {
    let rules = maker.rules;
    if rules.regional_draw.is_empty() {
        return None;
    }
    let i = rng.range_i64(0, rules.regional_draw.len() as i64) as usize;
    let row = rules.regional_draw[i];
    maker.make(&rules.tables.regional, row, rng)
}

/// Every planet's specials, system by system (`0x404780`). An Antaran X
/// takes its artifact from `artifacts`.
pub fn place(
    rules: &SpecialRules,
    systems: &mut [Option<StarSystem>],
    artifacts: &mut crate::antarans::Antarans,
    rng: &mut GameRng,
) {
    let mut maker = Maker {
        rules,
        antaran_x: false,
        artifacts: std::mem::take(artifacts),
    };
    for s in systems.iter_mut().flatten() {
        for p in &mut s.planets {
            place_on(&mut maker, p, rng);
        }
    }
    *artifacts = maker.artifacts;
}

/// The artifact of the first Antaran X among `specials` (region slot
/// `+0x130`).
pub(crate) fn antaran_x(specials: &[Special]) -> Option<u8> {
    specials.iter().find_map(|s| match s.extra {
        Extra::AntaranX(k) => Some(k),
        _ => None,
    })
}

/// An effect as a modifier entry; a comparison (`<`, `>`) is none.
pub fn entry(e: &Effect) -> Option<Entry> {
    let op = match e.op {
        b'+' => Combine::Add,
        b'-' => Combine::Sub,
        b'*' => Combine::Mul,
        b'/' => Combine::Div,
        b'=' => Combine::Set,
        _ => return None,
    };
    Some(Entry {
        tag: e.tag,
        op,
        value: e.value,
    })
}

fn entries<'a>(specials: impl Iterator<Item = &'a Special>) -> Vec<Entry> {
    specials
        .flat_map(|s| s.effect.iter().filter_map(entry))
        .collect()
}

/// What a planet's specials put on its own list each turn (planet slot
/// `0x5cc`, `0x699f10`, run by the system's slot 67): its own specials'
/// effects (slot 9: all but those that reach the empire), then each
/// region's specials that reach the planet (slot 8 from region slot 87).
/// Whether they have been found does not matter. Ruins put nothing here
/// (their slots 8 and 9 are their own: see [`ruin_effects`]).
pub fn planet_effects(planet: &Planet) -> Vec<Entry> {
    let own = planet
        .specials
        .iter()
        .filter(|s| s.class != Class::Ruins && s.outreach != outreach::EMPIRE);
    let regions = planet
        .body
        .regions
        .iter()
        .flat_map(|r| &r.specials)
        .filter(|s| s.class != Class::Ruins && s.outreach == outreach::PLANET);
    let mut out = entries(own);
    out.extend(entries(regions));
    out
}

/// How many times a planet's specials count where its lists are read:
/// twice on a planet nobody owns. The lists are filled twice a turn
/// (`0x4ac140`, from the step after the orders, `0x4ac530`, and from the
/// ageing step, `0x4ac190`), and only an empire empties its own planets'
/// lists in between (empire slot 49). In the saves, natives under a
/// special that slows growth grow by its multiplier squared, turn after
/// turn.
///
/// `owned` says whether the lists were built for a planet with an owner, `once`
/// whether the game is one of version 1.3, where they always count once
/// ([`crate::RaceRules::specials_once`]).
pub fn copies(owned: bool, once: bool) -> usize {
    if owned || once {
        1
    } else {
        2
    }
}

/// What a region's specials put on the region's own list (region slot
/// 87, `0x6bff60`, first; slot 8 with `Outreach` Region or System, or
/// anything but Planet and Empire).
pub fn region_effects(region: &Region) -> Vec<Entry> {
    entries(region.specials.iter().filter(|s| {
        s.class != Class::Ruins && s.outreach != outreach::PLANET && s.outreach != outreach::EMPIRE
    }))
}

/// What ruins give each turn (`tSpecRuin` slot 8, `0x6c5620`, from region
/// slot 87 as the galaxy's modifier lists are rebuilt, `0x4ac140`): a
/// found ruin's effects go on the own list of the empire that found it
/// (`+0x40`), in galaxy order. Ruins on a planet itself give nothing
/// (slot 9 is empty).
pub fn ruin_effects(systems: &[Option<StarSystem>]) -> Vec<(moo3_core::EmpireId, Entry)> {
    let mut out = Vec::new();
    let specials = systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .flat_map(|p| &p.body.regions)
        .flat_map(|r| &r.specials);
    for s in specials {
        let Extra::Ruins { field_40, .. } = s.extra else {
            continue;
        };
        // `0x6b4230` takes the finder as a byte: none past 32 empires.
        let Ok(finder) = u8::try_from(field_40) else {
            continue;
        };
        if s.flags[0] != 0 && finder <= 0x20 {
            let id = moo3_core::EmpireId(u32::from(finder));
            out.extend(s.effect.iter().filter_map(entry).map(|e| (id, e)));
        }
    }
    out
}

/// Count down a special that runs out (slot 17, from region slot 79,
/// `0x6bd490`, in each star's end-of-turn step): a found mine or cache
/// (`tSpecDeplete`, `0x6c5060`) or a ruin (`0x6c55e0`, its `+0x44`), or a
/// spaceport special (`tSpecPortDeplete`, `0x6c5170`) while the region's
/// spaceport slot holds a spaceport, found or not. At 0 it is marked
/// removed; mines and spaceports also lose their names (and the planet
/// its two name fields, which the port does not keep).
fn count_down(s: &mut Special, region_has_spaceport: bool) {
    let found = s.flags[0] != 0;
    let (counter, unname) = match &mut s.extra {
        Extra::Deplete(n) if s.class == Class::PortDeplete && region_has_spaceport => (n, true),
        Extra::Deplete(n) if s.class == Class::Deplete && found => (n, true),
        Extra::Ruins { deplete, .. } if found => (deplete, false),
        _ => return,
    };
    if *counter <= 0 {
        return;
    }
    *counter -= 1;
    if *counter == 0 {
        s.flags[1] = 1;
        if unname {
            s.name = Tag([0; 8]);
            s.description = Tag([0; 8]);
        }
    }
}

/// The specials' end-of-turn step (planet slot 358, `0x699150`, from each
/// star's slot 62 before its planets' ownership checks): every region's
/// specials count down ([`count_down`]). (Each planet special's slot 16
/// comes first; only the Guardian has one.)
pub fn end_of_turn(systems: &mut [Option<StarSystem>]) {
    let regions = systems
        .iter_mut()
        .flatten()
        .flat_map(|s| s.planets.iter_mut())
        .flat_map(|p| p.body.regions.iter_mut());
    for r in regions {
        let spaceport = r.areas.0[2] == Some(crate::economy::AreaKind::Spaceport);
        for s in &mut r.specials {
            count_down(s, spaceport);
        }
    }
}

/// Find a planet's specials (planet slot 352, `0x697fd0`): its own
/// (special slot 3), then each region's two (region slot 77, `0x6bca50`,
/// special slot 2). A special is found once, by whoever comes first
/// (`+0x18`); what each newly found one gives (`DiscoverEffect`) is
/// returned in that order. The finder is told first
/// ([`Found::Discovered`]: `SpecialDiscovered` with the planet and the
/// special's name, before an event special loses it).
///
/// Ruins differ (`tSpecRuin`): on a planet itself they are never found
/// (slot 3 is empty), and in a region they remember who found them
/// (`+0x40`, slot 2 `0x6c55b0`). An event special (`tSpecEvent`, slots 2
/// and 3, `0x6c5cf0`, `0x6c5d60`) also starts its event for the finder
/// (`0x6c5dd0`) and loses its name (and the planet its two name fields).
/// A splinter colony (`tSpecSplinterColony`, slot 3 `0x6c57e0`) settles
/// when it is paid out ([`splinter`]).
pub fn discover(
    planet: &mut Planet,
    empire: moo3_core::EmpireId,
    star: moo3_core::StarId,
) -> Vec<Found> {
    let mut out = Vec::new();
    let orbit = planet.orbit;
    for (i, s) in planet.specials.iter().enumerate() {
        if s.flags[0] == 0 && matches!(s.extra, Extra::Splinter { .. }) {
            out.push(Found::Splinter {
                at: (star, orbit),
                index: i,
            });
        }
    }
    let find = |s: &mut Special, out: &mut Vec<Found>| {
        s.flags[0] = 1;
        if !matches!(s.extra, Extra::Splinter { .. }) {
            out.push(Found::Discovered {
                at: (star, orbit),
                name: s.name,
            });
        }
        out.extend(s.discover.iter().copied().map(Found::Reward));
        match &mut s.extra {
            Extra::Ruins { field_40, .. } => *field_40 = i64::from(empire.0 as u8),
            Extra::AntaranX(k) => out.push(Found::Artifact(*k)),
            Extra::Event { effect, duration } => {
                out.push(Found::Event {
                    effect: *effect,
                    duration: *duration,
                });
                s.name = Tag([0; 8]);
                s.description = Tag([0; 8]);
            }
            _ => {}
        }
    };
    for s in planet.specials.iter_mut() {
        if s.class != Class::Ruins && s.flags[0] == 0 {
            find(s, &mut out);
        }
    }
    let regions = planet
        .body
        .regions
        .iter_mut()
        .flat_map(|r| r.specials.iter_mut());
    for s in regions {
        if s.flags[0] == 0 {
            find(s, &mut out);
        }
    }
    out
}

/// What finding a special gives its finder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Found {
    /// A special found: its planet and name, for the finder's report
    /// (`SpecialDiscovered`; a splinter colony reports when it settles).
    Discovered {
        at: (moo3_core::StarId, u8),
        name: Tag,
    },
    /// A `DiscoverEffect` item ([`reward`]).
    Reward(Effect),
    /// An event special's event: its `EffectTable` row (`effIdx`, none
    /// when the row gives none) and how long it lasts.
    Event { effect: Option<i64>, duration: i64 },
    /// An Antaran X's artifact (`0xff` for none).
    Artifact(u8),
    /// A splinter colony: the planet and its place in the planet's list.
    Splinter {
        at: (moo3_core::StarId, u8),
        index: usize,
    },
}

/// The species the natives of a splinter colony may be (`0x6c57e0` tries
/// 8 to 18: Metashifters to Gnolam in the shipped tables).
const NATIVES: std::ops::Range<i64> = 8..19;

/// Whether `people` are natives: race 0 of one of the species a splinter
/// colony may turn out to be. No empire's people are (the saves give
/// each empire's own a race number of its own, above the table's rows).
pub fn native(people: crate::system::People) -> bool {
    people.race == 0 && NATIVES.contains(&i64::from(people.species))
}

/// What finding a splinter colony does (`0x6c57e0`), with `finder`'s
/// climate class here (7 when it has no race). From region `field_48`
/// modulo the regions (the original divides by 0 on a planet with none;
/// the port does nothing):
///
/// * when some native species (8 to 18, the first best) has a class
///   below 4 and below the finder's, its people settle half the regions,
///   rounded up, from that one on, with `MaxPop × 2 / regions` each, and
///   the special becomes `spMagnt`. Each of those regions becomes the
///   natives' (region slot `0x58`: the species, race 0) with that many
///   people (slot `0x30`), whoever lived there before;
/// * else, when the finder's class is below 4, its people settle that
///   region with `MaxPop` (region slot `0x38`: its owner, race and people
///   added), which makes a planet nobody owns its colony at the next
///   ownership check ([`crate::migration::claimant`]); `MaxPop` becomes 0.
///   Another empire's planet is left alone (the original would mix the two
///   races; the port keeps one per planet). By `at_once`
///   ([`crate::PastRules::splinters_join_at_once`]) the planet is the
///   finder's from here on;
/// * else the special loses its name.
///
/// The finder is told of the natives (`SPLINCOL`, the species and the
/// planet) or of its own settlers (`SpecialDiscovered`), and of nothing
/// when the special lost its name.
pub fn splinter(
    planet: &mut Planet,
    index: usize,
    (finder, own): (moo3_core::EmpireId, Option<crate::system::People>),
    finder_class: u8,
    class_of: &dyn Fn(i64) -> u8,
    at_once: bool,
) -> Settled {
    let n = planet.body.regions.len();
    if n == 0 {
        return Settled::Nothing;
    }
    let Some(Special {
        extra: Extra::Splinter { max_pop, field_48 },
        ..
    }) = planet.specials.get(index)
    else {
        return Settled::Nothing;
    };
    let (mut max_pop, field_48) = (*max_pop, *field_48);
    let start = (field_48 as u32 % n as u32) as usize;
    let mut best = (7u8, 0x15);
    for species in NATIVES {
        let c = class_of(species);
        if c < best.0 {
            best = (c, species);
        }
    }
    let settled;
    let (name, description) = if best.0 < 4 && best.0 < finder_class {
        let count = (n as i64 + 1) / 2;
        max_pop = (max_pop * Fixed::from_int(2)).div_int(count);
        let natives = crate::system::People {
            species: best.1 as u8,
            race: 0,
        };
        for i in 0..count as usize {
            let r = &mut planet.body.regions[(start + i) % n];
            // Fewer than the least a region keeps are no one (`0x6be030`).
            if max_pop < crate::colonize::min_population() {
                r.population = Fixed::ZERO;
                r.people = None;
            } else {
                r.population = max_pop;
                r.people = Some(natives);
            }
        }
        settled = Settled::Natives(best.1);
        (Tag::new("spMagnt"), Tag::new("spMagntD"))
    } else if finder_class < 4 {
        if planet.owner.is_none() && !at_once {
            if let Some(r) = planet.body.regions.get_mut(start) {
                r.people = own;
                r.holder = Some(finder);
                crate::migration::add(r, true, max_pop);
            }
        } else if planet.owner.is_none() || planet.owner == Some(finder) {
            if planet.owner.is_none() {
                planet.keep_target_of(finder);
            }
            planet.owner = Some(finder);
            if let Some(r) = planet.body.regions.get_mut(start) {
                r.people = None;
                r.population += max_pop;
                if r.population < crate::colonize::min_population() {
                    r.population = Fixed::ZERO;
                }
            }
        }
        max_pop = Fixed::ZERO;
        let s = &planet.specials[index];
        settled = Settled::Finder(s.name);
        (s.name, s.description)
    } else {
        settled = Settled::Nothing;
        (Tag([0; 8]), Tag([0; 8]))
    };
    let s = &mut planet.specials[index];
    s.name = name;
    s.description = description;
    s.extra = Extra::Splinter { max_pop, field_48 };
    settled
}

/// Who a splinter colony turned out to be ([`splinter`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// Natives of this species.
    Natives(i64),
    /// The finder's own people; the special keeps this name.
    Finder(Tag),
    /// No one.
    Nothing,
}

/// Give `empire` what a found special gives (special slot 24,
/// `0x6c4530`): `mAddGold+=` goes straight into the treasury, truncated
/// (empire slot 276, `0x6338a0`; another operator does nothing), and
/// anything else onto the empire's own list until aging starts.
pub fn reward(empire: &mut crate::empire::Empire, effect: Effect) {
    if effect.tag == Tag::new("mAddGold") {
        if effect.op == b'+' {
            empire.treasury += effect.value.trunc();
        }
        return;
    }
    empire.own_effects.extend(entry(&effect));
}

/// What removing a special costs (slot 18: `ElimCost`, `+0x40`, for a
/// terraform special; -1, nothing to pay, for the rest).
fn elim_cost(s: &Special) -> i64 {
    match s.extra {
        Extra::Terraform { elim_cost, .. } => elim_cost,
        _ => -1,
    }
}

/// Mark a special removed (`+0x19`; `+0x18` is cleared too). It stays on
/// its planet, still working, until the next [`elimination_cost`].
fn remove(s: &mut Special) {
    s.flags = [0, 1];
}

/// A planet's specials in the original's order: each region's two, then
/// the planet's own.
fn all_mut(planet: &mut Planet) -> impl Iterator<Item = &mut Special> {
    let Planet { body, specials, .. } = planet;
    body.regions
        .iter_mut()
        .flat_map(|r| r.specials.iter_mut())
        .chain(specials.iter_mut())
}

/// What clearing a planet's terraform specials costs this turn (planet
/// slot 374, `0x6acb50`): their `ElimCost`s, military and terraforming
/// alike (slot 327, `0x6acbd0`, which first drops the removed ones), at
/// most a twentieth of the planet's income (slot 34; compared unsigned,
/// so a negative income caps nothing).
pub fn elimination_cost(planet: &mut Planet) -> i64 {
    for r in &mut planet.body.regions {
        r.specials.retain(|s| s.flags[1] == 0);
    }
    planet.specials.retain(|s| s.flags[1] == 0);
    let mut sum = 0i64;
    for s in all_mut(planet) {
        if let Extra::Terraform { elim_cost, .. } = s.extra {
            sum = sum.wrapping_add(elim_cost);
        }
    }
    if sum == 0 {
        return 0;
    }
    let cap = (planet.budget.income + planet.budget.granted) / 20;
    if (cap as u32) <= (sum as u32) {
        cap
    } else {
        sum
    }
}

/// Pay `money` toward clearing a planet's specials (planet slot 328,
/// `0x6acd70`): those that cost something, lowest `Guard` first (a stable
/// sort; ties keep the regions-then-planet order). Each is paid in full
/// and removed (slot 19, `0x6c4f80`) while the money lasts; the last is
/// paid what is left. (The original also clears the special's name from
/// two planet fields, `0x693ee0`, which the port does not keep.)
pub fn pay_elimination(planet: &mut Planet, mut money: i64) {
    if money == 0 {
        return;
    }
    let mut costly: Vec<&mut Special> = all_mut(planet).filter(|s| elim_cost(s) > 0).collect();
    costly.sort_by_key(|s| s.guard);
    for s in costly {
        if money == 0 {
            break;
        }
        let Extra::Terraform { elim_cost, .. } = &mut s.extra else {
            continue;
        };
        let pay = (*elim_cost).min(money);
        *elim_cost -= pay;
        money -= pay;
        if *elim_cost < 1 {
            remove(s);
        }
    }
}

/// Terraforming changed the planet's climate class (planet slot 329,
/// `0x6acf40`): each special stays only if `rng[1, 101)` is at most its
/// `Durable` (slot 22, `0x6c4e50`); those that do not, and those already
/// removed, are dropped.
pub fn terraform_survival(planet: &mut Planet, rng: &mut GameRng) {
    let keep =
        |s: &Special, rng: &mut GameRng| rng.range_i64(1, 101) <= s.durable && s.flags[1] == 0;
    for r in &mut planet.body.regions {
        r.specials.retain(|s| keep(s, rng));
    }
    planet.specials.retain(|s| keep(s, rng));
}

/// [`reward`] each empire for what it found, emptying `found`.
/// Events start as their specials are found
/// ([`crate::events::from_special`], with the `EffectTable` rows), and
/// splinter colonies settle ([`splinter`]). An Antaran X's artifact goes
/// to its finder (`0x6c5f30`: `0x464d10`, which opens the artifact's
/// technology, then the Antaran win check, which the port makes each
/// turn). Returns the finders' reports.
#[allow(clippy::too_many_arguments)]
pub fn pay(
    found: &mut Vec<(moo3_core::EmpireId, Found)>,
    empires: &mut [crate::empire::Empire],
    events: &mut crate::events::Events,
    artifacts: &mut crate::antarans::Antarans,
    table: &[moo3_data::rules::specials::planet::EffectRow],
    systems: &mut [Option<StarSystem>],
    races: Option<&crate::homeworld::RaceRules>,
    splinters_at_once: bool,
    rng: &mut GameRng,
) -> Vec<crate::reports::Report> {
    use crate::reports::{kind, Report, Value};
    let planet = |at: (moo3_core::StarId, u8)| Value::Planet {
        star: at.0,
        orbit: at.1,
    };
    let mut reports = Vec::new();
    for (id, f) in found.drain(..) {
        match f {
            Found::Discovered { at, name } => reports.push(
                Report::new(id, kind::SPECIAL_DISCOVERED)
                    .value1(planet(at))
                    .value2(Value::String(name)),
            ),
            Found::Reward(effect) => {
                if let Some(e) = empires.iter_mut().find(|e| e.id == id) {
                    reward(e, effect);
                }
            }
            Found::Event { effect, duration } => {
                let row = effect
                    .and_then(|i| usize::try_from(i).ok())
                    .and_then(|i| table.get(i));
                if let Some(row) = row {
                    crate::events::from_special(events, row, duration, id, rng);
                }
            }
            Found::Artifact(k) => {
                let k = usize::from(k);
                if k < crate::antarans::ARTIFACTS && artifacts.claim(id, k) {
                    let Some(races) = races else { continue };
                    let research = &races.research;
                    let app = crate::antarans::tech_id(k);
                    let app = research.applications.iter().position(|a| a.id == app);
                    if let (Some(app), Some(e)) = (app, empires.iter_mut().find(|e| e.id == id)) {
                        let leader = e.jobs.research_ability();
                        let told = crate::projects::make_available(
                            research,
                            &mut e.tech,
                            app,
                            leader,
                            rng,
                        );
                        reports.extend(told.and_then(|t| t.report(research, id, app)));
                    }
                }
            }
            Found::Splinter { at, index } => {
                let Some(races) = races else { continue };
                let race = empires.iter().find(|e| e.id == id).map(|e| e.race);
                let Some(planet) = systems
                    .get_mut(at.0 .0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == at.1))
                else {
                    continue;
                };
                let tables = &races.population;
                let race = race.and_then(|r| races.race_for(id, r));
                let own = race.as_ref().map(crate::migration::people_of);
                let finder_class = race.map_or(7, |r| {
                    crate::population::climate_class(tables, &planet.body, r.habitability)
                });
                let unowned = planet.owner.is_none();
                let body = planet.body.clone();
                let class_of = |species: i64| {
                    races
                        .habitability
                        .iter()
                        .find(|h| h.species == species)
                        .map_or(7, |h| crate::population::climate_class(tables, &body, h))
                };
                let settled = splinter(
                    planet,
                    index,
                    (id, own),
                    finder_class,
                    &class_of,
                    splinters_at_once,
                );
                if unowned && planet.owner == Some(id) {
                    crate::migration::rename(&mut planet.body.regions, None, own);
                }
                match settled {
                    Settled::Natives(species) => reports.push(
                        Report::new(id, kind::SPLINTER_COLONY)
                            .value1(Value::Species(species))
                            .value2(Value::Planet {
                                star: at.0,
                                orbit: at.1,
                            }),
                    ),
                    Settled::Finder(name) => reports.push(
                        Report::new(id, kind::SPECIAL_DISCOVERED)
                            .value1(Value::Planet {
                                star: at.0,
                                orbit: at.1,
                            })
                            .value2(Value::String(name)),
                    ),
                    Settled::Nothing => {}
                }
            }
        }
    }
    reports
}

impl StableHash for Effect {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.bytes(&self.tag.0);
        h.u8(self.op);
        h.value(&self.value);
    }
}

impl StableHash for Special {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.str(self.class.id());
        h.bytes(&self.name.0);
        h.bytes(&self.description.0);
        h.i64(self.guard);
        h.i64(self.durable);
        h.u8(self.outreach);
        h.value(&self.effect);
        h.value(&self.discover);
        h.u8(self.flags[0]);
        h.u8(self.flags[1]);
        match &self.extra {
            Extra::None => h.u8(0),
            Extra::Terraform {
                elim_cost,
                military,
            } => {
                h.u8(1);
                h.i64(*elim_cost);
                h.bool(*military);
            }
            Extra::Deplete(n) => {
                h.u8(2);
                h.i64(*n);
            }
            Extra::Ruins { field_40, deplete } => {
                h.u8(3);
                h.i64(*field_40);
                h.i64(*deplete);
            }
            Extra::Event { effect, duration } => {
                h.u8(4);
                h.i64(effect.unwrap_or(-1));
                h.i64(*duration);
            }
            Extra::Splinter { max_pop, field_48 } => {
                h.u8(5);
                h.value(max_pop);
                h.i64(*field_48);
            }
            Extra::Flu {
                species,
                race,
                value,
            } => {
                h.u8(6);
                h.i64(*species);
                h.i64(*race);
                h.i64(*value);
            }
            Extra::AntaranX(k) => {
                h.u8(7);
                h.u8(*k);
            }
            Extra::Guardian { field_40, name } => {
                h.u8(8);
                h.u8(*field_40);
                h.str(name);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;
    use crate::economy::Areas;
    use crate::system::{Body, Region};
    use moo3_data::rules::specials::planet::rollables;

    fn row(name: &str, class: &str, chance: i64) -> SpecialRow {
        SpecialRow {
            name: name.to_owned(),
            unicode: format!("sp{name}"),
            unicode_d: format!("sp{name}D"),
            class: class.to_owned(),
            chance,
            guard: Some(1),
            durable: Some(100),
            jump_table: String::new(),
            jump_mods: Vec::new(),
            discover: Vec::new(),
            effect: Vec::new(),
            params: Vec::new(),
            outreach: Some("Planet".to_owned()),
        }
    }

    fn table(name: &str, rows: Vec<SpecialRow>) -> SpecialTable {
        SpecialTable {
            name: name.to_owned(),
            rows,
        }
    }

    fn rules(
        regional: Vec<SpecialRow>,
        planetary: Vec<SpecialRow>,
        chance: [i64; 3],
    ) -> SpecialRules {
        let tables = PlanetSpecials {
            regional: table("Regional Specials", regional),
            planetary: table("Planetary Specials", planetary),
            jumps: vec![table(
                "Dice",
                vec![
                    SpecialRow {
                        guard: None,
                        durable: None,
                        outreach: None,
                        ..row("2", "SpGenerc", 1)
                    },
                    SpecialRow {
                        guard: None,
                        durable: None,
                        outreach: None,
                        ..row("3", "SpGenerc", 1)
                    },
                ],
            )],
            ..PlanetSpecials::default()
        };
        SpecialRules {
            regional_draw: draw_list(&tables.regional),
            planetary_draw: draw_list(&tables.planetary),
            tables,
            region_chance: vec![chance; 7],
            planetary: 0,
            ring_limits: [100, 400, 900, 1600, 2500, 3600, 4900, 6400],
        }
    }

    pub(crate) fn planet(regions: usize) -> Planet {
        let region = Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::ZERO,
            people: None,
            areas: Areas::default(),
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
        Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit: 1,
            variant: 0,
            body: Body {
                size: regions as u8,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 50,
                look: None,
                terraformed: None,
                destroyed: false,
                regions: vec![region; regions],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            moon_slots: Vec::new(),
            owner: None,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
            viceroy_off: false,
            repeat: false,
        }
    }

    #[test]
    fn a_row_is_drawn_as_often_as_its_chance_says() {
        let r = rules(
            vec![
                row("A", "SpGenerc", 2),
                row("B", "SpGenerc", 0),
                row("C", "SpGenerc", 1),
            ],
            Vec::new(),
            [0, 0, 100],
        );
        assert_eq!(r.regional_draw, vec![0, 0, 2]);
    }

    #[test]
    fn a_planet_gets_at_most_two_specials() {
        // Every region rolls a special: the first two regions get them.
        let r = rules(
            vec![row("Volc", "SpGenerc", 1)],
            vec![row("Orb", "SpGenerc", 1)],
            [0, 100, 0],
        );
        let mut p = planet(5);
        place_on(
            &mut Maker {
                rules: &r,
                antaran_x: false,
                artifacts: Default::default(),
            },
            &mut p,
            &mut GameRng::new(4),
        );
        let counts: Vec<usize> = p.body.regions.iter().map(|r| r.specials.len()).collect();
        assert_eq!(counts, vec![1, 1, 0, 0, 0]);
        assert!(p.specials.is_empty());
        let s = &p.body.regions[0].specials[0];
        assert_eq!((s.name, s.guard, s.durable), (name_tag("spVolc"), 1, 100));
        assert_eq!(s.outreach, outreach::PLANET);
        // Two tries a region when the first chance is met.
        let r = rules(vec![row("Volc", "SpGenerc", 1)], Vec::new(), [100, 100, 0]);
        let mut p = planet(5);
        place_on(
            &mut Maker {
                rules: &r,
                antaran_x: false,
                artifacts: Default::default(),
            },
            &mut p,
            &mut GameRng::new(4),
        );
        assert_eq!(p.body.regions[0].specials.len(), 2);
    }

    #[test]
    fn a_planetary_special_comes_with_the_planetary_odds() {
        let mut r = rules(Vec::new(), vec![row("Orb", "SpGenerc", 1)], [0, 0, 100]);
        // Never: the roll is at least 1.
        r.planetary = -4;
        let mut p = planet(3);
        place_on(
            &mut Maker {
                rules: &r,
                antaran_x: false,
                artifacts: Default::default(),
            },
            &mut p,
            &mut GameRng::new(4),
        );
        assert!(p.specials.is_empty());
        // Always: every roll under 21 is at most 20 + 4.
        r.planetary = 20;
        place_on(
            &mut Maker {
                rules: &r,
                antaran_x: false,
                artifacts: Default::default(),
            },
            &mut p,
            &mut GameRng::new(4),
        );
        assert_eq!(p.specials.len(), 1);
    }

    #[test]
    fn unknown_classes_and_a_second_antaran_x_make_nothing() {
        let r = rules(Vec::new(), Vec::new(), [0, 0, 100]);
        let t = table("T", vec![row("Refu", "SpRefu", 1), row("X", "SpAntarX", 0)]);
        let mut m = Maker {
            rules: &r,
            antaran_x: false,
            artifacts: Default::default(),
        };
        let mut rng = GameRng::new(1);
        assert!(m.make(&t, 0, &mut rng).is_none());
        let x = m.make(&t, 1, &mut rng).unwrap();
        assert_eq!(x.class, Class::AntaranX);
        assert!(m.make(&t, 1, &mut rng).is_none());
        // It holds an artifact nobody else has.
        let Extra::AntaranX(k) = x.extra else {
            panic!("{x:?}")
        };
        assert!(m.artifacts.claimed[usize::from(k)]);
        assert_eq!(m.artifacts.claimed.iter().filter(|c| **c).count(), 1);
        // Its finder takes it.
        let mut p = planet(1);
        p.specials.push(x);
        let finder = moo3_core::EmpireId(2);
        let mut found: Vec<_> = discover(&mut p, finder, moo3_core::StarId(0))
            .into_iter()
            .map(|f| (finder, f))
            .collect();
        assert_eq!(found[1..], [(finder, Found::Artifact(k))]);
        pay(
            &mut found,
            &mut [],
            &mut crate::events::Events::default(),
            &mut m.artifacts,
            &[],
            &mut [],
            None,
            false,
            &mut rng,
        );
        assert_eq!(m.artifacts.holders[usize::from(k)], vec![finder]);
    }

    #[test]
    fn a_jump_rolls_dice_for_its_row() {
        let r = rules(Vec::new(), Vec::new(), [0, 0, 100]);
        let jump = |mods: &str| SpecialRow {
            jump_table: "Dice".to_owned(),
            jump_mods: rollables(mods),
            guard: Some(7),
            durable: Some(30),
            ..row("Cache", JUMP, 1)
        };
        let t = table("T", vec![jump("NumDice=1, DieSize=1, JumpMod=2")]);
        let mut m = Maker {
            rules: &r,
            antaran_x: false,
            artifacts: Default::default(),
        };
        let s = m.make(&t, 0, &mut GameRng::new(1)).unwrap();
        // 1d1 + 2 is 3; the row keeps its own name but the jumping row's
        // guard and durability, and reaches its region.
        assert_eq!(s.name, name_tag("sp3"));
        assert_eq!((s.guard, s.durable, s.outreach), (7, 30, outreach::REGION));
        // No row 9: the first row.
        let t = table("T", vec![jump("NumDice=1, DieSize=1, JumpMod=8")]);
        assert_eq!(
            m.make(&t, 0, &mut GameRng::new(1)).unwrap().name,
            name_tag("sp2")
        );
    }

    #[test]
    fn classes_read_their_params() {
        let r = rules(Vec::new(), Vec::new(), [0, 0, 100]);
        let with = |class: &str, params: &str| SpecialRow {
            params: rollables(params),
            ..row("P", class, 1)
        };
        let t = table(
            "T",
            vec![
                with("SpTerfrm", "ElimCost=(400:401), MilCost=1"),
                with("SpDeplet", "Deplete=-1"),
                with("SpEvent", "\"duration=3, effIdx=(1:5)\""),
                with(
                    "SpAbnCol",
                    "SmChance=0, MdChance=0, LgChance=1, LgMulti=4.0, mAddGold+=(100:101)",
                ),
                with("SpFLUGen", "Species=2, Race=1, MinValue=9"),
            ],
        );
        let mut m = Maker {
            rules: &r,
            antaran_x: false,
            artifacts: Default::default(),
        };
        let mut rng = GameRng::new(1);
        let mut make = |i| m.make(&t, i, &mut rng).unwrap();
        assert_eq!(
            make(0).extra,
            Extra::Terraform {
                elim_cost: 400,
                military: true
            }
        );
        assert_eq!(make(1).extra, Extra::Deplete(-1));
        // An event reads its params with no generator: the range is left
        // out.
        assert_eq!(
            make(2).extra,
            Extra::Event {
                effect: None,
                duration: 3
            }
        );
        // The large colony: its gold times 4.
        let a = make(3);
        assert_eq!(a.discover.len(), 1);
        assert_eq!(a.discover[0].value, Fixed::from_int(400));
        assert_eq!(
            make(4).extra,
            Extra::Flu {
                species: 2,
                race: 1,
                value: 8
            }
        );
    }

    #[test]
    fn effects_go_where_the_special_reaches() {
        let r = rules(Vec::new(), Vec::new(), [0, 0, 100]);
        let with = |name: &str, reach: &str, effect: &str| SpecialRow {
            effect: rollables(effect),
            outreach: Some(reach.to_owned()),
            ..row(name, "SpGenerc", 1)
        };
        let t = table(
            "T",
            vec![
                with("A", "Planet", "MineEff*=0.5"),
                with("B", "Region", "SPortEff*=3, Bad<2"),
                with("C", "Empire", "GovEff*=0.5"),
            ],
        );
        let mut m = Maker {
            rules: &r,
            antaran_x: false,
            artifacts: Default::default(),
        };
        let mut rng = GameRng::new(1);
        let mut p = planet(2);
        for i in 0..3 {
            let s = m.make(&t, i, &mut rng).unwrap();
            p.body.regions[1].specials.push(s);
        }
        p.specials.push(m.make(&t, 1, &mut rng).unwrap());
        let tags = |v: Vec<Entry>| v.iter().map(|e| e.tag).collect::<Vec<_>>();
        // The planet's own special first, whatever it reaches, then the
        // regions' that reach the planet; the empire's are left out.
        assert_eq!(
            tags(planet_effects(&p)),
            vec![Tag::new("SPortEff"), Tag::new("MineEff")]
        );
        // A comparison is not a modifier.
        assert_eq!(
            tags(region_effects(&p.body.regions[1])),
            vec![Tag::new("SPortEff")]
        );
        assert!(region_effects(&p.body.regions[0]).is_empty());
        let e = planet_effects(&p)[1];
        assert_eq!((e.op, e.value), (Combine::Mul, Fixed::ONE.div_int(2)));
    }

    #[test]
    fn a_special_is_found_once_and_pays_its_finder() {
        let found = |discover: &str| Special {
            discover: rollables(discover)
                .iter()
                .filter_map(|r| match r.value {
                    RollValue::Number(value) => Some(Effect {
                        tag: Tag::new(&r.tag),
                        op: r.op,
                        value,
                    }),
                    RollValue::Range { .. } => None,
                })
                .collect(),
            ..construct(Class::Generic, &[], &mut GameRng::new(1))
        };
        let mut p = planet(2);
        p.specials.push(found("mAddGold+=40.75"));
        p.body.regions[1]
            .specials
            .push(found("AddReseE+=30, mAddGold*=2"));
        let mut fog = crate::fog::Fog::default();
        let (a, b) = (moo3_core::EmpireId(0), moo3_core::EmpireId(1));
        // Exploring finds them: the planet's first, then the regions',
        // each told before it pays.
        let first = crate::fog::raise(&mut p, a, crate::fog::Scan::Surface, moo3_core::StarId(0));
        assert_eq!(first.len(), 5);
        assert!(matches!(first[0], Found::Discovered { .. }));
        assert!(matches!(first[2], Found::Discovered { .. }));
        fog.found.extend(first.into_iter().map(|e| (a, e)));
        // Nobody finds them twice, not even a new owner.
        assert!(
            crate::fog::raise(&mut p, b, crate::fog::Scan::Surface, moo3_core::StarId(0))
                .is_empty()
        );
        assert!(
            crate::fog::raise(&mut p, a, crate::fog::Scan::Full, moo3_core::StarId(0)).is_empty()
        );
        let mut empires = vec![
            crate::empire::Empire::new(a, String::new(), crate::empire::Controller::Ai, 0, None),
            crate::empire::Empire::new(b, String::new(), crate::empire::Controller::Ai, 0, None),
        ];
        let mut events = crate::events::Events::default();
        let reports = pay(
            &mut fog.found,
            &mut empires,
            &mut events,
            &mut Default::default(),
            &[],
            &mut [],
            None,
            false,
            &mut GameRng::new(1),
        );
        assert!(fog.found.is_empty() && events.active.is_empty());
        assert_eq!(reports.len(), 2);
        assert!(reports
            .iter()
            .all(|r| r.empire == a && r.kind == crate::reports::kind::SPECIAL_DISCOVERED));
        assert_eq!(
            reports[1].value1,
            Some(crate::reports::Value::Planet {
                star: moo3_core::StarId(0),
                orbit: p.orbit
            })
        );
        // Gold goes into the treasury, truncated, only with `+=`; the
        // rest waits on the empire's list.
        assert_eq!(empires[0].treasury, 40);
        assert_eq!(empires[0].own_effects.len(), 1);
        assert_eq!(empires[0].own_effects[0].tag, Tag::new("AddReseE"));
        assert_eq!(empires[1].treasury, 0);
    }

    fn terraform(guard: i64, cost: i64, durable: i64) -> Special {
        Special {
            guard,
            durable,
            extra: Extra::Terraform {
                elim_cost: cost,
                military: false,
            },
            ..construct(Class::Terraform, &[], &mut GameRng::new(1))
        }
    }

    #[test]
    fn planets_pay_to_clear_terraform_specials() {
        let mut p = planet(2);
        p.budget.income = 1000;
        p.body.regions[0].specials.push(terraform(3, 40, 50));
        p.body.regions[1].specials.push(terraform(1, 30, 50));
        p.specials.push(terraform(2, 20, 50));
        p.specials
            .push(construct(Class::Generic, &[], &mut GameRng::new(1)));
        // 90 in all, but at most a twentieth of the income.
        assert_eq!(elimination_cost(&mut p), 50);
        // Lowest guard first: region 1's (30) and the planet's (20) are
        // cleared; region 0's is paid what is left.
        pay_elimination(&mut p, 55);
        assert_eq!(p.body.regions[1].specials[0].flags, [0, 1]);
        assert_eq!(p.specials[0].flags, [0, 1]);
        assert_eq!(
            p.body.regions[0].specials[0].extra,
            Extra::Terraform {
                elim_cost: 35,
                military: false
            }
        );
        // The cleared ones go the next time the cost is worked out.
        assert_eq!(elimination_cost(&mut p), 35);
        assert!(p.body.regions[1].specials.is_empty());
        assert_eq!(p.specials.len(), 1);
        // A negative income caps nothing (an unsigned comparison).
        p.budget.income = -100;
        assert_eq!(elimination_cost(&mut p), 35);
    }

    #[test]
    fn a_new_climate_class_can_wipe_out_specials() {
        let mut p = planet(1);
        p.body.regions[0].specials.push(terraform(0, 0, 100));
        p.specials.push(terraform(0, 0, 0));
        terraform_survival(&mut p, &mut GameRng::new(5));
        // Durable 100 always stays; 0 never does.
        assert_eq!(p.body.regions[0].specials.len(), 1);
        assert!(p.specials.is_empty());
    }

    fn with_extra(class: Class, extra: Extra, effect: &str) -> Special {
        Special {
            class,
            extra,
            name: Tag::new("spX"),
            effect: rollables(effect)
                .iter()
                .filter_map(|r| match r.value {
                    RollValue::Number(value) => Some(Effect {
                        tag: Tag::new(&r.tag),
                        op: r.op,
                        value,
                    }),
                    RollValue::Range { .. } => None,
                })
                .collect(),
            ..construct(Class::Generic, &[], &mut GameRng::new(1))
        }
    }

    pub(crate) fn system(planet: Planet) -> Option<StarSystem> {
        Some(StarSystem {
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
            planets: vec![planet],
        })
    }

    #[test]
    fn ruins_feed_whoever_found_them_until_they_run_out() {
        let ruin = |deplete| {
            with_extra(
                Class::Ruins,
                Extra::Ruins {
                    field_40: -1,
                    deplete,
                },
                "AddReseE+=5",
            )
        };
        let mut p = planet(1);
        p.body.regions[0].specials.push(ruin(2));
        // On the planet itself a ruin is never found and gives nothing.
        p.specials.push(ruin(2));
        let mut systems = vec![system(p)];
        // Unfound, they give nothing and do not wear down.
        assert!(ruin_effects(&systems).is_empty());
        end_of_turn(&mut systems);
        let p = &mut systems[0].as_mut().unwrap().planets[0];
        assert!(planet_effects(p).is_empty() && region_effects(&p.body.regions[0]).is_empty());
        discover(p, moo3_core::EmpireId(3), moo3_core::StarId(0));
        assert_eq!(p.specials[0].flags[0], 0);
        let found = ruin_effects(&systems);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, moo3_core::EmpireId(3));
        assert_eq!(found[0].1.tag, Tag::new("AddReseE"));
        // Two turns, then they are gone (removed, still named).
        end_of_turn(&mut systems);
        end_of_turn(&mut systems);
        let r = &systems[0].as_ref().unwrap().planets[0].body.regions[0].specials[0];
        assert_eq!(r.flags, [1, 1]);
        assert_eq!(r.name, Tag::new("spX"));
    }

    #[test]
    fn mines_run_out_once_found_and_spaceports_while_one_is_there() {
        let mut p = planet(2);
        p.body.regions[0].specials.push(with_extra(
            Class::Deplete,
            Extra::Deplete(1),
            "MineEff*=2",
        ));
        p.body.regions[1].specials.push(with_extra(
            Class::PortDeplete,
            Extra::Deplete(1),
            "SPortEff*=2",
        ));
        let mut systems = vec![system(p)];
        end_of_turn(&mut systems);
        let regions =
            |s: &Vec<Option<StarSystem>>| s[0].as_ref().unwrap().planets[0].body.regions.clone();
        assert_eq!(regions(&systems)[0].specials[0].flags, [0, 0]);
        assert_eq!(regions(&systems)[1].specials[0].flags, [0, 0]);
        {
            let p = &mut systems[0].as_mut().unwrap().planets[0];
            p.body.regions[0].specials[0].flags[0] = 1;
            p.body.regions[1].areas.0[2] = Some(crate::economy::AreaKind::Spaceport);
        }
        end_of_turn(&mut systems);
        for r in regions(&systems) {
            assert_eq!(r.specials[0].flags[1], 1);
            assert_eq!(r.specials[0].name, Tag([0; 8]));
        }
    }

    #[test]
    fn an_event_special_starts_its_event_for_the_finder() {
        use moo3_data::rules::specials::planet::EffectRow;
        let table = [
            EffectRow {
                class: "EvLdrEnt".into(),
                sitrep: "SpecialLeader".into(),
                params: String::new(),
            },
            EffectRow {
                class: "EvResApp".into(),
                sitrep: "SpecialResearch".into(),
                params: "1".into(),
            },
        ];
        let event = |effect| {
            with_extra(
                Class::Event,
                Extra::Event {
                    effect,
                    duration: 1,
                },
                "",
            )
        };
        let mut p = planet(3);
        p.body.regions[0].specials.push(event(Some(1)));
        p.body.regions[1].specials.push(event(Some(0)));
        p.body.regions[2].specials.push(event(None));
        let finder = moo3_core::EmpireId(2);
        let mut found: Vec<_> = discover(&mut p, finder, moo3_core::StarId(0))
            .into_iter()
            .map(|f| (finder, f))
            .collect();
        // Each is told with its name, which it then loses.
        assert_eq!(found.len(), 6);
        assert!(matches!(found[0].1, Found::Discovered { name, .. } if name != Tag([0; 8])));
        assert_eq!(p.body.regions[0].specials[0].name, Tag([0; 8]));
        let mut events = crate::events::Events::default();
        pay(
            &mut found,
            &mut [],
            &mut events,
            &mut Default::default(),
            &table,
            &mut [],
            None,
            false,
            &mut GameRng::new(1),
        );
        let effects: Vec<_> = events.active.iter().map(|e| &e.effect).collect();
        assert_eq!(
            effects,
            vec![
                &crate::events::Effect::Research(1),
                &crate::events::Effect::Hire
            ]
        );
        assert!(events
            .active
            .iter()
            .all(|e| e.empire == finder && e.turns == 1 && e.row == crate::events::SPECIAL));
    }

    #[test]
    fn a_splinter_colony_settles_its_finder_or_natives() {
        let finder = moo3_core::EmpireId(3);
        let colony = |regions: usize, max_pop: i64, field_48: i64| {
            let mut p = planet(regions);
            let mut s = with_extra(
                Class::SplinterColony,
                Extra::Splinter {
                    max_pop: Fixed::from_int(max_pop),
                    field_48,
                },
                "",
            );
            s.name = Tag::new("spSplnt");
            p.specials.push(s);
            p
        };
        let max_pop = |p: &Planet| match p.specials[0].extra {
            Extra::Splinter { max_pop, .. } => max_pop,
            _ => Fixed::ZERO,
        };
        let none = |_: i64| 7u8;
        let own = crate::system::People {
            species: 1,
            race: 4,
        };
        let finder_is = finder;
        let finder = (finder, Some(own));
        // A finder who can live here has its people in region 5 % 3, and
        // the planet waits for the ownership check to be its colony.
        let mut p = colony(3, 2, 5);
        splinter(&mut p, 0, finder, 3, &none, false);
        assert_eq!(p.owner, None);
        let r = &p.body.regions[2];
        assert_eq!((r.holder, r.people), (Some(finder_is), Some(own)));
        assert_eq!(r.population, Fixed::from_int(2));
        assert_eq!(max_pop(&p), Fixed::ZERO);
        assert_eq!(crate::migration::claimant(&p.body.regions), Some(finder_is));
        // Until network protocol 95 it took the planet at once.
        let mut p = colony(3, 2, 5);
        splinter(&mut p, 0, finder, 3, &none, true);
        let finder_owns = Some(finder_is);
        assert_eq!(p.owner, finder_owns);
        assert_eq!(p.body.regions[2].population, Fixed::from_int(2));
        assert_eq!(max_pop(&p), Fixed::ZERO);
        assert_eq!(p.specials[0].name, Tag::new("spSplnt"));
        // Another empire's planet keeps its people.
        let mut p = colony(3, 2, 5);
        p.owner = Some(moo3_core::EmpireId(1));
        splinter(&mut p, 0, finder, 3, &none, false);
        assert_eq!(p.owner, Some(moo3_core::EmpireId(1)));
        assert_eq!(p.body.regions[2].population, Fixed::ZERO);
        // Natives who like it better: 3 x 2 / 3 regions each.
        let natives = |s: i64| if s == 12 || s == 13 { 1 } else { 5 };
        let mut p = colony(5, 3, 0);
        splinter(&mut p, 0, finder, 3, &natives, false);
        assert_eq!(p.owner, None);
        assert_eq!(max_pop(&p), Fixed::from_int(2));
        assert_eq!(p.specials[0].name, Tag::new("spMagnt"));
        assert_eq!(p.specials[0].description, Tag::new("spMagntD"));
        // They are the first species that likes it best, in half the
        // regions (rounded up), and the planet is nobody's.
        let them = crate::system::People {
            species: 12,
            race: 0,
        };
        assert!(native(them));
        for (i, r) in p.body.regions.iter().enumerate() {
            let settled = i < 3;
            assert_eq!(r.others(), settled.then_some(them), "region {i}");
            assert_eq!(r.population > Fixed::ZERO, settled, "region {i}");
        }
        // Nobody: it loses its name.
        let mut p = colony(3, 2, 0);
        splinter(&mut p, 0, finder, 4, &|_| 4, false);
        assert_eq!((p.owner, p.specials[0].name), (None, Tag([0; 8])));
        assert_eq!(max_pop(&p), Fixed::from_int(2));
    }

    #[test]
    fn a_region_names_its_people_only_when_they_are_not_the_owners() {
        use crate::system::People;
        let mut p = planet(2);
        let before = moo3_core::stable_hash(&p.body.regions[0]);
        let them = People {
            species: 9,
            race: 0,
        };
        p.body.regions[0].people = Some(them);
        // With nobody living there they are not counted, but the region
        // hashes differently from one that names no people.
        assert_eq!(p.body.regions[0].others(), None);
        assert_ne!(moo3_core::stable_hash(&p.body.regions[0]), before);
        p.body.regions[0].population = Fixed::ONE;
        assert_eq!(p.body.regions[0].others(), Some(them));
        assert_eq!(moo3_core::stable_hash(&p.body.regions[1]), before);
        // Natives are the eleven species no empire plays, race 0.
        assert!(native(them));
        for (species, race) in [(9, 1), (7, 0), (19, 0)] {
            assert!(!native(People { species, race }));
        }
        // On a planet nobody owns its specials count twice, but in version 1.3.
        let all = [(false, false), (true, false), (false, true), (true, true)];
        assert_eq!(all.map(|(owned, once)| copies(owned, once)), [2, 1, 1, 1]);
    }

    #[test]
    fn the_climate_class_is_measured_from_50_50() {
        let r = rules(Vec::new(), Vec::new(), [0, 0, 100]);
        let mut p = planet(1);
        assert_eq!(climate_class(&r, &p.body), 0);
        // 20 away in temperature: 400, not over the second limit.
        p.body.temperature_index = 70;
        assert_eq!(climate_class(&r, &p.body), 1);
        p.body.atmosphere = 10;
        // 400 + 1600 = 2000: over 1600.
        assert_eq!(climate_class(&r, &p.body), 4);
    }
}
