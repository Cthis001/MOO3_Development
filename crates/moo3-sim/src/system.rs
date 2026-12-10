//! Star systems: the star, its planets and their moons (plan item 3.4).
//!
//! A port of the original's generator (`0x406880`, `0x4083a0`), step for
//! step; the numbered steps in
//! `docs/reverse-engineering/star-system-generation.md` are referenced as
//! "step N" below. All maths is fixed point, so every machine builds the
//! same galaxy from the same seed.
//!
//! Not ported yet: star names, planet regions (terrain and ecosystem per
//! region), asteroid belts, nebulae and homeworlds.

use moo3_core::{Fixed, GameRng, StableHash, StateHasher};
use moo3_data::rules::starsheet::{CumulativeRow, StarSheet};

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

#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Physical properties shared by planets and moons.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planet {
    /// 1..=8.
    pub orbit: u8,
    pub body: Body,
    /// Earth years.
    pub year: Fixed,
    pub moons: Vec<Body>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarSystem {
    pub star: StarInfo,
    pub planets: Vec<Planet>,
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
    };
    Some((body, factor))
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
) -> Vec<Body> {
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
        out.push(moon);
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
            let moons = moons(sheet, rng, &body, t_eq, age_row);
            system.planets.push(Planet {
                orbit,
                body,
                year,
                moons,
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
    }
}

impl StableHash for Planet {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.orbit);
        h.value(&self.body);
        h.value(&self.year);
        h.value(&self.moons);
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
    }
}
