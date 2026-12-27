//! Climate classes, population limits and growth (plan item 3.5), ports
//! of the original's `0x6ca800`, `0x6b1e30` / `0x6ca950` and `0x6bccc0`.
//! See `docs/reverse-engineering/population.md`.

use moo3_core::Fixed;
use moo3_data::rules::population::PopulationTables;
use moo3_data::rules::SpeciesHabitability;

use crate::system::Body;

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
/// seven ring limits are compared, so R2 starts where R1's limit ends. A
/// destroyed planet is 7 for everyone (`0x6b1430`).
pub fn climate_class(tables: &PopulationTables, body: &Body, species: &SpeciesHabitability) -> u8 {
    if body.destroyed {
        return 7;
    }
    class_of(tables, climate_distance(body, species))
}

/// The `EcosystemMods` multiplier for a region's density: below -2 means
/// no ecosystem.
pub fn ecosystem_mult(tables: &PopulationTables, density: i8) -> Fixed {
    let i = if density < -2 {
        0
    } else {
        (i64::from(density) + 3).min(5) as usize
    };
    tables.ecosystem[i]
}

/// `round(v / 10) - 1`, kept inside the table (the original reads outside
/// it for values under 5).
fn tenths_index(v: Fixed, len: usize) -> usize {
    let i = v.div_int(10).round() - 1;
    i.clamp(0, len as i64 - 1) as usize
}

/// Inputs to a population limit that come from modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapModifiers {
    /// Added to each region's base (`MaxPop` add sums).
    pub max_pop: Fixed,
    /// `MaxPop` multipliers: they scale the planet's own figure, not its
    /// moons' (theirs is scaled by each region's ecosystem instead).
    pub max_pop_mult: Fixed,
    /// Climate classes the empire can ignore on moons: its `TFormRin`
    /// level (empire slot `0x358`).
    pub class_shift: u8,
    /// Raises the floor of 1 per region (`MnMaxPop` add sums).
    pub min_max_pop: Fixed,
}

impl CapModifiers {
    /// What a list of modifiers gives the limit.
    pub(crate) fn of(mods: &crate::modifiers::Modifiers) -> Self {
        let max_pop = crate::modifiers::Tag::new("MaxPop");
        Self {
            max_pop: mods.add(max_pop),
            max_pop_mult: mods.mul(max_pop),
            class_shift: crate::terraform::level(mods),
            min_max_pop: mods.add(crate::modifiers::Tag::new("MnMaxPop")),
        }
    }
}

impl Default for CapModifiers {
    fn default() -> Self {
        Self {
            max_pop: Fixed::ZERO,
            max_pop_mult: Fixed::ONE,
            class_shift: 0,
            min_max_pop: Fixed::ZERO,
        }
    }
}

/// `0x6ca950`: what one region of `body` holds for a species: the base
/// for the body's region count plus `MaxPop` and the lifestyle bonus,
/// times the class multiplier and `mult`, and at least `floor`.
fn cap(
    tables: &PopulationTables,
    body: &Body,
    class: usize,
    lifestyle: Lifestyle,
    add: Fixed,
    mult: Fixed,
    floor: Fixed,
) -> Fixed {
    let regions = body.regions.len().min(12);
    let [temperature, atmosphere] = climate(body);
    let mut v = add + tables.cap_by_size[regions];
    v += match lifestyle {
        Lifestyle::Surface => Fixed::ZERO,
        Lifestyle::Subterranean => tables.subterranean[regions],
        Lifestyle::Flying => tables.fly[tenths_index(atmosphere, tables.fly.len())],
        Lifestyle::Aquatic => tables.aquatic[tenths_index(temperature, tables.aquatic.len())],
    };
    v = v * tables.cap_by_class[class.min(7)];
    v = v * mult;
    v.max(floor)
}

/// [`region_limit`] for a species with no row in the race table, which is
/// what an empty region answers with (its species is `0xff`): `0x6ca950`
/// then skips the lifestyle bonus and the climate class, so the planet
/// counts for `MaxPop + PopCapSize` times the `MaxPop` multipliers and
/// each moon region for the same times its ecosystem, both at least the
/// floor. The planet reads the first modifiers, its moons the second.
pub fn empty_limit(
    tables: &PopulationTables,
    body: &Body,
    moons: &[Body],
    (mods, moon_mods): (CapModifiers, CapModifiers),
) -> Fixed {
    if body.size == 0 {
        return Fixed::ZERO;
    }
    let bare = |b: &Body, mods: CapModifiers, mult: Fixed| {
        let floor = Fixed::ONE + mods.min_max_pop;
        ((mods.max_pop + tables.cap_by_size[b.regions.len().min(12)]) * mult).max(floor)
    };
    moons
        .iter()
        .filter(|m| m.size != 0)
        .fold(bare(body, mods, mods.max_pop_mult), |a, m| {
            let total = m.regions.iter().fold(Fixed::ZERO, |a, r| {
                a + bare(m, moon_mods, ecosystem_mult(tables, r.ecosystem))
            });
            a + total.div_int(i64::from(body.size))
        })
}

/// Planet slot `0x2b0` (`0x698f60`): what each region of the planet
/// itself holds for a species. The climate class is the species' own
/// here, Paradise included, and no region's ecosystem counts.
pub fn planet_share(
    tables: &PopulationTables,
    body: &Body,
    species: &SpeciesHabitability,
    lifestyle: Lifestyle,
    mods: CapModifiers,
) -> Fixed {
    if body.size == 0 || body.destroyed {
        return Fixed::ZERO;
    }
    let class = usize::from(climate_class(tables, body, species));
    let floor = Fixed::ONE + mods.min_max_pop;
    cap(
        tables,
        body,
        class,
        lifestyle,
        mods.max_pop,
        mods.max_pop_mult,
        floor,
    )
}

/// `tMoon` slot 34 (`0x6b1e30`): what a moon adds to the limit of each
/// region of its planet. Each of the moon's regions counts for its
/// [`cap`] with the region's ecosystem multiplier, the class lowered by
/// the empire's `TFormRin` level but never below Sweet Spot; the sum is
/// divided by the planet's size.
pub fn moon_share(
    tables: &PopulationTables,
    moon: &Body,
    planet_size: u8,
    species: &SpeciesHabitability,
    lifestyle: Lifestyle,
    mods: CapModifiers,
) -> Fixed {
    if moon.size == 0 || planet_size == 0 {
        return Fixed::ZERO;
    }
    let class = climate_class(tables, moon, species);
    let class = usize::from(class.saturating_sub(mods.class_shift).max(1));
    let floor = Fixed::ONE + mods.min_max_pop;
    let total = moon.regions.iter().fold(Fixed::ZERO, |a, r| {
        let eco = ecosystem_mult(tables, r.ecosystem);
        a + cap(tables, moon, class, lifestyle, mods.max_pop, eco, floor)
    });
    total.div_int(i64::from(planet_size))
}

/// Region slot 15 (`0x6bc420`): what a region of a planet holds for a
/// species: the planet's own figure ([`planet_share`]) plus each of its
/// moons' ([`moon_share`], planet slot `0x2b4`, `0x699e80`). Every
/// region of a planet has the same limit.
pub fn region_limit(
    tables: &PopulationTables,
    body: &Body,
    moons: &[Body],
    species: &SpeciesHabitability,
    lifestyle: Lifestyle,
    mods: CapModifiers,
) -> Fixed {
    moons.iter().fold(
        planet_share(tables, body, species, lifestyle, mods),
        |a, m| a + moon_share(tables, m, body.size, species, lifestyle, mods),
    )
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
/// when under 1, then the modifiers; `delta = rate × (limit - pop) / L'
/// × (pop + L' - limit)` where `L' = limit + limit / 10`. Starving (food
/// under 0.5): `rate = (max + min - rate) × (food - 0.5) × 2 × 5`, then
/// the modifiers; `delta = rate × (1 - (limit - pop) / L') × (pop + L' -
/// limit)`. So a fed population stops growing at the limit itself.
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
        share(rate * (limit - pop))
    } else {
        let span = tables.growth_rate[9] + tables.growth_rate[1] - rate;
        rate = span * (food - half) * Fixed::from_int(2) * Fixed::from_int(STARVATION_FACTOR);
        rate = (rate + mods.add) * mods.mult;
        rate * (Fixed::ONE - share(limit - pop))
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
    use crate::system::Region;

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
            look: None,
            terraformed: None,
            destroyed: false,
            regions: (0..size)
                .map(|_| Region {
                    holder: None,
                    terrain: 0,
                    ecosystem: density,
                    population: Fixed::ZERO,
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
        let none = CapModifiers::default();
        // Paradise keeps its own multiplier on the planet itself, and the
        // regions' ecosystems do not count: 4 × 1.5 = 6 per region.
        let b = body(50, 50, 4, 0);
        let l = planet_share(&t, &b, &s, Lifestyle::Surface, none);
        assert!(near(l, 6), "{l}");
        // Subterranean adds 1 before the multiplier: 5 × 1.5.
        let l = planet_share(&t, &b, &s, Lifestyle::Subterranean, none);
        assert!((l - Fixed::from_ratio(15, 2).unwrap()).abs() < Fixed::from_raw(16));
        // `MaxPop` adds before and multiplies after.
        let more = CapModifiers {
            max_pop: Fixed::from_int(2),
            max_pop_mult: Fixed::from_int(2),
            ..none
        };
        let l = planet_share(&t, &b, &s, Lifestyle::Surface, more);
        assert!(near(l, 18), "{l}");
        // A region holds at least 1.
        let poor = body(100, 100, 4, -3);
        let l = planet_share(&t, &poor, &s, Lifestyle::Surface, none);
        assert_eq!(l, Fixed::ONE);
    }

    #[test]
    fn moons_add_their_share() {
        let t = tables();
        let s = species(50, 50);
        let near = |l: Fixed, v: i64| (l - Fixed::from_int(v)).abs() < Fixed::from_raw(16);
        let none = CapModifiers::default();
        let planet = body(50, 50, 4, 0);
        // A moon counts as Sweet Spot at best and by its regions'
        // ecosystems: 2 regions × (4 × 1.25 × 0.8) = 8, shared between
        // the planet's 4 regions.
        let moon = body(50, 50, 2, 0);
        let l = moon_share(&t, &moon, planet.size, &s, Lifestyle::Surface, none);
        assert!(near(l, 2), "{l}");
        // A barren moon still gives 1 for each of its regions.
        let rock = body(100, 100, 2, -3);
        let share = moon_share(&t, &rock, planet.size, &s, Lifestyle::Surface, none);
        assert_eq!(share, Fixed::from_ratio(1, 2).unwrap());
        let moons = [moon, rock];
        let l = region_limit(&t, &planet, &moons, &s, Lifestyle::Surface, none);
        assert!(
            (l - Fixed::from_ratio(17, 2).unwrap()).abs() < Fixed::from_raw(32),
            "{l}"
        );
        // The empire's terraforming level lifts a moon's class.
        let far = body(56, 55, 2, 0);
        let shifted = CapModifiers {
            class_shift: 1,
            ..none
        };
        assert!(
            moon_share(&t, &far, 4, &s, Lifestyle::Surface, shifted)
                > moon_share(&t, &far, 4, &s, Lifestyle::Surface, none)
        );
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
        // Growth slows near the limit, stops at it and turns negative
        // past it.
        assert!(g(9, Fixed::ONE).delta < fed.delta);
        assert_eq!(g(10, Fixed::ONE).delta, Fixed::ZERO);
        assert!(g(12, Fixed::ONE).delta < Fixed::ZERO);
        assert_eq!(g(0, Fixed::ONE), Growth::default());
    }
}
