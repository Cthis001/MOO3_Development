//! What a planet scraps when it cannot pay its upkeep (`0x6aa1a0`, planet
//! slot 322, called by slot 45 before the planet spends anything). See
//! `docs/reverse-engineering/economy-turn.md`, "Scrapping what cannot be
//! paid for".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x66a030: Area slot 24: remove one building and return its scrap value (Cost x ScrapVal).
// - 0x6aa060: Unpaid upkeep, category 3: areas by kind, u from BaseCost.
// - 0x6db610: Old and marked ships in a system's reserve are counted and scrapped.
// - 0x6dc310: Old and marked ships in a system's reserve are counted and scrapped.

use moo3_core::{Fixed, GameRng};

use crate::economy::AreaKind;
use crate::fleet::Hull;
use crate::planet_buildings::{queue_of, remove_area, rule, Queue};
use crate::projects::ceil;
use crate::research::ResearchRules;
use crate::spending::{IMPROVEMENTS, MILITARY, PLANETARY};
use crate::system::Planet;
use crate::upkeep::CATEGORIES;

/// How far short of its upkeep a category may be before anything goes.
const SLACK: i64 = 10;

/// The order areas go in, by area code: recreation, spaceports, research,
/// government, military, mines, industry, farms.
const AREA_ORDER: [i64; 8] = [7, 8, 4, 5, 6, 2, 3, 1];

/// What upkeep is worked out from.
pub struct Costs<'a> {
    /// The rate for buildings times the planet's `mMaintAU`.
    pub rate: Fixed,
    /// `BaseCost` by area.
    pub base_cost: &'a [i64],
    pub research: &'a ResearchRules,
    /// The ability of the planet's leader, 0 to 10.
    pub leader: i64,
}

/// What went, for one planet's turn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scrapped {
    /// The categories something went from.
    pub categories: [bool; CATEGORIES],
    /// Ships, by their index in [`crate::fleet::Fleets::ships`].
    pub ships: Vec<usize>,
}

/// A building and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Planet(usize),
    Region(usize, usize),
    Area(usize, usize, usize),
}

/// What is still to be saved, and the rolls for it.
struct Short<'a> {
    by: i64,
    leader: i64,
    rng: &'a mut GameRng,
}

impl Short<'_> {
    /// Whether a thing costing `upkeep` a turn goes. It is kept when a
    /// roll of 0 to 99 is no more than twice the leader's ability plus,
    /// when the shortfall is smaller than its upkeep, the percentage of
    /// its upkeep that is paid for. Kept or not, its upkeep comes off the
    /// shortfall.
    fn goes(&mut self, upkeep: i64) -> bool {
        let paid = if self.by < upkeep {
            Fixed::from_int(upkeep - self.by)
                .checked_div(Fixed::from_int(upkeep))
                .map_or(0, |part| (part * Fixed::from_int(100)).trunc())
        } else {
            0
        };
        self.by -= upkeep;
        self.rng.range_i64(0, 100) > paid + 2 * self.leader
    }
}

/// Scrap what `money` cannot keep up. `upkeep` is what each category
/// costs ([`crate::upkeep::planet_upkeep`]); improvements are paid first,
/// then planetary, then military upkeep. A category short by more than
/// 10 loses things, each on a roll ([`Short::goes`]), until the upkeep
/// of those rolled for makes up the shortfall:
///
/// 1. military: the orbitals (`hulls`), one drawn at a time, then the
///    system ships;
/// 2. buildings of the category's queue, and for improvements those in
///    the areas: first the cheapest that makes up the shortfall alone,
///    and while some is left the dearest each time;
/// 3. improvements: the areas, in [`AREA_ORDER`].
///
/// The original starts with robots, which the shipped game has none of.
pub fn scrap(
    costs: &Costs<'_>,
    planet: &mut Planet,
    upkeep: &[i64; CATEGORIES],
    money: i64,
    hulls: &[Hull],
    rng: &mut GameRng,
) -> Scrapped {
    let mut out = Scrapped::default();
    let mut money = money.max(0);
    for category in [IMPROVEMENTS, PLANETARY, MILITARY] {
        let owed = upkeep[category];
        if money + SLACK < owed {
            let mut short = Short {
                by: owed - money,
                leader: costs.leader,
                rng,
            };
            if category == MILITARY {
                ships(&mut short, hulls, &mut out.ships);
            }
            let mut any = !out.ships.is_empty() && category == MILITARY;
            any |= buildings(costs, &mut short, planet, category);
            if category == IMPROVEMENTS {
                any |= areas(costs, &mut short, planet);
            }
            out.categories[category] = any;
        }
        money -= money.min(owed);
    }
    out
}

fn ships(short: &mut Short<'_>, hulls: &[Hull], gone: &mut Vec<usize>) {
    for orbital in [true, false] {
        let mut left: Vec<&Hull> = hulls.iter().filter(|h| h.orbital == orbital).collect();
        while short.by > 0 && !left.is_empty() {
            let len = i64::try_from(left.len()).unwrap_or(i64::MAX);
            let hull = left.remove(usize::try_from(short.rng.range_i64(0, len)).unwrap_or(0));
            if short.goes(ceil(hull.upkeep)) {
                gone.push(hull.ship);
            }
        }
    }
}

fn buildings(
    costs: &Costs<'_>,
    short: &mut Short<'_>,
    planet: &mut Planet,
    category: usize,
) -> bool {
    if short.by <= 0 {
        return false;
    }
    // Cheapest first; of those that cost the same, the last found.
    let mut list: Vec<(i64, Place)> = Vec::new();
    let mut add = |id, place, any: bool| {
        let Some(app) = rule(costs.research, id) else {
            return;
        };
        let its = match queue_of(app) {
            Some(Queue::Military) => MILITARY,
            Some(Queue::Planetary) => PLANETARY,
            _ => IMPROVEMENTS,
        };
        if any || its == category {
            let upkeep = ceil(app.cost.unwrap_or(Fixed::ZERO) * costs.rate);
            let at = list.partition_point(|&(u, _)| u < upkeep);
            list.insert(at, (upkeep, place));
        }
    };
    for (i, &id) in planet.buildings.iter().enumerate() {
        add(id, Place::Planet(i), false);
    }
    for (r, region) in planet.body.regions.iter().enumerate() {
        for (i, &id) in region.buildings.iter().enumerate() {
            add(id, Place::Region(r, i), false);
        }
        if category == IMPROVEMENTS {
            for (slot, ids) in region.area_buildings.iter().enumerate() {
                for (i, &id) in ids.iter().enumerate() {
                    add(id, Place::Area(r, slot, i), true);
                }
            }
        }
    }
    let mut gone = Vec::new();
    if let Some(&(upkeep, place)) = list.iter().find(|&&(u, _)| u > short.by) {
        if short.goes(upkeep) {
            gone.push(place);
        }
    }
    while short.by > 0 {
        let Some((upkeep, place)) = list.pop() else {
            break;
        };
        if short.goes(upkeep) {
            gone.push(place);
        }
    }
    // Last first, so the indices hold.
    gone.sort_unstable();
    for place in gone.iter().rev() {
        match *place {
            Place::Planet(i) => planet.buildings.remove(i),
            Place::Region(r, i) => planet.body.regions[r].buildings.remove(i),
            Place::Area(r, slot, i) => planet.body.regions[r].area_buildings[slot].remove(i),
        };
    }
    !gone.is_empty()
}

fn areas(costs: &Costs<'_>, short: &mut Short<'_>, planet: &mut Planet) -> bool {
    let mut gone = Vec::new();
    'all: for code in AREA_ORDER {
        for (r, region) in planet.body.regions.iter().enumerate() {
            for (slot, area) in region.areas.0.iter().enumerate() {
                if area.is_none() || *area != AreaKind::from_code(code) {
                    continue;
                }
                if short.by <= 0 {
                    break 'all;
                }
                let base = area.and_then(AreaKind::column);
                let base = base.and_then(|i| costs.base_cost.get(i)).copied();
                if short.goes(ceil(Fixed::from_int(base.unwrap_or(0)) * costs.rate)) {
                    gone.push((r, slot));
                }
            }
        }
    }
    gone.sort_unstable();
    for &(r, slot) in gone.iter().rev() {
        remove_area(planet, r, slot);
    }
    !gone.is_empty()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::modifiers::Tag;
    use crate::planet_buildings::tests::{app, planet, region};

    fn rules() -> ResearchRules {
        let building = |id: &str, class: &str, cost: i64| {
            let mut a = app(id, 1, Vec::new());
            a.class = class.into();
            a.cost = Some(Fixed::from_int(cost));
            a
        };
        let mut r = ResearchRules {
            applications: vec![
                building("Dear", "PlanPlan", 80),
                building("Middling", "PlanPlan", 40),
                building("Cheap", "PlanPlan", 10),
                building("Guns", "PlanSecu", 30),
                building("AreaBldg", "PlanPlan", 20),
            ],
            ..ResearchRules::default()
        };
        r.applications
            .sort_by_key(|a| crate::research::map_key(&a.id));
        r
    }

    const BASE: [i64; 8] = [50; 8];

    fn costs(research: &ResearchRules, leader: i64) -> Costs<'_> {
        Costs {
            rate: Fixed::ONE,
            base_cost: &BASE,
            research,
            leader,
        }
    }

    fn tags(ids: &[&str]) -> Vec<Tag> {
        ids.iter().map(|id| Tag::new(id)).collect()
    }

    /// How many of 1000 seeds `f` is true for.
    fn often(f: impl Fn(&mut GameRng) -> bool) -> usize {
        (0..1000)
            .filter(|&s| f(&mut GameRng::stream(s, &[1])))
            .count()
    }

    #[test]
    fn chances_go_by_what_is_paid_for_and_the_leader() {
        let goes = |by, leader, upkeep| often(|rng| Short { by, leader, rng }.goes(upkeep));
        // Nothing of it paid: kept only on a roll of 0.
        assert!(goes(50, 0, 50) > 970);
        // Half paid, or a leader of 10 (20 points more).
        assert!((430..550).contains(&goes(25, 0, 50)));
        assert!((230..350).contains(&goes(25, 10, 50)));
        // A thing that costs nothing has nothing paid for.
        assert!(goes(5, 0, 0) > 970);
        let mut rng = GameRng::stream(1, &[1]);
        let mut short = Short {
            by: 30,
            leader: 50,
            rng: &mut rng,
        };
        // A leader can keep everything; the shortfall falls all the same.
        assert!(!short.goes(20));
        assert_eq!(short.by, 10);
    }

    #[test]
    fn up_to_ten_short_loses_nothing() {
        let research = rules();
        let mut p = planet(vec![region([None; 3], 5)]);
        p.buildings = tags(&["Dear", "Guns"]);
        let before = p.clone();
        let mut rng = GameRng::stream(3, &[1]);
        let upkeep = [0, 30, 80, 0, 0];
        // 100 pays the planetary 80 and leaves 20 of the military 30.
        let got = scrap(&costs(&research, 0), &mut p, &upkeep, 100, &[], &mut rng);
        assert_eq!(got, Scrapped::default());
        assert_eq!(p, before);
    }

    #[test]
    fn the_cheapest_building_that_covers_it_goes() {
        let research = rules();
        let upkeep = [0, 0, 130, 0, 0];
        for seed in 0..50 {
            let mut p = planet(vec![region([None; 3], 5)]);
            p.buildings = tags(&["Dear", "Middling", "Cheap"]);
            let mut rng = GameRng::stream(seed, &[1]);
            // 39 short: only the 40 is rolled for.
            scrap(&costs(&research, 0), &mut p, &upkeep, 91, &[], &mut rng);
            assert!(p.buildings.contains(&Tag::new("Dear")));
            assert!(p.buildings.contains(&Tag::new("Cheap")));
            // 100 short: none covers it, so the 80 goes first, then the
            // 40, and the 10 is left alone.
            let mut p = planet(vec![region([None; 3], 5)]);
            p.buildings = tags(&["Cheap", "Dear", "Middling"]);
            scrap(&costs(&research, 0), &mut p, &upkeep, 30, &[], &mut rng);
            assert!(p.buildings.contains(&Tag::new("Cheap")));
        }
    }

    #[test]
    fn improvements_lose_buildings_then_areas_with_farms_last() {
        let research = rules();
        let gone = (0..200)
            .filter(|&seed| {
                let areas = [
                    Some(AreaKind::Farm),
                    Some(AreaKind::Recreation),
                    Some(AreaKind::Spaceport),
                ];
                let mut p = planet(vec![region(areas, 5)]);
                p.body.regions[0].area_buildings[0] = tags(&["AreaBldg"]);
                p.buildings = tags(&["Dear"]);
                let mut rng = GameRng::stream(seed, &[1]);
                // 20 for the building and 50 each for two areas.
                let upkeep = [0, 0, 0, 170, 0];
                let got = scrap(&costs(&research, 0), &mut p, &upkeep, 50, &[], &mut rng);
                let r = &p.body.regions[0];
                // The farm and the planetary building are never touched.
                assert_eq!(r.areas.0[0], Some(AreaKind::Farm));
                assert_eq!(p.buildings.len(), 1);
                assert!(!got.categories[PLANETARY]);
                got.categories[IMPROVEMENTS]
                    && r.area_buildings[0].is_empty()
                    && r.areas.0[1].is_none()
                    && r.areas.0[2].is_none()
            })
            .count();
        assert!(gone > 180, "{gone}");
    }

    #[test]
    fn orbitals_go_before_system_ships_and_buildings() {
        let research = rules();
        let hull = |ship, orbital| Hull {
            ship,
            orbital,
            orbit: None,
            upkeep: Fixed::from_int(20),
        };
        let hulls = [hull(4, false), hull(7, true), hull(9, true)];
        let upkeep = [0, 90, 0, 0, 0];
        for seed in 0..50 {
            let mut p = planet(vec![region([None; 3], 5)]);
            p.buildings = tags(&["Guns"]);
            let mut rng = GameRng::stream(seed, &[1]);
            // 40 short: the two orbitals make it up.
            let got = scrap(&costs(&research, 0), &mut p, &upkeep, 50, &hulls, &mut rng);
            assert!(!got.ships.contains(&4));
            assert_eq!(got.categories[MILITARY], !got.ships.is_empty());
            assert_eq!(p.buildings.len(), 1);
        }
        let mut p = planet(vec![region([None; 3], 5)]);
        p.buildings = tags(&["Guns"]);
        let all = often(|rng| {
            let mut p = p.clone();
            let got = scrap(&costs(&research, 0), &mut p, &upkeep, 0, &hulls, rng);
            got.ships.len() == 3 && p.buildings.is_empty()
        });
        assert!(all > 900, "{all}");
    }
}
