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
    /// Economy areas up to date (`0x6a6cf0`), a point each and at most 350. In
    /// a game of the original's always 0 (original bug 233).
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

/// What every building an empire knows for each kind of economy area costs
/// (`0x6a6cf0`), by the kind's code; spaceports are left out.
type AreaCosts = [i64; 9];

fn area_costs(
    rules: &crate::research::ResearchRules,
    tech: &crate::research::Research,
) -> AreaCosts {
    use crate::planet_buildings::Place;
    let mut out = AreaCosts::default();
    for (rule, app) in rules.applications.iter().zip(&tech.apps) {
        let known = app
            .project
            .is_some_and(|p| p.state == crate::projects::state::COMPLETE);
        if let (true, Some(Place::Area(kind))) = (known, rule.building.place) {
            if kind != crate::economy::AreaKind::Spaceport {
                out[usize::from(kind.code())] += rule.cost.map_or(0, |c| c.trunc());
            }
        }
    }
    out
}

/// The economy areas score (`0x6a6cf0`). When every region's two general
/// areas are built, each adds what its own buildings cost over what all its
/// kind's that the empire knows do (`costs`), truncated. Otherwise none counts.
///
/// An area's own cost (`0x66a6f0`) is the `+` and `-` entries of its buildings'
/// `Cost` (`0x418260`), and every `Cost` in the game's data is an `=`: in the
/// original no area ever adds anything (original bug 233). `by_price` is the rule
/// of version 1.3 (`GameState::full_areas_count`), which adds the `=` entries:
/// 1 for an area with every building known.
fn areas_score(
    rules: &crate::research::ResearchRules,
    costs: &AreaCosts,
    planet: &Planet,
    by_price: bool,
) -> u32 {
    use crate::planet_buildings::with_buildings;
    let none = crate::modifiers::Modifiers::default();
    let cost = |buildings: &[crate::modifiers::Tag]| match by_price {
        true => crate::planet_buildings::costs(rules, buildings),
        false => with_buildings(rules, &none, buildings).add(crate::modifiers::Tag::new("Cost")),
    };
    let regions = &planet.body.regions;
    let areas = || {
        let of = |r| -> [_; 2] {
            let r: &crate::system::Region = r;
            [0, 1].map(|s| r.areas.0[s].map(|k| (k, &r.area_buildings[s])))
        };
        regions.iter().flat_map(of).flatten()
    };
    if regions.is_empty() || areas().count() < 2 * regions.len() {
        return 0;
    }
    let score: i64 = areas()
        .map(|(kind, buildings)| {
            let own = cost(buildings);
            match costs[usize::from(kind.code())] {
                0 => 0,
                all => own.trunc() / all,
            }
        })
        .sum();
    score.clamp(0, 350) as u32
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
/// people in it, or in an empty region most of the planet's (region slot 7,
/// `0x6bc3c0`: the population tables' `FertilityLevel` for its ecosystem
/// and the planet's climate class for them, in `classes`),
/// gives its share of `300 / regions`. The sum loses up to 50 for what
/// cleaning up the planet's pollution costs (`0x1f8`) beyond its money
/// after upkeep (`0x1f4`), and is truncated.
fn land_score(
    tables: &moo3_data::rules::PopulationTables,
    planet: &Planet,
    classes: &[u8],
    building: i64,
) -> u32 {
    let n = planet.body.regions.len();
    if n == 0 {
        return 0;
    }
    let each = Fixed::ONE.div_int(n as i64) * Fixed::from_int(300);
    let regions = planet.body.regions.iter().zip(classes);
    let total = regions.fold(Fixed::ZERO, |a, (r, class)| {
        let d = (i64::from(r.ecosystem) + 2).clamp(0, 4) as usize;
        let level = usize::from(tables.fertility[d][usize::from(*class.min(&7))]);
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
/// * its missile, fire and fighter bases ([`bases_of`]) over
///   `ceil(2.5 x regions)`, at most 1, times 50;
/// * the ships at the planet over its places for them (planet slot
///   `0x278`), three and three per moon, at most 1, times 70 (here the owner's base designs at the
///   star);
/// * `0.75 x` the largest hull the empire can build (truncated) times
///   those same places, at most 70.
fn defence_score(
    units: i64,
    bases: i64,
    regions: usize,
    moons: usize,
    ships: i64,
    max_hull: i64,
) -> u32 {
    let room = 3 * moons as i64 + 3;
    let mut score = 0;
    if units != 0 && regions > 0 {
        let per = Fixed::from_int(units)
            .checked_div(Fixed::from_int(3 * regions as i64))
            .unwrap_or(Fixed::ZERO);
        score += (per * Fixed::from_int(30)).trunc();
    }
    let places = (5 * regions as i64 + 1) / 2;
    if places > 0 {
        let share = Fixed::from_int(bases).div_int(places).min(Fixed::ONE);
        score += (share * Fixed::from_int(50)).trunc();
    }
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

/// A planet's value as its last turn left it, which the rings round its
/// pictures show (planet slot `0x45c`, `0x6a6cd0`). A planet that lost its
/// owner keeps its last one, natives have 0. Until a turn has kept one
/// ([`crate::classes::Standing::worth`]) it is worked out as things stand.
pub fn kept_value(state: &GameState, star: usize, planet: &Planet) -> u32 {
    let kept = planet.standing.worth;
    kept.unwrap_or_else(|| planet_value(state, star, planet).total())
}

/// What a planet is worth to any empire, as goods in a message (planet
/// slot 282, `0x6a7a70`):
///
/// * each region's worth to it ([`region_worth`]);
/// * the `Cost` of the planet's own buildings, times its owner's Heavy
///   Foot of Government;
/// * 3 times its gross product and 10 times the research and industry it
///   makes, times 1.5 with a system of the empire's at the same star,
///   1.25 with one a star lane away, and a tenth less for each lane past
///   the second, a tenth at least.
pub fn worth_to(state: &GameState, star: usize, planet: &Planet, empire: EmpireId) -> Fixed {
    let (Some(rules), Some(e)) = (state.races.as_deref(), state.empire(empire)) else {
        return Fixed::ZERO;
    };
    let owner = planet.owner.and_then(|o| state.empire(o));
    let living = owner.and_then(|o| rules.race_for(o.id, o.race));
    let living = living.map(|i| crate::migration::people_of(&i));
    let mut sum = region_worth(rules, e, planet, living, state.weighs_trades());
    let cost = crate::planet_buildings::costs(&rules.research, &planet.buildings);
    sum += cost * owner.map_or(Fixed::ONE, |o| o.heavy_foot);
    let l = &planet.economy;
    let makes =
        Fixed::from_int(3 * l.gross_product) + (l.research + l.industry) * Fixed::from_int(10);
    let lanes = if state.past.gifts_cost_giver {
        steps_to(&state.galaxy, star, &owned(&state.galaxy, empire))
    } else {
        lanes_to(&state.galaxy, star, empire, &e.systems)
    };
    sum + makes * nearness(lanes)
}

/// What the regions are worth to `e` (region slot 88, `0x6bd690`). A
/// region of another species counts the squares of its population limit,
/// of 300 times its growth rate less 2, of the food a full farm gives
/// plus 1 and of the minerals a full mine gives, for its own people under
/// the empire's technologies, times their gravity efficiency; and its
/// people. A region of the empire's own species should count more, but
/// counts only its people times 1.7, or 1.2 of another race: the original
/// puts that in place of the rest. With `own_land`, as in version 1.3
/// ([`GameState::weighs_trades`]), it counts both. An empty region goes as the
/// empire's own, so it counts nothing. `owner` is the planet's owner's own people.
fn region_worth(
    rules: &crate::homeworld::RaceRules,
    e: &crate::empire::Empire,
    planet: &Planet,
    owner: Option<crate::system::People>,
    own_land: bool,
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
            if !own_land {
                continue;
            }
        } else {
            sum += r.population;
        }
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

/// How many star lanes it is from a star to the nearest with a system of
/// the empire's (`0x6a7dd0`, star slot 29), 255 when there is no way. One
/// it has lost counts too: its system object stays in the empire's list
/// (`lost`, [`crate::Empire::systems`]).
fn lanes_to(
    galaxy: &crate::galaxy::Galaxy,
    star: usize,
    empire: EmpireId,
    lost: &[moo3_core::StarId],
) -> i64 {
    let mut own = crate::trade_stars::systems_of(galaxy, empire);
    own.extend(lost);
    steps_to(galaxy, star, &own)
}

/// The stars with a planet of the empire's, all that counted until #558
/// ([`crate::PastRules::gifts_cost_giver`]).
fn owned(galaxy: &crate::galaxy::Galaxy, empire: EmpireId) -> Vec<moo3_core::StarId> {
    let systems = galaxy.systems.iter().enumerate();
    systems
        .filter(|(_, s)| {
            let mut planets = s.iter().flat_map(|s| &s.planets);
            planets.any(|p| p.owner == Some(empire))
        })
        .map(|(i, _)| moo3_core::StarId(i as u32))
        .collect()
}

/// How many star lanes it is from a star to the nearest of `own`, 255 when
/// there is no way.
fn steps_to(galaxy: &crate::galaxy::Galaxy, star: usize, own: &[moo3_core::StarId]) -> i64 {
    let mut steps: Vec<Option<i64>> = vec![None; galaxy.systems.len()];
    let mut queue = std::collections::VecDeque::from([star]);
    if let Some(s) = steps.get_mut(star) {
        *s = Some(0);
    }
    while let Some(at) = queue.pop_front() {
        let d = steps.get(at).copied().flatten().unwrap_or(0);
        if own.iter().any(|s| s.0 as usize == at) {
            return d;
        }
        for l in &galaxy.lanes {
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
    orbitals: crate::fleet::Stations,
    /// By the empire's place in `state.empires`: its effects, largest
    /// hull and what its buildings for economy areas cost, once asked for.
    empires: Vec<std::cell::OnceCell<(Vec<crate::modifiers::Entry>, i64, AreaCosts)>>,
}

impl<'a> Valuer<'a> {
    pub fn new(state: &'a GameState) -> Valuer<'a> {
        let mut orbitals = crate::fleet::Stations::default();
        for s in state.fleets.ships.iter().filter(|s| !s.gone) {
            let orbital = state.empire(s.owner).is_some_and(|e| {
                e.designs
                    .get(usize::from(s.design))
                    .is_some_and(|d| d.kind == HullKind::Orbital)
            });
            if orbital {
                orbitals.add(s, 1);
            }
        }
        Valuer {
            state,
            orbitals,
            empires: state.empires.iter().map(|_| Default::default()).collect(),
        }
    }

    /// What the turn rules go by: the planet's value as its last turn left it
    /// ([`kept_value`]), not as things stand. Only the planet's own turn
    /// (`0x69912f`) and a technology captured with it (`0x595cec`) work it out.
    pub fn kept(&self, star: usize, planet: &Planet) -> u32 {
        let kept = planet.standing.worth;
        kept.filter(|_| !self.state.past.worth_anew)
            .unwrap_or_else(|| self.value(star, planet).total())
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
        let (effects, max_hull, costs) = match self.empires.get(i) {
            Some(cell) => cell.get_or_init(|| {
                let rules = &races.research;
                (
                    e.effects(),
                    e.tech.max_hull(rules),
                    area_costs(rules, &e.tech),
                )
            }),
            None => return PlanetValue::default(),
        };
        let tables = &races.population;
        let regions = &planet.body.regions;
        let pop = regions.iter().fold(Fixed::ZERO, |a, r| a + r.population);
        let lives = pop > Fixed::ZERO;
        // Who lives in each region: an empty one goes as the people most of
        // the planet is.
        let own = crate::migration::people_of(&info);
        let most = most_people(planet, own);
        let mut seen: Vec<(crate::system::People, u8, Vec<Fixed>)> = Vec::new();
        let mut cap = Fixed::ZERO;
        let mut classes = Vec::with_capacity(regions.len());
        for (i, r) in regions.iter().enumerate() {
            let who = match r.population > Fixed::ZERO {
                true => r.others().unwrap_or(own),
                false => most,
            };
            let at = seen.iter().position(|s| s.0 == who).or_else(|| {
                let people = if who == own {
                    races.race_for(e.id, e.race)
                } else {
                    races.people(who)
                }?;
                let asker = people.modifiers(effects);
                let mut mods = asker.clone();
                mods.0.extend(planet.event_effects.iter().copied());
                mods.0.extend(crate::specials::planet_effects(planet));
                let class =
                    crate::population::climate_class(tables, &planet.body, people.habitability);
                seen.push((
                    who,
                    class,
                    people.region_limits(races, planet, &mods, &asker),
                ));
                Some(seen.len() - 1)
            });
            let (class, limit) = at.map_or((7, Fixed::ZERO), |at| {
                (
                    seen[at].1,
                    seen[at].2.get(i).copied().unwrap_or(Fixed::ZERO),
                )
            });
            classes.push(class);
            cap += limit;
        }
        let people = if lives { people_score(pop, cap) } else { 0 };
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
        let at = moo3_core::StarId(star as u32);
        let ships = self.orbitals.at(owner, at, planet.orbit);
        PlanetValue {
            areas: areas_score(&races.research, costs, planet, state.full_areas_count()),
            people,
            land: land_score(tables, planet, &classes, building),
            defence: defence_score(
                units,
                bases(&races.research, planet).iter().sum(),
                planet.body.regions.len(),
                planet.moons.len(),
                ships,
                *max_hull,
            ),
        }
    }
}

/// The people most of the planet is (`0x695b60`), `own` being its owner's.
fn most_people(planet: &Planet, own: crate::system::People) -> crate::system::People {
    let mut sums: Vec<(crate::system::People, Fixed)> = Vec::new();
    for r in &planet.body.regions {
        if r.population <= Fixed::ZERO {
            continue;
        }
        let who = r.others().unwrap_or(own);
        match sums.iter_mut().find(|s| s.0 == who) {
            Some(s) => s.1 += r.population,
            None => sums.push((who, r.population)),
        }
    }
    let mut best = (own, Fixed::ZERO);
    for s in sums {
        if s.1 > best.1 {
            best = s;
        }
    }
    best.0
}

/// The planet's missile, direct fire and fighter bases (planet slot 373,
/// `0x6a3790`, asked for each of the three): its buildings whose technology
/// has the value, each counted once whatever the value is.
pub fn bases(rules: &crate::research::ResearchRules, planet: &Planet) -> [i64; 3] {
    let has = |tag: &str| {
        let t = crate::modifiers::Tag::new(tag);
        planet
            .buildings
            .iter()
            .filter(|&&b| {
                crate::planet_buildings::values(rules, b)
                    .iter()
                    .any(|v| v.tag == t)
            })
            .count() as i64
    };
    ["MisBase", "FireBase", "FightBas"].map(has)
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
pub(crate) mod tests {
    use super::*;
    use crate::system::Planet;
    use crate::PastRules;
    use moo3_core::StarId;

    pub(crate) const ME: EmpireId = EmpireId(1);
    pub(crate) const OTHER: EmpireId = EmpireId(2);

    /// Two computers' game where [`ME`] has, besides its homeworld, two
    /// planets just like it at stars of their own, which their last turn left
    /// worth `worth`; by today's rules, or with `anew` by those that did not
    /// go by that.
    pub(crate) fn colonies(worth: [u32; 2], anew: bool) -> (GameState, [(StarId, u8); 2]) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let g = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let g = g.game_rules().unwrap();
        let config = crate::GalaxyConfig {
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(crate::RaceRules::new(&g, 2)),
            ..Default::default()
        };
        let setup = |i: u8| crate::EmpireSetup {
            name: format!("E{i}"),
            controller: crate::Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let mut s = GameState::with_empires(4, &config, &[setup(0), setup(1)]);
        s.past = PastRules {
            worth_anew: anew,
            ..Default::default()
        };
        s.diplomacy.relations.push(crate::diplomacy::Relation {
            empires: (ME, OTHER),
            stance: crate::diplomacy::Stance::Neutral,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: Default::default(),
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        });
        let e = s.empire(ME).unwrap();
        let home = planet(&s, (e.home.unwrap(), e.capital.unwrap())).clone();
        let mut at = Vec::new();
        for (i, system) in s.galaxy.systems.iter_mut().enumerate() {
            let Some(system) = system else { continue };
            if at.len() == 2 || system.planets.iter().any(|p| p.owner.is_some()) {
                continue;
            }
            let Some(p) = system.planets.first_mut() else {
                continue;
            };
            let orbit = p.orbit;
            *p = home.clone();
            p.orbit = orbit;
            p.standing.worth = Some(worth[at.len()]);
            at.push((StarId(i as u32), orbit));
        }
        (s, at.try_into().unwrap())
    }

    pub(crate) fn planet(s: &GameState, (star, orbit): (StarId, u8)) -> &Planet {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        system.planets.iter().find(|p| p.orbit == orbit).unwrap()
    }

    /// What the planet is worth as things stand.
    pub(crate) fn now(s: &GameState, at: (StarId, u8)) -> u32 {
        planet_value(s, at.0 .0 as usize, planet(s, at)).total()
    }

    #[test]
    fn a_rule_asks_for_the_value_the_last_turn_left() {
        let (mut s, at) = colonies([7, 900], false);
        let kept = |s: &GameState| at.map(|a| Valuer::new(s).kept(a.0 .0 as usize, planet(s, a)));
        assert_eq!(kept(&s), [7, 900]);
        s.past.worth_anew = true;
        let now = at.map(|a| now(&s, a));
        assert!(!now.contains(&7) && !now.contains(&900), "{now:?}");
        assert_eq!(kept(&s), now);
        // A game's first turn has none to go by.
        s.past.worth_anew = false;
        s.planet_mut(at[0].0, at[0].1).unwrap().standing.worth = None;
        assert_eq!(kept(&s), [now[0], 900]);
    }

    /// An exchange (`0x5b9630`): over 200 a planet is dear to its owner and
    /// is not offered.
    #[test]
    fn an_exchange_goes_by_the_kept_value() {
        let items = |anew| {
            let (s, at) = colonies([200, 201], anew);
            let all = crate::exchange::planets(&s, ME, OTHER, ME);
            at.map(|(star, orbit)| {
                let goods = crate::exchange::Goods::Planet { star, orbit };
                all.iter().find(|i| i.0.goods == goods).unwrap().0.worth[0]
            })
        };
        let plain = |value: i32| {
            let (s, at) = colonies([200, 201], false);
            at.map(|a| {
                let worth = worth_to(&s, a.0 .0 as usize, planet(&s, a), ME).round() as i32;
                2 * (worth + if value > 200 { 3 * value } else { 0 })
            })
        };
        assert_eq!(items(false), [plain(200)[0], plain(201)[1]]);
        let (s, at) = colonies([200, 201], true);
        let worth = at.map(|a| now(&s, a) as i32);
        assert_eq!(items(true), [plain(worth[0])[0], plain(worth[1])[1]]);
    }

    /// The new capital (`0x6a6420`): every hundred counts a point.
    #[test]
    fn a_capital_moves_by_the_kept_value() {
        let moved = |worth, anew| {
            let (mut s, at) = colonies(worth, anew);
            let e = s.empires.iter_mut().find(|e| e.id == ME).unwrap();
            let home = (e.home.take().unwrap(), e.capital.take().unwrap());
            s.planet_mut(home.0, home.1).unwrap().owner = None;
            let to = crate::capital::moves(&s);
            assert_eq!(to.len(), 1);
            at.iter().position(|a| *a == (to[0].1, to[0].2)).unwrap()
        };
        assert_eq!(moved([300, 900], false), 1);
        assert_eq!(moved([900, 300], false), 0);
        assert_eq!(moved([300, 900], true), moved([900, 300], true));
    }

    /// The troops a planet in danger asks for (`0x62a0c0`).
    #[test]
    fn a_garrison_is_asked_for_by_the_kept_value() {
        for anew in [false, true] {
            let (mut s, at) = colonies([700, 300], anew);
            for a in at {
                // Another empire beside it.
                let mut p = planet(&s, a).clone();
                (p.orbit, p.owner) = (99, Some(OTHER));
                let system = s.galaxy.systems[a.0 .0 as usize].as_mut().unwrap();
                system.planets.push(p);
            }
            let mut rng = moo3_core::rng::GameRng::new(1);
            let orders = crate::military_ai::garrison(&s, ME, &[], &mut rng);
            let asked = orders.iter().find_map(|c| match c {
                crate::Command::KeepPosts { new, .. } => Some(new),
                _ => None,
            });
            let want = at.map(|(star, orbit)| {
                let mut posts = asked.unwrap().iter().filter(|(list, _)| *list == 2);
                let post = posts.find(|(_, p)| (p.star, p.orbit) == (star, orbit));
                post.unwrap().1.want
            });
            let worth = if anew {
                at.map(|a| now(&s, a))
            } else {
                [700, 300]
            };
            let by = |i: usize| {
                let regions = planet(&s, at[i]).body.regions.len() as i64;
                Fixed::from_int(2 * (i64::from(worth[i]) * regions / 100))
            };
            assert_eq!(want, [by(0), by(1)], "{anew}");
        }
    }

    /// A planet destroyed is a loss of the kept value, and worth nothing from
    /// then on (`0x6a27a0`, `0x6a2b55`).
    #[test]
    fn a_planet_destroyed_is_lost_at_the_kept_value() {
        for anew in [false, true] {
            let (mut s, at) = colonies([77, 77], anew);
            let worth = if anew { now(&s, at[0]) } else { 77 };
            let mut rng = moo3_core::rng::GameRng::new(1);
            assert!(s.destroy_planet(at[0].0, at[0].1, OTHER, &mut rng));
            assert_eq!(lost(&s), worth as i32);
            let left = if anew { 77 } else { 0 };
            assert_eq!(planet(&s, at[0]).standing.worth, Some(left));
        }
    }

    /// The value of the planets [`ME`] lost to [`OTHER`].
    pub(crate) fn lost(s: &GameState) -> i32 {
        let side = s.diplomacy.relation(ME, OTHER).unwrap().side(ME);
        side.unwrap().losses.planet_value
    }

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

    /// Hapi on KLACKON's turn 200: the Devin have lost all they had there,
    /// and the original still counts it as theirs.
    #[test]
    fn a_lost_system_counts_as_near() {
        let mut g = GameState::new(7, &Default::default()).galaxy;
        let (a, b) = (EmpireId(0), EmpireId(1));
        for (sys, owner) in g.systems.iter_mut().zip([Some(a), None, Some(b)]) {
            let mut planet = crate::zoning::tests::planet(1);
            planet.owner = owner;
            *sys = crate::specials::tests::system(planet);
        }
        let lane = |from, to| crate::lanes::Lane {
            from: moo3_core::StarId(from),
            to: moo3_core::StarId(to),
            level: 0,
        };
        g.lanes = vec![lane(0, 1), lane(1, 2)];
        assert_eq!(lanes_to(&g, 0, a, &[]), 0);
        assert_eq!(lanes_to(&g, 0, b, &[]), 2);
        assert_eq!(lanes_to(&g, 0, b, &[moo3_core::StarId(1)]), 1);
        assert_eq!(steps_to(&g, 0, &owned(&g, b)), 2);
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
        // No troops, no ships, hull 4 and one moon: 3 x 6 = 18.
        assert_eq!(defence_score(0, 0, 3, 1, 0, 4), 18);
        // Nine units over three regions: 30 more; three ships of six: 35.
        assert_eq!(defence_score(9, 0, 3, 1, 3, 4), 18 + 30 + 35);
        // Two bases of the eight three regions have places for: 12 more;
        // more bases than places count no more than full.
        assert_eq!(defence_score(0, 2, 3, 1, 0, 4), 18 + 12);
        assert_eq!(defence_score(0, 9, 3, 1, 0, 4), 18 + 50);
        // Capped at 150.
        assert_eq!(defence_score(90, 0, 3, 1, 30, 20), 150);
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
