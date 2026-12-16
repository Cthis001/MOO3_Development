//! A planet's value to its owner (planet `+0x168`, `0x6a79e0`), which the
//! economy turn works out for every owned planet and the AI reads: the
//! military's garrisons, the capital's move and the war losses. See
//! `docs/reverse-engineering/ai.md`, "The planet's value".

use moo3_core::{EmpireId, Fixed};

use crate::fleet::HullKind;
use crate::state::GameState;
use crate::system::Planet;

/// The four parts of a planet's value, each with its own cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlanetValue {
    /// Economy areas up to date (`0x6a6cf0`), at most 350.
    pub areas: u32,
    /// How full it is of people (`0x6a72c0`), at most 200.
    pub people: u32,
    /// How fertile its regions are for its people (`0x6a7030`), at most
    /// 300.
    pub land: u32,
    /// Its defences (`0x6a76f0`), at most 150.
    pub defence: u32,
}

impl PlanetValue {
    pub fn total(&self) -> u32 {
        self.areas + self.people + self.land + self.defence
    }
}

/// Each fertility level's share of the land score (`0x92a2a3`, levels 0
/// to 9).
fn fertility_share(level: usize) -> Fixed {
    const TENTHS: [i64; 10] = [0, 0, 1, 2, 3, 4, 6, 8, 10, 10];
    Fixed::from_ratio(TENTHS[level.min(9)], 10).unwrap_or(Fixed::ZERO)
}

/// The economy areas score (`0x6a6cf0`). When every region's two general
/// areas are built, each that is up to date counts 1 (its cost, the sum
/// of its technologies' `Cost`, divided by the cost of every technology
/// of its kind the empire knows, truncated); otherwise none counts. The
/// port's areas always use the empire's best technologies, so every
/// built area is up to date.
fn areas_score(planet: &Planet) -> u32 {
    let regions = &planet.body.regions;
    let built: usize = regions
        .iter()
        .map(|r| r.areas.0[..2].iter().flatten().count())
        .sum();
    if regions.is_empty() || built < 2 * regions.len() {
        return 0;
    }
    u32::try_from(built).unwrap_or(u32::MAX).min(350)
}

/// The people score (`0x6a72c0`, with the summary of planet slot
/// `0x2b8`, `0x695b60`): `cap` is the sum of the regions' population
/// limits for the planet's people, `pop` their number, at most `cap`.
/// Below three quarters of the cap it is `150 x pop / (3/4 cap)`; up to
/// 85% of it `150 + 50 x (pop - 3/4) / (85% - 3/4)`; above, `400 x (pop -
/// 85%) / 85%`, all truncated and at most 200.
pub fn people_score(pop: Fixed, cap: Fixed) -> u32 {
    let pop = pop.min(cap);
    let high = (cap * Fixed::from_int(85)).div_int(100);
    let low = (cap * Fixed::from_int(3)).div_int(4);
    let score = if pop >= high {
        (pop - high)
            .checked_div(high)
            .map_or(0, |r| (r * Fixed::from_int(400)).trunc())
    } else if pop > Fixed::ZERO {
        let r = pop.checked_div(low).unwrap_or(Fixed::ZERO);
        if r < Fixed::ONE {
            (r * Fixed::from_int(150)).trunc()
        } else {
            let span = high - low;
            150 + (pop - low)
                .checked_div(span)
                .map_or(0, |r| (r * Fixed::from_int(50)).trunc())
        }
    } else {
        0
    };
    u32::try_from(score.clamp(0, 200)).unwrap_or(0)
}

/// The land score (`0x6a7030`): each region's fertility level for the
/// planet's people (region slot 7, `0x6bc3c0`: the population tables'
/// `FertilityLevel` for its ecosystem and the planet's climate class)
/// gives its share of `300 / regions`. The sum loses up to 50 for what
/// cleaning up the planet's pollution costs (`0x1f8`) beyond its money
/// after upkeep (`0x1f4`), and is truncated.
fn land_score(
    tables: &moo3_data::rules::PopulationTables,
    planet: &Planet,
    class: u8,
    building: i64,
) -> u32 {
    let n = planet.body.regions.len();
    if n == 0 {
        return 0;
    }
    let each = Fixed::ONE.div_int(n as i64) * Fixed::from_int(300);
    let class = usize::from(class.min(7));
    let total = planet.body.regions.iter().fold(Fixed::ZERO, |a, r| {
        let d = (i64::from(r.ecosystem) + 2).clamp(0, 4) as usize;
        let level = usize::from(tables.fertility[d][class]);
        a + fertility_share(level) * each
    });
    let over = unpaid_clean_up(&planet.budget, planet.economy.gross_product, building);
    let total = total - Fixed::from_int(over);
    u32::try_from(total.trunc().clamp(0, 300)).unwrap_or(0)
}

/// What cleaning up after `building` AU of building costs beyond the
/// money left after the first three categories' upkeep, 0 to 50.
fn unpaid_clean_up(b: &crate::spending::Budget, gross_product: i64, building: i64) -> i64 {
    let cost = b.pollution.cost(building);
    if cost <= 0 {
        return 0;
    }
    let upkeep: i64 = b.upkeep[1..=3].iter().sum();
    let money = crate::spending::available(b, gross_product) - upkeep;
    (cost - money.max(0)).clamp(0, 50)
}

/// The defence score (`0x6a76f0`), the sum of four parts, at most 150:
///
/// * the owner's units on the planet over three per region, times 30;
/// * its missile, fire and fighter bases over `ceil(2.5 x regions)`, at
///   most 1, times 50 (planetary buildings are not ported: 0);
/// * the ships at the planet over three per race living there plus
///   three, at most 1, times 70 (here the owner's base designs at the
///   star);
/// * `0.75 x` the largest hull the empire can build (truncated) times
///   that same three per race plus three, at most 70.
fn defence_score(units: i64, regions: usize, races: i64, ships: i64, max_hull: i64) -> u32 {
    let room = 3 * races + 3;
    let mut score = 0;
    if units != 0 && regions > 0 {
        let per = Fixed::from_int(units)
            .checked_div(Fixed::from_int(3 * regions as i64))
            .unwrap_or(Fixed::ZERO);
        score += (per * Fixed::from_int(30)).trunc();
    }
    let bases = 0;
    score += 50 * bases;
    let share = if ships != 0 {
        Fixed::from_int(ships)
            .checked_div(Fixed::from_int(room))
            .unwrap_or(Fixed::ZERO)
            .min(Fixed::ONE)
    } else {
        Fixed::ZERO
    };
    score += (share * Fixed::from_int(70)).trunc();
    let hull = (Fixed::from_int(3).div_int(4) * Fixed::from_int(max_hull)).trunc();
    score += (hull * room).clamp(0, 70);
    u32::try_from(score.clamp(0, 150)).unwrap_or(0)
}

/// The value of the planet at `orbit` of `star` to its owner, worked out
/// from the game as it stands (the original keeps the figure from its
/// last economy turn). 0 for a planet with no owner. For many planets,
/// use one [`Valuer`].
pub fn planet_value(state: &GameState, star: usize, planet: &Planet) -> PlanetValue {
    Valuer::new(state).value(star, planet)
}

/// What a planet is worth to any empire, as goods in a message (planet
/// slot 282, `0x6a7a70`):
///
/// * each region's worth to it ([`region_worth`]);
/// * the `Cost` of the planet's own buildings, times its owner's Heavy
///   Foot of Government;
/// * 3 times its gross product and 10 times the research and industry it
///   makes, times 1.5 with a planet of the empire's in the same system,
///   1.25 with one a star lane away, and a tenth less for each lane past
///   the second, a tenth at least.
pub fn worth_to(state: &GameState, star: usize, planet: &Planet, empire: EmpireId) -> Fixed {
    let (Some(rules), Some(e)) = (state.races.as_deref(), state.empire(empire)) else {
        return Fixed::ZERO;
    };
    let owner = planet.owner.and_then(|o| state.empire(o));
    let living = owner.and_then(|o| rules.race_for(o.id, o.race));
    let living = living.map(|i| crate::migration::people_of(&i));
    let mut sum = region_worth(rules, e, planet, living);
    let cost = crate::planet_buildings::costs(&rules.research, &planet.buildings);
    sum += cost * owner.map_or(Fixed::ONE, |o| o.heavy_foot);
    let l = &planet.economy;
    let makes =
        Fixed::from_int(3 * l.gross_product) + (l.research + l.industry) * Fixed::from_int(10);
    sum + makes * nearness(lanes_to(state, star, empire))
}

/// What the regions are worth to `e` (region slot 88, `0x6bd690`). A
/// region of another species counts the squares of its population limit,
/// of 300 times its growth rate less 2, of the food a full farm gives
/// plus 1 and of the minerals a full mine gives, for its own people under
/// the empire's technologies, times their gravity efficiency; and its
/// people. A region of the empire's own species should count more, but
/// counts only its people times 1.7, or 1.2 of another race: the original
/// puts that in place of the rest. An empty region goes as the empire's
/// own, so it counts nothing. `owner` is the planet's owner's own people.
fn region_worth(
    rules: &crate::homeworld::RaceRules,
    e: &crate::empire::Empire,
    planet: &Planet,
    owner: Option<crate::system::People>,
) -> Fixed {
    use crate::modifiers::{fixed_from_f64, Modifiers, Tag};
    let Some(info) = rules.race_for(e.id, e.race) else {
        return Fixed::ZERO;
    };
    let me = crate::migration::people_of(&info);
    let mut effects = e.effects();
    effects.extend(crate::specials::planet_effects(planet));
    // Each foreign people's figures for every region, once asked for.
    let mut seen: Vec<(crate::system::People, Vec<Fixed>)> = Vec::new();
    let mut sum = Fixed::ZERO;
    for (i, r) in planet.body.regions.iter().enumerate() {
        if r.population <= Fixed::ZERO {
            continue;
        }
        let who = r.others().or(owner).unwrap_or(me);
        if who.species == me.species {
            let more = if who.race == me.race { 1.7 } else { 1.2 };
            sum += r.population * fixed_from_f64(more);
            continue;
        }
        sum += r.population;
        if !seen.iter().any(|s| s.0 == who) {
            let Some(people) = rules.people(who) else {
                continue;
            };
            let mods: Modifiers = people.modifiers(&effects);
            let grow = Tag::new("mPopGrow");
            let (mult, add) = (mods.mul(grow), mods.add(grow));
            let (regions, gravity) =
                crate::homeworld::colony_regions(rules, &people, &mods, planet);
            let figures = regions.iter().map(|c| {
                let rate = rules.population.growth_rate.get(c.fertility);
                let rate = rate.copied().unwrap_or(Fixed::ZERO) * mult + add;
                let growth = rate * Fixed::from_int(300) - Fixed::from_int(2);
                let food = c.food + Fixed::ONE;
                let mut food = food * food;
                let mut minerals = c.minerals * c.minerals;
                match who.species {
                    2 => minerals += minerals,
                    3 => {
                        food = food.div_int(2);
                        minerals += minerals.div_int(2);
                    }
                    _ => {}
                }
                (c.limit * c.limit + growth * growth + food + minerals) * gravity
            });
            seen.push((who, figures.collect()));
        }
        if let Some((_, figures)) = seen.iter().find(|s| s.0 == who) {
            sum += figures.get(i).copied().unwrap_or(Fixed::ZERO);
        }
    }
    sum
}

/// How many star lanes it is from a star to the nearest with a planet of
/// the empire's (`0x6a7dd0`), 255 when there is no way.
fn lanes_to(state: &GameState, star: usize, empire: EmpireId) -> i64 {
    let systems = &state.galaxy.systems;
    let mut steps: Vec<Option<i64>> = vec![None; systems.len()];
    let mut queue = std::collections::VecDeque::from([star]);
    if let Some(s) = steps.get_mut(star) {
        *s = Some(0);
    }
    while let Some(at) = queue.pop_front() {
        let d = steps.get(at).copied().flatten().unwrap_or(0);
        let system = systems.get(at).and_then(Option::as_ref);
        if system.is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(empire))) {
            return d;
        }
        for l in &state.galaxy.lanes {
            let (a, b) = (l.from.0 as usize, l.to.0 as usize);
            let to = match at {
                _ if a == at => b,
                _ if b == at => a,
                _ => continue,
            };
            if let Some(s @ None) = steps.get_mut(to) {
                *s = Some(d + 1);
                queue.push_back(to);
            }
        }
    }
    255
}

/// The share of what a planet makes that counts, by the lanes to it.
fn nearness(lanes: i64) -> Fixed {
    let tenth = crate::modifiers::fixed_from_f64(0.1);
    match lanes {
        0 => crate::modifiers::fixed_from_f64(1.5),
        1 => crate::modifiers::fixed_from_f64(1.25),
        n => {
            let left = Fixed::ONE - tenth * Fixed::from_int(n - 2);
            if left > Fixed::ZERO {
                left
            } else {
                tenth
            }
        }
    }
}

/// Works out planets' values in one state, keeping what every planet of
/// an owner shares: the orbital ships at each star (counted in one pass
/// over the ships), and each empire's effects and largest hull.
pub struct Valuer<'a> {
    state: &'a GameState,
    /// Orbital ships by owner and star.
    orbitals: std::collections::BTreeMap<(u32, usize), i64>,
    /// By the empire's place in `state.empires`: its effects and largest
    /// hull, once asked for.
    empires: Vec<std::cell::OnceCell<(Vec<crate::modifiers::Entry>, i64)>>,
}

impl<'a> Valuer<'a> {
    pub fn new(state: &'a GameState) -> Valuer<'a> {
        let mut orbitals = std::collections::BTreeMap::new();
        for s in state.fleets.ships.iter().filter(|s| !s.gone) {
            let orbital = state.empire(s.owner).is_some_and(|e| {
                e.designs
                    .get(usize::from(s.design))
                    .is_some_and(|d| d.kind == HullKind::Orbital)
            });
            if orbital {
                *orbitals.entry((s.owner.0, s.star.0 as usize)).or_insert(0) += 1;
            }
        }
        Valuer {
            state,
            orbitals,
            empires: state.empires.iter().map(|_| Default::default()).collect(),
        }
    }

    pub fn value(&self, star: usize, planet: &Planet) -> PlanetValue {
        let state = self.state;
        let Some(owner) = planet.owner else {
            return PlanetValue::default();
        };
        let Some(races) = state.races.as_deref() else {
            return PlanetValue::default();
        };
        // As `GameState::empire` finds it.
        let i = owner.0 as usize;
        let Some(e) = state.empires.get(i).filter(|e| e.id == owner) else {
            return PlanetValue::default();
        };
        let Some(info) = races.race_for(e.id, e.race) else {
            return PlanetValue::default();
        };
        let (effects, max_hull) = match self.empires.get(i) {
            Some(cell) => cell.get_or_init(|| (e.effects(), e.tech.max_hull(&races.research))),
            None => return PlanetValue::default(),
        };
        let tables = &races.population;
        let class = crate::population::climate_class(tables, &planet.body, info.habitability);
        let pop = planet
            .body
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a + r.population);
        let lives = pop > Fixed::ZERO;
        let people = if lives {
            let mut mods = info.modifiers(effects);
            mods.0.extend(planet.event_effects.iter().copied());
            mods.0.extend(crate::specials::planet_effects(planet));
            let cap = info
                .region_limits(tables, planet, &mods)
                .into_iter()
                .fold(Fixed::ZERO, |a, l| a + l);
            people_score(pop, cap)
        } else {
            0
        };
        // Empire-wide effects set the price level of its industry.
        let level = info
            .modifiers(effects)
            .add(crate::modifiers::Tag::new("OverProd"));
        let building = crate::spending::planned_building(
            &races.dea.overdrive_production,
            usize::try_from(level.round()).unwrap_or(0),
            planet,
            None,
            &planet.budget.pollution,
        );
        let units = units_of(planet, owner);
        let ships = self.orbitals.get(&(owner.0, star)).copied().unwrap_or(0);
        PlanetValue {
            areas: areas_score(planet),
            people,
            land: land_score(tables, planet, class, building),
            defence: defence_score(
                units,
                planet.body.regions.len(),
                i64::from(lives),
                ships,
                *max_hull,
            ),
        }
    }
}

/// The owner's units on the planet (planet slot `0x3a0`, `0x6a1770`).
fn units_of(planet: &Planet, owner: EmpireId) -> i64 {
    planet
        .troops
        .iter()
        .filter(|f| f.empire == owner)
        .map(|f| f.units.len() as i64)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64) -> Fixed {
        Fixed::from_int(n)
    }

    #[test]
    fn people_score_rises_then_drops_past_85_percent() {
        assert_eq!(people_score(f(0), f(100)), 0);
        // 30 / 75 is a hair under 0.4 in fixed point.
        assert_eq!(people_score(f(30), f(100)), 59);
        assert_eq!(people_score(f(80), f(100)), 175);
        assert_eq!(people_score(f(85), f(100)), 0);
        assert_eq!(people_score(f(100), f(100)), 70);
        assert_eq!(people_score(f(150), f(100)), 70);
    }

    #[test]
    fn what_a_planet_makes_counts_less_the_farther_it_is() {
        let tenths = |n| crate::modifiers::fixed_from_f64(f64::from(n) / 10.0);
        assert_eq!(nearness(0), tenths(15));
        assert_eq!(nearness(1), crate::modifiers::fixed_from_f64(1.25));
        assert_eq!(nearness(2), Fixed::ONE);
        assert!((nearness(7) - tenths(5)).raw().abs() < 10);
        assert_eq!(nearness(13), tenths(1));
        assert_eq!(nearness(255), tenths(1));
    }

    #[test]
    fn defence_counts_troops_ships_and_hulls() {
        // No troops, no ships, hull 4 with one race: 3 x 6 = 18.
        assert_eq!(defence_score(0, 3, 1, 0, 4), 18);
        // Nine units over three regions: 30 more; three ships of six: 35.
        assert_eq!(defence_score(9, 3, 1, 3, 4), 18 + 30 + 35);
        // Capped at 150.
        assert_eq!(defence_score(90, 3, 1, 30, 20), 150);
    }

    #[test]
    fn pollution_it_cannot_pay_for_costs_land() {
        let mut b = crate::spending::Budget {
            income: 100,
            upkeep: [9, 10, 10, 10, 9],
            ..Default::default()
        };
        assert_eq!(unpaid_clean_up(&b, 1000, 0), 0);
        // Upkeep leaves 70.
        b.pollution.unpaid = 60;
        assert_eq!(unpaid_clean_up(&b, 1000, 0), 0);
        assert_eq!(unpaid_clean_up(&b, 1000, 30), 20);
        b.pollution.unpaid = 900;
        assert_eq!(unpaid_clean_up(&b, 1000, 0), 50);
    }
}
