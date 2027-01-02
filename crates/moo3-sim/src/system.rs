//! Star systems: the star, its planets and their moons (plan item 3.4).
//!
//! A port of the original's generator (`0x406880`, `0x4083a0`), step for
//! step; the numbered steps in
//! `docs/reverse-engineering/star-system-generation.md` are referenced as
//! "step N" below. All maths is fixed point, so every machine builds the
//! same galaxy from the same seed.
//!
//! Star names are drawn in [`crate::galaxy`] (`StarNames`), and nebulae
//! do nothing in the original (see there). Asteroid belts need nothing:
//! the original never reads `AsteroidFieldProb` or the `AsteroidSize`
//! tables, so it makes none.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x692ba0: tPlanet constructor: the planet object and its roll in [0, 500).
// - 0x692e80: tPlanet constructor (second form): the same planet fields.

use crate::economy::{Areas, Ledger};
use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StateHasher};
use moo3_data::rules::homeworld::{HomeMoon, HomeworldTemplate};
use moo3_data::rules::starsheet::{CumulativeRow, StarSheet};
use moo3_data::rules::SpeciesHabitability;

/// How a star's mass is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StarMass {
    /// What the shipped game does, because of a bug: always the lower bound
    /// of the class's mass range.
    #[default]
    LowerBound,
    /// What the original code meant to do: a random point in the range,
    /// weighted toward the lower bound.
    Interpolated,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StarInfo {
    /// Luminosity class, e.g. `V`.
    pub luminosity_class: String,
    /// Spectral code, e.g. `G2`.
    pub spectral: String,
    /// Kelvin.
    pub temperature: i64,
    /// Solar luminosities.
    pub luminosity: Fixed,
    /// Solar masses.
    pub mass: Fixed,
    /// Solar radii.
    pub radius: Fixed,
    /// Innermost orbit (1..=10) where planets can form.
    pub first_orbit: u8,
    /// Millions of years.
    pub age: i64,
}

/// A people: a species and one of its races (region `+0x18` and `+0x19`,
/// the rows of `racemodifiers.txt`). Natives are race 0 of species 8 to
/// 18.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct People {
    pub species: u8,
    pub race: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Region {
    /// Terrain type: 0 to 2 when generated; homeworld tables also use 3.
    /// What each value means is not mapped yet.
    pub terrain: u8,
    /// Ecosystem density, -2 (very sparse) to 2 (very dense), as the
    /// region's buildings raise it (region `+0x30`).
    pub ecosystem: i8,
    /// How far [`Region::ecosystem`] is above the region's own (region
    /// `+0x2c`), from its ecology buildings. Set by
    /// [`crate::planet_buildings::refresh_ecosystem`].
    pub eco_raised: i8,
    /// How much of that came this turn, after the turn's modifier lists
    /// were built: what the region holds goes by the ecosystem without it
    /// ([`Region::listed_ecosystem`]) until the next turn.
    pub eco_new: i8,
    /// How many people live here: the planet owner's own, unless
    /// [`Region::people`] names another.
    pub population: Fixed,
    /// Whose people live here when they are not the planet owner's own:
    /// natives, on a planet with or without an owner, or the people of an
    /// empire that held the planet before. The original keeps
    /// a species and a race for every region with people (`+0x18`,
    /// `+0x19`, both `0xff` with none); the port names them only where
    /// they differ. Read it through [`Region::others`], which leaves out
    /// a region whose people are gone.
    pub people: Option<People>,
    /// Whose region this is, when not the planet's owner's (region `+8`).
    /// On a planet nobody owns: an empire's people settled here, or stayed
    /// when it lost the planet; natives are nobody's. On an owned planet:
    /// the invader who took it in a ground battle. Ask
    /// [`Region::held_by`].
    pub holder: Option<EmpireId>,
    /// Economy areas.
    pub areas: Areas,
    /// Unrest score (region `+0x20`), recomputed each turn.
    pub unrest: Fixed,
    /// Unrest state (region `+0x1c`): 0 Content, 1 to 3 Unrest1 to
    /// Unrest3, 4 Revolt, 5 Subjugated.
    pub unrest_state: u8,
    /// Buildings in the region (region `+0x5c`), by technology id. See
    /// [`crate::planet_buildings`].
    pub buildings: Vec<crate::modifiers::Tag>,
    /// Buildings in each economy area, by area slot (area `+0x14`).
    pub area_buildings: [Vec<crate::modifiers::Tag>; 3],
    /// Forced labourers in each economy area, by area slot (area `+0x20`).
    /// See [`crate::labour`].
    pub labourers: [Vec<crate::labour::Labourer>; 3],
    /// Areas marked to be pulled down, by area slot (area `+0xd`, set by
    /// orders 2 and 103), with the kind to zone in their place (area
    /// `+0x30`, 0 for none). See [`crate::demolition`].
    pub marked: [Option<u8>; 3],
    /// Infrastructure (region `+0x40`, region slot 10), which multiplies
    /// the efficiency of every area here. Set each turn before the
    /// economy (see [`crate::gov_areas`]); 1 in a new region.
    pub infrastructure: Fixed,
    /// What each area made on its last turn, by area slot. The original
    /// keeps and saves it on the area, and its screen shows it. It follows
    /// from the rest of the turn, so it is not hashed.
    pub kept: [crate::economy::AreaFigures; 3],
    /// The region's specials (region `+0x48`): at most two.
    pub specials: Vec<crate::specials::Special>,
    /// What the region held for no species when settlers, or the growth
    /// spill, last looked at it this turn and found it empty (region
    /// `+0xa0`). It answers with this
    /// for whoever lives here by now, until the next turn starts: the
    /// original rebuilds its map then (`0x4ac0a0`). It follows from the rest
    /// of the turn, so it is not hashed.
    pub remembered: Option<Fixed>,
}

/// Physical properties shared by planets and moons.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Body {
    /// 1..=12; also the number of regions.
    pub size: u8,
    /// 0..=4.
    pub minerals: u8,
    /// 0..=4.
    pub biodiversity: u8,
    /// 0..=4.
    pub gravity: u8,
    /// 10..=120, compared with each species' `Atmosphere_factor`.
    pub atmosphere: u8,
    /// Surface temperature in kelvin, 55..=2300.
    pub temperature: Fixed,
    /// 10..=100, compared with each species' `Temp_factor`.
    pub temperature_index: u8,
    /// The climate after terraforming (planet `+0x80` and `+0x88`): the
    /// temperature index and the atmosphere, moved toward a race's ideal.
    /// `None` while it is still the planet's own (`temperature_index` and
    /// `atmosphere`, which the original keeps at `+0x79` and `+0x7a`).
    pub terraformed: Option<[Fixed; 2]>,
    /// The planet was destroyed (planet `+0x78` is -1): nobody can live
    /// here. See [`crate::destroy`].
    pub destroyed: bool,
    /// One per size step.
    pub regions: Vec<Region>,
    /// How an original save says it looks. Only for drawing, so it is not
    /// in the state's hash.
    pub look: Option<std::sync::Arc<Look>>,
}

/// How a planet or moon looks (body `+0x04`, `+0x08` and `+0x3c`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    /// The pictures of its surface and of its clouds (`x` for none).
    pub pictures: [String; 2],
    /// Where on its map its left edge is, in pixels.
    pub turned: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Planet {
    /// 1..=8.
    pub orbit: u8,
    /// Rolled in `0..500` when the planet is made: where on its map the
    /// planet's left edge is (`0x48e3b0`). It also picks the pictures of
    /// a planet that has no [`Look`].
    pub variant: u16,
    pub body: Body,
    /// Earth years.
    pub year: Fixed,
    pub moons: Vec<Body>,
    /// Each moon's own slot around the planet (moon `+0x0d`), 1 to 5, with
    /// gaps where no moon came to be: how far out it stands in a battle.
    /// It never changes and nothing but battles reads it, so it is not
    /// hashed.
    pub moon_slots: Vec<u8>,
    /// The empire whose race lives here.
    pub owner: Option<EmpireId>,
    /// What the planet produced and needed last turn.
    pub economy: Ledger,
    /// The planet's own tax rate (colony `+0x80`), set by the viceroy or
    /// the player; 0 when the colony is made.
    pub tax_rate: Fixed,
    /// The colony's own money and spending.
    pub budget: crate::spending::Budget,
    /// The region an outpost ship settled (planet `+0x1a8`); a planet
    /// takes one outpost, ever. The planet stays nobody's: see
    /// [`Planet::outpost_of`].
    pub outpost: Option<u8>,
    /// The improvement queue (colony `+0x50`, planet slot 284, paid by
    /// spending category 3): economy areas, whose `design` is the area
    /// code (see [`crate::improvements`]), and `PlanEcon`, `SystEcon` and
    /// `SystSoci` buildings.
    pub improvement_queue: Vec<crate::shipyard::BuildItem>,
    /// The military queue (colony `+0x18`, slot 283, category 1): ships,
    /// ground units ([`crate::shipyard::BuildItem::troop`]) and
    /// `PlanSecu` and `SystSecu` buildings, first first.
    pub ship_queue: Vec<crate::shipyard::BuildItem>,
    /// The planetary queue (colony `+0x34`, slot 285, category 2):
    /// `PlanPlan` buildings.
    pub planet_queue: Vec<crate::shipyard::BuildItem>,
    /// Each empire's scan of the planet, by empire id (`+0x154`); empires
    /// past the end have none.
    pub scans: Vec<crate::fog::Scan>,
    /// Ground forces here, every empire's, in the order they came
    /// (planet slot `0x39c`).
    pub troops: Vec<crate::ground::GroundForce>,
    /// What random events do to it this turn (set from the events each
    /// turn; not hashed, the events are).
    pub event_effects: Vec<crate::modifiers::Entry>,
    /// Buildings on the planet (colony `+0xb8`), by technology id.
    pub buildings: Vec<crate::modifiers::Tag>,
    /// Forced labourers set to keeping people happy (colony `+0x15c`,
    /// kind 7). See [`crate::labour`].
    pub labourers: Vec<crate::labour::Labourer>,
    /// The planet's own specials (planet `+0x12c`), besides its regions'.
    pub specials: Vec<crate::specials::Special>,
    /// The empires that made the planet a migration target (planet
    /// `+0x160`), one bit per empire slot. See [`crate::migration`].
    pub migration_targets: u32,
    /// Its buildings marked to be pulled down (building `+0x1e`, orders 25
    /// to 27). See [`crate::demolition`].
    pub condemned: Vec<crate::demolition::Condemned>,
    /// What was destroyed here since its last turn began, which counts as
    /// there for some things until its next.
    pub ruins: Vec<crate::planet_buildings::Ruin>,
    /// The ability of the leader in its job (planet `+0x20`), and the
    /// empire whose leader he is. Made on the planet's first turn and kept
    /// until its owner loses it.
    pub leader: Option<(EmpireId, u8)>,
    /// Its classifications and when its owner took it (colony `+0x10`,
    /// `+0x14`, `+0x78`, `+0x7a`, `+0x7b`). See [`crate::classes`].
    pub standing: crate::classes::Standing,
    /// The colony's area places (colony `+0x70`), two per region; empty
    /// until one is used. See [`crate::zoning`].
    pub zones: Vec<crate::zoning::Zone>,
    /// The viceroy switched off (planet `+0x178` clear, order 72): the
    /// viceroy leaves its tax rate alone, its governor fills only the
    /// improvement queue and does not split its budget, and a person's
    /// military orders nothing for it. Every planet starts with it on.
    pub viceroy_off: bool,
    /// The military queue repeats (its `+0x18`, colony `+0x30`, order
    /// 102): what it finishes is ordered again at its end. A person's
    /// military orders nothing for the planet.
    pub repeat: bool,
    /// What its owner called it (planet `+0xa8`, order 99); empty for the
    /// star's name and the planet's number.
    pub name: String,
    /// What moved its people last turn. Shown, never read by the turn,
    /// so not hashed.
    pub moves: PeopleMoves,
    /// What raised unrest there last turn, each cause's points over all
    /// its regions, the most first (planet slot 176, `0x6997f0`). Shown
    /// only, not hashed.
    pub unrest_causes: Vec<(String, Fixed)>,
}

impl Planet {
    /// The planet's own unrest state (planet slot `0x2c4`, `0x6a6cc0`,
    /// `+0x14c`), which the screens show: its worst region's, but Subjugated
    /// for a planet conquered in the turn just played, whose regions have
    /// settled since ([`crate::classes::Standing::just_fallen`]).
    pub fn worst_unrest(&self) -> u8 {
        if self.standing.just_fallen {
            return crate::government::SUBJUGATED;
        }
        self.regions_unrest()
    }

    /// The unrest state of its worst region.
    pub fn regions_unrest(&self) -> u8 {
        let states = self.body.regions.iter().map(|r| r.unrest_state);
        states.max().unwrap_or(0)
    }

    /// The empire whose outpost is here (planet slot `0x254`, `0x6ad7d0`):
    /// whoever holds the region its outpost ship settled. Nobody once the
    /// people there are gone.
    pub fn outpost_of(&self) -> Option<EmpireId> {
        let region = self.body.regions.get(usize::from(self.outpost?))?;
        region.holder.or(self.owner)
    }

    /// The empires with people on a planet nobody owns (planet slot
    /// `0x25c`, `0x6ad800`), the last region's first: outposts, and
    /// colonies too small to claim it yet. None on an owned planet.
    pub fn settlers(&self) -> Vec<EmpireId> {
        let mut out = Vec::new();
        if self.owner.is_some() {
            return out;
        }
        for r in self.body.regions.iter().rev() {
            if let Some(e) = r.holder.filter(|_| r.population > Fixed::ZERO) {
                if !out.contains(&e) {
                    out.push(e);
                }
            }
        }
        out
    }
}

/// The longest name RENAME takes (its text box's limit).
pub const MAX_PLANET_NAME: usize = 20;

/// How a planet's people changed last turn (colony `+0x1d8` to `+0x1f0`,
/// the DEMOGRAPHIC INFO panel's POPULATION CHANGES). The original also
/// has a figure for the starved (`+0x1f0`), but nothing sets it: hunger
/// makes the growth negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct PeopleMoves {
    pub growth: Fixed,
    /// From and to other planets.
    pub arrived: Fixed,
    pub left: Fixed,
}

impl PeopleMoves {
    pub fn net(&self) -> Fixed {
        self.growth + self.arrived - self.left
    }
}

impl Planet {
    /// A planet nobody owned has a new owner (the ownership check,
    /// `0x69c8b0`): every other empire's migration target mark on it is
    /// dropped, and the owner's own stays.
    pub fn keep_target_of(&mut self, owner: EmpireId) {
        let own = if owner.0 < 32 { 1 << owner.0 } else { 0 };
        self.migration_targets &= own;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StarSystem {
    pub star: StarInfo,
    pub planets: Vec<Planet>,
    /// The empires whose systems here are blockaded (`tSystemImp`
    /// `+0x8c`), in id order; see [`crate::blockade`].
    pub blockaded: Vec<EmpireId>,
    /// Regions an empire's system here still lists though they are not its
    /// any more, in the order they were lost.
    pub old_claims: Vec<OldClaim>,
}

/// A region an empire's system object (`tSystemImp` `+0x6c`, saved as
/// `System.references`) lists after losing it.
///
/// An empire's system lists its regions on planets nobody owns, and goes
/// when it has neither planets nor listed regions left. When such a planet
/// gets an owner (`0x69c8b0`), every region is made the owner's first
/// (`0x693c90`) and only then taken off the list of whoever holds it
/// (`0x69d230`): the owner's own. Another empire's stay listed for good, so
/// it still counts as being at the star. A bug of the original's (167), kept but in
/// version 1.3, where there are none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OldClaim {
    pub empire: EmpireId,
    pub orbit: u8,
    pub region: u8,
}

impl StarSystem {
    /// The regions the empires' systems here list besides their planets
    /// (`tSystemImp` `+0x70`), each with the empire that lists it, its
    /// planet's place among the planets and its own place there: those held on
    /// planets nobody owns, then the old claims.
    pub(crate) fn listed_regions(&self) -> Vec<(EmpireId, usize, usize)> {
        let mut out = Vec::new();
        for (i, planet) in self.planets.iter().enumerate() {
            if planet.owner.is_none() {
                let regions = planet.body.regions.iter().enumerate();
                out.extend(regions.filter_map(|(r, region)| Some((region.holder?, i, r))));
            }
        }
        out.extend(self.old_claims.iter().filter_map(|c| {
            let i = self.planets.iter().position(|p| p.orbit == c.orbit)?;
            let region = usize::from(c.region);
            (region < self.planets[i].body.regions.len()).then_some((c.empire, i, region))
        }));
        out
    }

    /// A planet nobody owned becomes `owner`'s: what the empires' lists of
    /// regions make of it ([`OldClaim`]). Call it while the regions are
    /// still held as they were.
    pub(crate) fn settle_claims(&mut self, orbit: u8, owner: EmpireId) {
        let Some(planet) = self.planets.iter().find(|p| p.orbit == orbit) else {
            return;
        };
        for (i, r) in planet.body.regions.iter().enumerate() {
            let region = i as u8;
            let of = |empire| OldClaim {
                empire,
                orbit,
                region,
            };
            if r.holder == Some(owner) {
                // Its own entry goes; an older one for the region stays.
                continue;
            }
            if let Some(e) = r.holder {
                self.old_claims.push(of(e));
            }
            // With no entry of its own to go, an older one does.
            if let Some(k) = self.old_claims.iter().position(|&c| c == of(owner)) {
                self.old_claims.remove(k);
            }
        }
    }
}

/// Highest orbit a planet may take.
const LAST_PLANET_ORBIT: u8 = 8;
/// Moon slots per planet and moon attempts.
const MOON_SLOTS: i64 = 5;
/// Moons roll in `0..1000` (the moon table has no limit column).
const MOON_ROLL: i64 = 1000;
/// Temperature clamp, kelvin.
const MIN_TEMP: i64 = 55;
const MAX_TEMP: i64 = 2300;

fn roll(rng: &mut GameRng, row: &CumulativeRow) -> Option<usize> {
    let r = rng.range_i64(0, row.limit);
    row.pick(r)
}

fn roll_heading_int(rng: &mut GameRng, row: &CumulativeRow) -> Option<i64> {
    roll(rng, row).and_then(|i| row.headings[i].trim().parse().ok())
}

/// `u² / 10000` for `u` in `0..100`, as the original computes it: the
/// integer `u²` divided as a raw fixed-point value.
fn square_fraction(rng: &mut GameRng) -> Fixed {
    let u = rng.range_i64(0, 100);
    Fixed::from_raw(Fixed::from_int(u * u).raw() / 10000)
}

fn div(a: Fixed, b: Fixed) -> Fixed {
    a.checked_div(b).unwrap_or(Fixed::ZERO)
}

/// Step 23: temperature index from kelvin.
fn temperature_index(t: Fixed) -> u8 {
    let x = Fixed::from_raw((t - Fixed::from_int(50)).raw() / 25).sqrt();
    let v = Fixed::from_raw(x.raw().saturating_mul(10)) + Fixed::from_int(6);
    // Truncate toward zero, like 0x6f3b30.
    (v.raw() / 65536).clamp(0, 255) as u8
}

fn clamp_temp(t: Fixed) -> Fixed {
    t.max(Fixed::from_int(MIN_TEMP))
        .min(Fixed::from_int(MAX_TEMP))
}

/// Steps 15 to 18 and 20 to 21: everything about a body that does not
/// depend on whether it is a planet or a moon. Returns the body without its
/// temperature, and `((1 - A) * G)^(1/4)`. `None` where the original gives
/// up on the body.
fn roll_body(
    sheet: &StarSheet,
    rng: &mut GameRng,
    size: u8,
    age_row: usize,
    default_albedo: Fixed,
    albedo_required: bool,
) -> Option<(Body, Fixed)> {
    let last = |v: &[CumulativeRow]| v.get(age_row.min(v.len().saturating_sub(1))).cloned();
    let minerals = (roll_heading_int(rng, &last(&sheet.mineral_richness)?)? - 1).clamp(0, 4) as u8;
    let biodiversity = match roll_heading_int(rng, &last(&sheet.biodiversity)?) {
        Some(v) => (v - 1).clamp(0, 4) as u8,
        None => 2,
    };
    // Step 17.
    let g1 = ((i64::from(size) + i64::from(minerals) + 1) / 3).clamp(1, 5);
    // Step 18.
    let r = rng.range_i64(0, 80);
    let row = sheet
        .atmosphere_factor
        .get(usize::from(size).checked_sub(1)?)?;
    let c = (r / 10 + g1 - 1) as usize;
    let (a, b) = (*row.get(c)?, *row.get(c + 1)?);
    let atmosphere = (a + (b - a) * (r % 10) / 10).clamp(0, 255) as u8;
    // Step 20.
    let albedo = match roll(rng, &sheet.albedo) {
        Some(i) => sheet.albedo_values[i],
        None if albedo_required => return None,
        None => default_albedo,
    };
    // Step 21.
    let g = sheet
        .greenhouse
        .get(usize::from(atmosphere / 10).checked_sub(1)?)
        .copied()?;
    let u = rng.range_i64(0, 10000);
    let mut x = Fixed::from_raw(Fixed::from_int(u).raw() / 10000);
    x = x * x;
    x = Fixed::from_raw(x.raw().saturating_mul(g)) + Fixed::ONE;
    let greenhouse = x.round() & 0xff;
    let factor = Fixed::from_raw((Fixed::ONE - albedo).raw().saturating_mul(greenhouse))
        .sqrt()
        .sqrt();
    let body = Body {
        size,
        minerals,
        biodiversity,
        gravity: (g1 - 1) as u8,
        atmosphere,
        temperature: Fixed::ZERO,
        temperature_index: 0,
        look: None,
        terraformed: None,
        destroyed: false,
        regions: Vec::new(),
    };
    Some((body, factor))
}

/// Step 25 (`0x408e80`): one region per size step, each with an ecosystem
/// density drawn by weight from `PlanetEcosystemDensity` (column =
/// biodiversity) and a terrain in `0..3`.
fn roll_regions(sheet: &StarSheet, rng: &mut GameRng, body: &mut Body) {
    // The original's list puts each new entry in front, so the sparsest
    // density comes first.
    let weights: Vec<(i8, i64)> = sheet
        .ecosystem_density
        .iter()
        .rev()
        .filter_map(|(d, w)| Some((*d, *w.get(usize::from(body.biodiversity))?)))
        .filter(|&(_, w)| w > 0)
        .collect();
    let total: i64 = weights.iter().map(|&(_, w)| w).sum();
    body.regions = (0..body.size)
        .map(|_| {
            let mut r = rng.range_i64(0, total);
            let mut ecosystem = 0;
            for &(d, w) in &weights {
                if r < w {
                    ecosystem = d;
                    break;
                }
                r -= w;
            }
            let terrain = rng.range_i64(0, 3) as u8;
            Region {
                holder: None,
                terrain,
                ecosystem,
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
            }
        })
        .collect();
}

fn set_temperature(body: &mut Body, t: Fixed) {
    let t = clamp_temp(t);
    body.temperature = t;
    body.temperature_index = temperature_index(t);
}

/// Steps 26 to 30.
fn moons(
    sheet: &StarSheet,
    rng: &mut GameRng,
    planet: &Body,
    t_eq: Fixed,
    age_row: usize,
) -> Vec<(u8, Body)> {
    // Tidal heating factor by the planet's gravity: 0.25, 0.5, 1, 2, 4.
    let tidal = [
        Fixed::from_raw(1 << 14),
        Fixed::from_raw(1 << 15),
        Fixed::from_int(1),
        Fixed::from_int(2),
        Fixed::from_int(4),
    ];
    let mut out = Vec::new();
    let mut slots = MOON_SLOTS;
    for attempt in 1..=MOON_SLOTS {
        if slots < 1 {
            break;
        }
        let r = rng.range_i64(0, MOON_ROLL);
        let Some(row) = sheet.moon_size.get(&i64::from(planet.size)) else {
            break;
        };
        let Some(rel) = row
            .pick(r)
            .and_then(|i| row.headings[i].trim().parse::<i64>().ok())
        else {
            break;
        };
        let size = i64::from(planet.size) + rel;
        if size <= 0 {
            continue;
        }
        let Some(&cost) = sheet.moon_slots.get(&rel) else {
            break;
        };
        if slots - cost < 0 {
            continue;
        }
        slots -= cost;
        let half = Fixed::from_raw(1 << 15);
        let Some((mut moon, factor)) =
            roll_body(sheet, rng, size.min(12) as u8, age_row, half, true)
        else {
            break;
        };
        let mut t = t_eq * factor;
        let h = tidal[usize::from(planet.gravity.min(4))] + Fixed::from_int(1)
            - Fixed::from_int(attempt);
        if h > Fixed::ZERO {
            t += Fixed::from_raw((h * h).raw().saturating_mul(8));
        }
        set_temperature(&mut moon, t);
        roll_regions(sheet, rng, &mut moon);
        out.push((attempt as u8, moon));
    }
    out
}

impl StarSystem {
    /// Generate one system. Each system should get its own `rng` stream so
    /// systems do not depend on each other.
    pub fn generate(sheet: &StarSheet, rng: &mut GameRng, mass_rule: StarMass) -> Option<Self> {
        // Steps 1 to 3.
        let class = sheet
            .luminosity_class
            .pick_heading(rng.range_i64(0, sheet.luminosity_class.limit))?
            .to_owned();
        let spectral_row = sheet.spectral_class.get(&class)?;
        let spectral_class = spectral_row.pick_heading(rng.range_i64(0, spectral_row.limit))?;
        let sub_row = sheet.subclass.get(spectral_class)?;
        let sub = sub_row.pick_heading(rng.range_i64(0, sub_row.limit))?;
        let code = format!("{spectral_class}{sub}");
        // Step 4.
        let sp = sheet.spectral.get(&code)?;
        let temperature = sp.temperature;
        // Step 5.
        let (prev, next) = sheet.neighbour_classes.get(&class)?;
        let (lp, ln) = (*sp.luminosity.get(prev)?, *sp.luminosity.get(next)?);
        let luminosity = ln + square_fraction(rng) * (lp - ln);
        // Step 6.
        let (lo, hi) = (*sp.mass_lower.get(&class)?, *sp.mass_upper.get(&class)?);
        let f = square_fraction(rng);
        let mass = match mass_rule {
            StarMass::LowerBound => lo,
            StarMass::Interpolated => lo + f * (hi - lo),
        };
        // Step 8.
        let tk = Fixed::from_int(temperature / 1000);
        let radius = div(
            div(luminosity, sheet.k_sb).sqrt(),
            Fixed::from_raw((tk * tk).raw() / 100),
        );
        // Step 9.
        let d_min = sheet.k_ir * luminosity.sqrt();
        let first_orbit = sheet
            .orbits
            .iter()
            .rposition(|o| d_min > o.au)
            .map_or(1, |i| (i + 2) as u8);
        // Step 10.
        let mut life = Fixed::from_int(10000);
        for _ in 0..3 {
            life = div(life, mass);
        }
        let life = life.min(Fixed::from_int(15000));
        let age = rng.range_i64(0, life.round());
        let star = StarInfo {
            luminosity_class: class,
            spectral: code,
            temperature,
            luminosity,
            mass,
            radius,
            first_orbit,
            age,
        };
        let mut system = StarSystem {
            star,
            planets: Vec::new(),
            blockaded: Vec::new(),
            old_claims: Vec::new(),
        };
        // Step 11.
        if first_orbit > LAST_PLANET_ORBIT {
            return Some(system);
        }
        // Step 12.
        let Some(mut count) = roll_heading_int(rng, &sheet.planet_count) else {
            return Some(system);
        };
        while count > 0 && count + i64::from(first_orbit) - 1 > i64::from(LAST_PLANET_ORBIT) {
            count -= 1;
        }
        let age_row = ((age + 500) / 1000).max(0) as usize;
        let size_row = sheet
            .planet_size_row(mass)
            .or_else(|| sheet.planet_size.first().map(|(_, r)| r));
        for orbit in first_orbit..first_orbit + count.clamp(0, 10) as u8 {
            let variant = rng.range_i64(0, 500) as u16;
            // Step 13.
            let Some(size) = size_row.and_then(|r| roll_heading_int(rng, r)) else {
                break;
            };
            let size = size.clamp(1, 12) as u8;
            let tenth = Fixed::from_raw(Fixed::ONE.raw() / 10);
            let Some((mut body, factor)) = roll_body(sheet, rng, size, age_row, tenth, false)
            else {
                break;
            };
            // Step 19.
            let Some(o) = sheet.orbits.get(usize::from(orbit) - 1) else {
                break;
            };
            let two_d = Fixed::from_raw(o.rsol.raw().saturating_mul(2));
            let t_eq = Fixed::from_raw(div(radius, two_d).sqrt().raw().saturating_mul(temperature));
            // Step 22.
            set_temperature(&mut body, t_eq * factor);
            // Step 24.
            let year = div(o.au * o.au * o.au, mass).sqrt();
            roll_regions(sheet, rng, &mut body);
            let (moon_slots, moons) = moons(sheet, rng, &body, t_eq, age_row).into_iter().unzip();
            system.planets.push(Planet {
                migration_targets: 0,
                condemned: Vec::new(),
                ruins: Vec::new(),
                leader: None,
                name: String::new(),
                moves: Default::default(),
                unrest_causes: Vec::new(),
                zones: Vec::new(),
                standing: Default::default(),
                orbit,
                variant,
                body,
                year,
                moons,
                moon_slots,
                owner: None,
                economy: Ledger::default(),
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
            });
        }
        Some(system)
    }
}

impl StableHash for Body {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.bytes(&[
            self.size,
            self.minerals,
            self.biodiversity,
            self.gravity,
            self.atmosphere,
            self.temperature_index,
        ]);
        h.value(&self.temperature);
        // Only a terraformed climate is hashed, so untouched planets hash
        // as before.
        if let Some([t, a]) = self.terraformed {
            h.u8(1);
            h.value(&t);
            h.value(&a);
        }
        if self.destroyed {
            h.u8(0x44);
        }
        h.value(&self.regions);
    }
}

impl Region {
    /// The other people living here ([`Region::people`]), if any are
    /// left.
    pub fn others(&self) -> Option<People> {
        self.people.filter(|_| self.population > Fixed::ZERO)
    }

    /// The ecosystem on the region's modifier list, which what it holds
    /// goes by: as it was when the turn's lists were built (region slot
    /// 85, `0x6c0040`).
    pub fn listed_ecosystem(&self) -> i8 {
        self.ecosystem - self.eco_new
    }

    /// Whether the region is `owner`'s, who owns the planet: not one an
    /// invader took (region slot 100 against the planet's `+0x14`).
    pub fn held_by(&self, owner: Option<EmpireId>) -> bool {
        self.holder.is_none() || self.holder == owner
    }
}

impl StableHash for Region {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.terrain);
        h.u8(self.ecosystem as u8);
        h.value(&self.population);
        h.value(&self.areas);
        h.value(&self.unrest);
        h.u8(self.unrest_state);
        crate::planet_buildings::hash(h, &self.buildings);
        for b in &self.area_buildings {
            crate::planet_buildings::hash(h, b);
        }
        for l in &self.labourers {
            crate::labour::hash(h, l);
        }
        h.value(&self.infrastructure);
        h.value(&self.specials);
        // Hashed only when set, so games without natives hash as before.
        if let Some(p) = self.people {
            h.u8(0x70);
            h.u8(p.species);
            h.u8(p.race);
        }
        if let Some(e) = self.holder {
            h.u8(0x71);
            h.value(&e);
        }
        if self.eco_raised != 0 {
            h.u8(0x73);
            h.u8(self.eco_raised as u8);
        }
        if self.eco_new != 0 {
            h.u8(0x74);
            h.u8(self.eco_new as u8);
        }
        for (slot, m) in self.marked.iter().enumerate() {
            if let Some(kind) = m {
                h.u8(0x72);
                h.u8(slot as u8);
                h.u8(*kind);
            }
        }
    }
}

/// The planet that collects `empire`'s system tax in `system` (its place
/// among the planets), marked on the way ([`Planet::budget`]'s
/// `collects_for`). An empire's first planet in a system collects (system
/// slot 74, `0x6d9d60`) and goes on until the empire loses it (slot 15,
/// `0x6d9d00`) or another gets the system seat ([`set_main`]). It is the
/// system's main planet (`+0x1c`). `held` is the empire's holdings and
/// `star` the system's place in the galaxy.
pub fn collector(
    system: &mut StarSystem,
    empire: EmpireId,
    star: u32,
    held: &crate::sharing::Holdings,
) -> Option<usize> {
    for p in system.planets.iter_mut() {
        if p.budget.collects_for.is_some() && p.budget.collects_for != p.owner {
            p.budget.collects_for = None;
        }
    }
    let at = collects(system, empire, star, held)?;
    system.planets[at].budget.collects_for = Some(empire);
    Some(at)
}

/// Which planet [`collector`] would pick, marking nothing: the one marked,
/// else the first the empire gained there of those it still has. One
/// gained since the holdings were last brought up to date comes after
/// those, the innermost first.
pub fn collects(
    system: &StarSystem,
    empire: EmpireId,
    star: u32,
    held: &crate::sharing::Holdings,
) -> Option<usize> {
    let owned = |p: &Planet| p.owner == Some(empire);
    let planets = &system.planets;
    planets
        .iter()
        .position(|p| owned(p) && p.budget.collects_for == Some(empire))
        .or_else(|| {
            let (_, orbits) = held.iter().find(|(s, _)| *s == star)?;
            orbits
                .iter()
                .find_map(|o| planets.iter().position(|p| p.orbit == *o && owned(p)))
        })
        .or_else(|| planets.iter().position(owned))
}

/// Makes planet `index` its owner's main planet in `system` (system slot
/// 14, `0x6d9d30`): a system seat finished there does (planet slot 262,
/// `0x6a26e0`). The old one's system seat and `System` buildings go first
/// ([`crate::demolition::give_up_seat`]).
pub fn set_main(system: &mut StarSystem, index: usize) {
    let Some(owner) = system.planets.get(index).and_then(|p| p.owner) else {
        return;
    };
    for (i, p) in system.planets.iter_mut().enumerate() {
        if i == index {
            p.budget.collects_for = Some(owner);
        } else if p.budget.collects_for == Some(owner) {
            p.budget.collects_for = None;
        }
    }
}

impl StableHash for Planet {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.orbit);
        h.u32(u32::from(self.variant));
        h.value(&self.body);
        h.value(&self.year);
        h.value(&self.moons);
        match self.owner {
            Some(e) => {
                h.bool(true);
                h.value(&e);
            }
            None => h.bool(false),
        }
        h.value(&self.economy);
        h.value(&self.tax_rate);
        h.value(&self.budget);
        match self.outpost {
            Some(r) => {
                h.bool(true);
                h.u8(r);
            }
            None => h.bool(false),
        }
        h.value(&self.ship_queue);
        h.value(&self.planet_queue);
        h.value(&self.improvement_queue);
        h.value(&self.scans);
        h.value(&self.troops);
        crate::planet_buildings::hash(h, &self.buildings);
        crate::labour::hash(h, &self.labourers);
        h.value(&self.specials);
        // Hashed only when set, so games with no target hash as before.
        if self.migration_targets != 0 {
            h.u8(0x71);
            h.u32(self.migration_targets);
        }
        // Likewise the classes and the owner's turn.
        if self.standing != crate::classes::Standing::default() {
            h.u8(0x72);
            h.value(&self.standing);
        }
        crate::zoning::hash(h, &self.zones);
        if self.viceroy_off {
            h.u8(0x73);
        }
        if self.repeat {
            h.u8(0x74);
        }
        if !self.name.is_empty() {
            h.u8(0x75);
            h.str(&self.name);
        }
        for c in &self.condemned {
            h.u8(0x76);
            h.u8(c.region);
            h.u8(c.slot);
            h.bytes(&c.id.0);
        }
        for r in &self.ruins {
            use crate::planet_buildings::Ruin;
            h.u8(0x78);
            match *r {
                Ruin::Planet(id) => h.bytes(&id.0),
                Ruin::Region(r, id) => {
                    h.u8(r);
                    h.bytes(&id.0);
                }
                Ruin::Area(r, kind) => {
                    h.u8(r);
                    h.u8(kind);
                }
                Ruin::Seat(r, slot, id) => {
                    h.u8(r);
                    h.u8(slot);
                    h.bytes(&id.0);
                }
                Ruin::Held(r, kind, n) => {
                    h.u8(r);
                    h.u8(kind);
                    h.u8(n);
                }
            }
        }
        if let Some((e, ability)) = self.leader {
            h.u8(0x77);
            h.value(&e);
            h.u8(ability);
        }
    }
}

impl StableHash for StarSystem {
    fn stable_hash(&self, h: &mut StateHasher) {
        let s = &self.star;
        h.str(&s.luminosity_class);
        h.str(&s.spectral);
        h.i64(s.temperature);
        h.value(&s.luminosity);
        h.value(&s.mass);
        h.value(&s.radius);
        h.u8(s.first_orbit);
        h.i64(s.age);
        h.value(&self.planets);
        // Only blockades are hashed, so games without them hash as before.
        for e in &self.blockaded {
            h.u8(0x42);
            h.u32(e.0);
        }
        for c in &self.old_claims {
            h.u8(0x43);
            h.u32(c.empire.0);
            h.u8(c.orbit);
            h.u8(c.region);
        }
    }
}

/// Kelvin for a temperature index: the inverse of step 23,
/// `50 + 25 * ((index - 6) / 10)²`.
pub(crate) fn kelvin_for_index(index: i64) -> Fixed {
    let x = Fixed::from_int(index - 6);
    let x = Fixed::from_raw((x * x).raw() / 100);
    clamp_temp(Fixed::from_int(50) + Fixed::from_raw(x.raw().saturating_mul(25)))
}

fn small(v: i64, max: i64) -> u8 {
    v.clamp(0, max) as u8
}

/// What a homeworld is built from besides its template.
#[derive(Debug, Clone, Copy)]
pub struct HomeworldSpecies<'a> {
    /// The species family's ideal climate.
    pub habitability: &'a SpeciesHabitability,
    /// The species' preferred gravity (0..=4), used when the template
    /// leaves gravity to the species: `PopulationTables::preferred_gravity`.
    pub gravity: u8,
}

impl Planet {
    /// A homeworld from a `HomeWorldDefault` template (`0x4106b0`): size,
    /// minerals, biodiversity and regions from the template; temperature
    /// index and atmosphere each within 5 of the species' ideal, never both
    /// exactly ideal.
    pub fn homeworld(
        template: &HomeworldTemplate,
        species: HomeworldSpecies<'_>,
        moon: Option<&HomeMoon>,
        orbit: u8,
        rng: &mut GameRng,
    ) -> Planet {
        let variant = rng.range_i64(0, 500) as u16;
        let (dt, da) = loop {
            let (u, v) = (rng.range_i64(0, 11) - 5, rng.range_i64(0, 11) - 5);
            if u != 0 || v != 0 {
                break (u, v);
            }
        };
        let hab = species.habitability;
        let index = hab.temperature_factor + dt;
        let mut body = Body {
            size: template.regions.len().clamp(1, 12) as u8,
            minerals: small(template.minerals, 4),
            biodiversity: small(template.biodiversity, 4),
            gravity: template
                .gravity
                .map_or(species.gravity.min(4), |g| small(g, 4)),
            atmosphere: small(hab.atmosphere_factor + da, 255),
            temperature: kelvin_for_index(index),
            temperature_index: small(index, 255),
            look: None,
            terraformed: None,
            destroyed: false,
            regions: template
                .regions
                .iter()
                .map(|r| {
                    // `0x4062d0`: each template area code in turn.
                    let mut areas = Areas::default();
                    let mut area_buildings: [Vec<crate::modifiers::Tag>; 3] = Default::default();
                    for &code in &r.deas {
                        areas.add(code);
                        // `0x4062d0`: a government area gets the imperial
                        // and system seats, when the last area the region
                        // has is that government area.
                        if code == 5 {
                            if let Some(last) = (0..3).rev().find(|&i| areas.0[i].is_some()) {
                                if areas.0[last] == Some(crate::economy::AreaKind::Government) {
                                    area_buildings[last].extend([
                                        crate::planet_buildings::IMPERIAL_SEAT,
                                        crate::planet_buildings::SYSTEM_SEAT,
                                    ]);
                                }
                            }
                        }
                    }
                    Region {
                        holder: None,
                        terrain: small(r.terrain, 255),
                        ecosystem: r.ecosystem.clamp(-2, 2) as i8,
                        population: Fixed::from_int(r.population),
                        people: None,
                        areas,
                        unrest: Fixed::ZERO,
                        unrest_state: 0,
                        buildings: Vec::new(),
                        area_buildings,
                        labourers: Default::default(),
                        eco_raised: 0,
                        eco_new: 0,
                        infrastructure: Fixed::ONE,
                        remembered: None,
                        kept: Default::default(),
                        specials: Vec::new(),
                        marked: Default::default(),
                    }
                })
                .collect(),
        };
        // With four regions or more, the fourth region's ecosystem follows
        // the biodiversity: one denser at 3, one sparser at 1.
        if let Some(r) = body.regions.get_mut(3) {
            match body.biodiversity {
                3 => r.ecosystem = (r.ecosystem + 1).min(2),
                1 => r.ecosystem = (r.ecosystem - 1).max(-2),
                _ => {}
            }
        }
        let moons = moon.map_or_else(Vec::new, |m| {
            let one = Body {
                size: m.regions.len().clamp(1, 12) as u8,
                minerals: small(m.minerals, 4),
                biodiversity: small(m.biodiversity, 4),
                gravity: small(m.gravity, 4),
                atmosphere: small(m.atmosphere, 255),
                temperature: kelvin_for_index(m.temperature),
                temperature_index: small(m.temperature, 255),
                look: None,
                terraformed: None,
                destroyed: false,
                regions: m
                    .regions
                    .iter()
                    .map(|&(terrain, eco)| Region {
                        holder: None,
                        terrain: small(terrain, 255),
                        ecosystem: eco.clamp(-2, 2) as i8,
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
                    })
                    .collect(),
            };
            vec![one; m.count.clamp(0, MOON_SLOTS) as usize]
        });
        let mut planet = Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit,
            variant,
            body,
            // Set when the planet is placed; see StarSystem::place_homeworld.
            year: Fixed::ONE,
            moon_slots: (1..=moons.len() as u8).collect(),
            moons,
            owner: None,
            economy: Ledger::default(),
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
        };
        // The starting areas are its first places (planet slot 210).
        crate::zoning::rebuild(&mut planet);
        planet
    }
}

impl StarSystem {
    /// Put a homeworld in this system at its orbit, replacing any planet
    /// there, and give it that orbit's year. Returns the planet it took the
    /// place of. Where the original chooses the
    /// orbit (the template's `HabRing`?) is not mapped yet.
    pub fn place_homeworld(&mut self, sheet: &StarSheet, mut planet: Planet) -> Option<Planet> {
        if let Some(o) = sheet
            .orbits
            .get(usize::from(planet.orbit).saturating_sub(1))
        {
            planet.year = div(o.au * o.au * o.au, self.star.mass).sqrt();
        }
        let old = self.planets.iter().position(|p| p.orbit == planet.orbit);
        let old = old.map(|i| self.planets.remove(i));
        let at = self.planets.partition_point(|p| p.orbit < planet.orbit);
        self.planets.insert(at, planet);
        old
    }
}
