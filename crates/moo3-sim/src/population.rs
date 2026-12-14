//! Climate classes, population limits and growth (plan item 3.5), ports
//! of the original's `0x6ca800`, `0x6b1e30` / `0x6ca950` and `0x6bccc0`.
//! See `docs/reverse-engineering/population.md`.

use moo3_core::Fixed;
use moo3_data::rules::population::PopulationTables;
use moo3_data::rules::SpeciesHabitability;

use crate::system::{Body, Region};

/// Climate classes, best first.
pub const CLASS_NAMES: [&str; 8] = ["Paradise", "Sweet Spot", "G1", "G2", "Y1", "Y2", "R1", "R2"];

/// How a race lives, from `racemodifiers.txt`'s `Environ` column; it adds
/// to each region's population limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lifestyle {
    #[default]
    Surface,
    /// More room on small planets.
    Subterranean,
    /// Depends on the atmosphere.
    Flying,
    /// Depends on the temperature.
    Aquatic,
}

impl Lifestyle {
    /// From the `Environ` value: 1, 2 and 3; anything else is `Surface`.
    pub fn from_environ(v: Option<i64>) -> Self {
        match v {
            Some(1) => Self::Subterranean,
            Some(2) => Self::Flying,
            Some(3) => Self::Aquatic,
            _ => Self::Surface,
        }
    }
}

/// `0x6b1370`: squared distance between a body's climate and a species'
/// ideal, from the climate as terraformed (planet `+0x80` and `+0x88`),
/// truncated.
pub fn climate_distance(body: &Body, species: &SpeciesHabitability) -> i64 {
    let [t, a] = climate(body);
    distance(
        [species.temperature_factor, species.atmosphere_factor],
        t,
        a,
    )
}

/// A body's climate as it is now: the temperature index and atmosphere,
/// as terraformed.
pub fn climate(body: &Body) -> [Fixed; 2] {
    body.terraformed.unwrap_or([
        Fixed::from_int(i64::from(body.temperature_index)),
        Fixed::from_int(i64::from(body.atmosphere)),
    ])
}

/// `0x6b1370`: `(p - t)² + (q - a)²` for a point `[p, q]` and a climate
/// `t`, `a`, truncated.
pub fn distance(point: [i64; 2], t: Fixed, a: Fixed) -> i64 {
    let dt = Fixed::from_int(point[0]) - t;
    let da = Fixed::from_int(point[1]) - a;
    (dt * dt + da * da).trunc()
}

/// The climate class of a climate distance (`0x6ca800`, `0x6ca860`).
pub fn class_of(tables: &PopulationTables, d: i64) -> u8 {
    (0..7)
        .rev()
        .find(|&i| tables.ring_limits[i] < d)
        .map_or(0, |i| i as u8 + 1)
}

/// `0x6ca800`: the climate class, 0 (Paradise) to 7 (R2). Only the first
/// seven ring limits are compared, so R2 starts where R1's limit ends.
pub fn climate_class(tables: &PopulationTables, body: &Body, species: &SpeciesHabitability) -> u8 {
    class_of(tables, climate_distance(body, species))
}

/// The `EcosystemMods` multiplier for a region's density: below -2 means
/// no ecosystem.
fn ecosystem_mult(tables: &PopulationTables, density: i8) -> Fixed {
    let i = if density < -2 {
        0
    } else {
        (i64::from(density) + 3).min(5) as usize
    };
    tables.ecosystem[i]
}

/// `round(v / 10) - 1`, kept inside the table (the original reads outside
/// it for values under 5).
fn tenths_index(v: u8, len: usize) -> usize {
    let i = Fixed::from_int(i64::from(v)).div_int(10).round() - 1;
    i.clamp(0, len as i64 - 1) as usize
}

/// Inputs to a population limit that come from the owner's modifiers.
/// Zero until the modifier stack is ported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CapModifiers {
    /// Added to each region's base (`MaxPop` modifiers).
    pub max_pop: Fixed,
    /// Climate classes the empire can ignore: its `TFormRin` level
    /// (empire slot `0x358`).
    pub class_shift: u8,
    /// Raises the floor of 1 per region (`MinMaxPop` modifiers).
    pub min_max_pop: Fixed,
}

/// `0x6b1e30`: the population limit per region of `body` for a species.
/// Each region's limit is the base for the planet's size plus the
/// lifestyle bonus and `MaxPop`, times the class and ecosystem
/// multipliers, and at least 1. The limits are summed and divided by the
/// planet's size.
pub fn population_limit(
    tables: &PopulationTables,
    body: &Body,
    species: &SpeciesHabitability,
    lifestyle: Lifestyle,
    mods: CapModifiers,
) -> Fixed {
    if body.size == 0 {
        return Fixed::ZERO;
    }
    let class = climate_class(tables, body, species);
    // A class can never come out better than Sweet Spot here.
    let class = class.saturating_sub(mods.class_shift).max(1) as usize;
    let regions = body.regions.len().min(12);
    let floor = Fixed::ONE + mods.min_max_pop;
    let total = body
        .regions
        .iter()
        .map(|r| region_limit(tables, body, regions, class, lifestyle, mods, floor, r))
        .fold(Fixed::ZERO, |a, b| a + b);
    total.div_int(i64::from(body.size))
}

/// [`population_limit`]'s limit for each region of `body`, not
/// averaged: what each region can hold for the species (region slots
/// `0x3c`/`0x50`).
pub fn region_limits(
    tables: &PopulationTables,
    body: &Body,
    species: &SpeciesHabitability,
    lifestyle: Lifestyle,
    mods: CapModifiers,
) -> Vec<Fixed> {
    let class = climate_class(tables, body, species);
    let class = class.saturating_sub(mods.class_shift).max(1) as usize;
    let regions = body.regions.len().min(12);
    let floor = Fixed::ONE + mods.min_max_pop;
    body.regions
        .iter()
        .map(|r| region_limit(tables, body, regions, class, lifestyle, mods, floor, r))
        .collect()
}

/// `0x6ca950`, for one region.
#[allow(clippy::too_many_arguments)]
fn region_limit(
    tables: &PopulationTables,
    body: &Body,
    regions: usize,
    class: usize,
    lifestyle: Lifestyle,
    mods: CapModifiers,
    floor: Fixed,
    region: &Region,
) -> Fixed {
    let mut v = mods.max_pop + tables.cap_by_size[regions];
    v += match lifestyle {
        Lifestyle::Surface => Fixed::ZERO,
        Lifestyle::Subterranean => tables.subterranean[regions],
        Lifestyle::Flying => tables.fly[tenths_index(body.atmosphere, tables.fly.len())],
        Lifestyle::Aquatic => {
            tables.aquatic[tenths_index(body.temperature_index, tables.aquatic.len())]
        }
    };
    v = v * tables.cap_by_class[class];
    v = v * ecosystem_mult(tables, region.ecosystem);
    if v < floor {
        floor
    } else {
        v
    }
}

/// The density value the original uses for a population with no region
/// (fertility 1).
pub const NO_REGION: i8 = -4;

/// One turn of growth for one race's population in one region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Growth {
    /// The rate after food and room (per turn, as a fraction).
    pub rate: Fixed,
    /// Added to the population this turn; negative when starving.
    pub delta: Fixed,
    pub starving: bool,
}

/// Inputs to growth from the owner's modifiers; neutral until the modifier
/// stack is ported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowthModifiers {
    /// `mPopGrow` (when fed) or `StrvRate` (when starving) multipliers.
    pub mult: Fixed,
    /// The same tags' additive terms.
    pub add: Fixed,
}

impl Default for GrowthModifiers {
    fn default() -> Self {
        Self {
            mult: Fixed::ONE,
            add: Fixed::ZERO,
        }
    }
}

/// Below this food ratio a population starves.
fn starvation_line() -> Fixed {
    Fixed::from_ratio(1, 2).unwrap_or(Fixed::ZERO)
}

/// The original's starvation factor (a constant 5 in the exe).
const STARVATION_FACTOR: i64 = 5;

/// `0x6bccc0`: growth for `pop` against a region limit `limit`.
///
/// `food` is the weighted share of the race's food needs that was met
/// (`(bio_met × BioFood + mineral_met × MinFood) / (BioFood + MinFood)`);
/// 1 or more is fully fed.
///
/// Fed: `rate = MaxGrowthRate[fertility]`, scaled by `(food - 0.5) × 2`
/// when under 1, then the modifiers; `delta = rate × (L' - pop) / L' ×
/// (pop + L' - limit)` where `L' = limit + limit / 10`. Starving (food
/// under 0.5): `rate = (max + min - rate) × (food - 0.5) × 2 × 5`, then
/// the modifiers; `delta = rate × (1 - (L' - pop) / L') × (pop + L' -
/// limit)`.
pub fn growth(
    tables: &PopulationTables,
    pop: Fixed,
    limit: Fixed,
    class: u8,
    density: i8,
    food: Fixed,
    mods: GrowthModifiers,
) -> Growth {
    if pop <= Fixed::ZERO {
        return Growth::default();
    }
    let fertility = if density == NO_REGION {
        1
    } else {
        let d = (i64::from(density) + 2).clamp(0, 4) as usize;
        usize::from(tables.fertility[d][usize::from(class.min(7))])
    };
    let mut rate = tables.growth_rate[fertility.min(9)];
    let roomy = limit + limit.div_int(10);
    let half = starvation_line();
    let share = |num: Fixed| num.checked_div(roomy).unwrap_or(Fixed::ZERO);
    let starving = food < half;
    let r = if !starving {
        if food < Fixed::ONE {
            rate = rate * ((food - half) * Fixed::from_int(2));
        }
        rate = rate * mods.mult + mods.add;
        share(rate * (roomy - pop))
    } else {
        let span = tables.growth_rate[9] + tables.growth_rate[1] - rate;
        rate = span * (food - half) * Fixed::from_int(2) * Fixed::from_int(STARVATION_FACTOR);
        rate = (rate + mods.add) * mods.mult;
        rate * (Fixed::ONE - share(roomy - pop))
    };
    Growth {
        rate: r,
        delta: r * (pop + roomy - limit),
        starving,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> PopulationTables {
        let f = |v: &str| Fixed::parse_decimal(v).unwrap_or(Fixed::ZERO);
        PopulationTables {
            ring_limits: [0, 50, 200, 450, 800, 1250, 1800, 2500],
            cap_by_class: [
                f("1.5"),
                f("1.25"),
                f("1"),
                f("0.75"),
                f("0.5"),
                f("0.25"),
                f("0.2"),
                f("0.15"),
            ],
            cap_by_size: [Fixed::ZERO; 13].map(|_| Fixed::from_int(4)),
            subterranean: [Fixed::ONE; 13],
            fly: [Fixed::ONE; 12],
            aquatic: [Fixed::ONE; 10],
            ecosystem: [f("0.5"), f("0.6"), f("0.7"), f("0.8"), f("0.9"), Fixed::ONE],
            fertility: [[3; 8]; 5],
            growth_rate: [
                Fixed::from_int(-1),
                f("0.02"),
                f("0.025"),
                f("0.03"),
                f("0.035"),
                f("0.04"),
                f("0.045"),
                f("0.05"),
                f("0.055"),
                f("0.06"),
            ],
            preferred_gravity: vec![2],
            terraform: moo3_data::rules::population::TerraformCost {
                step: Fixed::from_int(8),
                upkeep: Fixed::ZERO,
                levels: [(Fixed::ONE, Fixed::ONE); 9],
            },
        }
    }

    fn species(atm: i64, temp: i64) -> SpeciesHabitability {
        SpeciesHabitability {
            species: 0,
            name: "Testoid".into(),
            atmosphere_factor: atm,
            temperature_factor: temp,
        }
    }

    fn body(atm: u8, temp: u8, size: u8, density: i8) -> Body {
        Body {
            size,
            minerals: 0,
            biodiversity: 0,
            gravity: 0,
            atmosphere: atm,
            temperature: Fixed::ZERO,
            temperature_index: temp,
            terraformed: None,
            regions: (0..size)
                .map(|_| Region {
                    terrain: 0,
                    ecosystem: density,
                    population: Fixed::ZERO,
                    areas: Default::default(),
                    unrest: Fixed::ZERO,
                    unrest_state: 0,
                    buildings: Vec::new(),
                    area_buildings: Default::default(),
                    labourers: Default::default(),
                    infrastructure: Fixed::ONE,
                    specials: Vec::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn classes_by_distance() {
        let t = tables();
        let s = species(50, 50);
        assert_eq!(climate_class(&t, &body(50, 50, 4, 0), &s), 0);
        assert_eq!(climate_class(&t, &body(51, 50, 4, 0), &s), 1);
        // 5² + 5² = 50 is not over 50: still Sweet Spot.
        assert_eq!(climate_class(&t, &body(55, 55, 4, 0), &s), 1);
        assert_eq!(climate_class(&t, &body(56, 55, 4, 0), &s), 2);
        // Past the seventh limit is R2.
        assert_eq!(climate_class(&t, &body(100, 100, 4, 0), &s), 7);
    }

    #[test]
    fn limits() {
        let t = tables();
        let s = species(50, 50);
        // Decimals are read truncated, as the original does, so these land
        // a few 1/65536 under the round number.
        let near = |l: Fixed, v: i64| (l - Fixed::from_int(v)).abs() < Fixed::from_raw(16);
        // Paradise counts as Sweet Spot: 4 × 1.25 × 0.8 = 4 per region.
        let b = body(50, 50, 4, 0);
        let l = population_limit(&t, &b, &s, Lifestyle::Surface, CapModifiers::default());
        assert!(near(l, 4), "{l}");
        // Subterranean adds 1 before the multipliers: 5 × 1.25 × 0.8 = 5.
        let l = population_limit(&t, &b, &s, Lifestyle::Subterranean, CapModifiers::default());
        assert!(near(l, 5), "{l}");
        // Every region is at least 1.
        let poor = body(100, 100, 4, -3);
        let l = population_limit(&t, &poor, &s, Lifestyle::Surface, CapModifiers::default());
        assert_eq!(l, Fixed::ONE);
    }

    #[test]
    fn growth_fed_and_starving() {
        let t = tables();
        let g = |pop, food| {
            growth(
                &t,
                Fixed::from_int(pop),
                Fixed::from_int(10),
                1,
                0,
                food,
                GrowthModifiers::default(),
            )
        };
        let fed = g(5, Fixed::ONE);
        assert!(!fed.starving);
        assert!(fed.delta > Fixed::ZERO);
        // Half fed: no growth.
        let half = g(5, Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(half.delta, Fixed::ZERO);
        let starving = g(5, Fixed::from_ratio(1, 4).unwrap());
        assert!(starving.starving);
        assert!(starving.delta < Fixed::ZERO);
        // Growth slows near the limit and turns negative past L'.
        assert!(g(9, Fixed::ONE).delta < fed.delta);
        assert!(g(12, Fixed::ONE).delta < Fixed::ZERO);
        assert_eq!(g(0, Fixed::ONE), Growth::default());
    }
}
