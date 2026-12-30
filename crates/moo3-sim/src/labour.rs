//! Forced labour: each empire's turn (`0x6838d0`, from empire slot 44)
//! takes labourers from its planets' people, hands them to the planets
//! whose economy areas have room, and loses some each turn. A labourer in
//! an area adds a tenth of the empire's slave oppression to its capacity
//! ([`crate::economy::labour_bonus`]). Only organic labourers are ported:
//! robots come only from items the shipped data never makes. See
//! `docs/reverse-engineering/forced-labour.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6699d0: Area slot 1: each labourer's survival check.
// - 0x669d80: Area slot 10: frees every labourer when the area has no owner.
// - 0x669c90: How many labourers an area wants, or how its spare ones go.
// - 0x669e50: How many labourers an area wants, or how its spare ones go.
// - 0x669fb0: How many labourers an area wants, or how its spare ones go.
// - 0x66abf0: How many labourers an area wants, or how its spare ones go.
// - 0x66b4d0: How many labourers an area wants, or how its spare ones go.
// - 0x66cae0: How many labourers an area wants, or how its spare ones go.
// - 0x66dd60: How many labourers an area wants, or how its spare ones go.
// - 0x66e270: How many labourers an area wants, or how its spare ones go.
// - 0x66ec80: How many labourers an area wants, or how its spare ones go.
// - 0x6741f0: How many labourers an area wants, or how its spare ones go.

use moo3_core::{Fixed, GameRng, StateHasher};
use moo3_data::rules::LabourRules;

use crate::economy::AreaKind;
use crate::system::{People, Planet};

/// Labourer kinds (`0x682a30`): Mine, Bio, Com, Manu, Mick, Econ, Gov,
/// Hapy, Sci.
pub const KINDS: usize = 9;
/// Kind 2 (`Com`) is never handed out.
const SKIPPED: u8 = 2;
/// Kind 5 (`Econ`) works for the empire, not a planet.
pub const ECONOMY: u8 = 5;
/// Kind 7 (`Hapy`) keeps a planet's people happy.
pub const HAPPY: u8 = 7;

/// One organic forced labourer (`tOrganicFLU`, 12 bytes): its kind
/// (`+4`), race (`+8`) and species (`+9`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Labourer {
    pub kind: u8,
    pub race: u8,
    pub species: u8,
}

/// What an empire's own labourers make in a turn (empire slot 332,
/// `0x674280`): 20 AU each, or 100 for one of species 18. Robots would
/// make nothing; the port has none.
pub fn economy_income(list: &[Labourer]) -> i64 {
    list.iter()
        .map(|l| if l.species == 18 { 100 } else { 20 })
        .sum()
}

pub(crate) fn hash(h: &mut StateHasher, list: &[Labourer]) {
    h.u64(list.len() as u64);
    for l in list {
        h.u8(l.kind);
        h.u8(l.race);
        h.u8(l.species);
    }
}

/// The labourer kind an area wants (each area's slot 16); military areas
/// and spaceports want none.
pub fn kind_for(area: AreaKind) -> Option<u8> {
    Some(match area {
        AreaKind::Mine => 0,
        AreaKind::Farm => 1,
        AreaKind::Industry => 3,
        AreaKind::Recreation => 4,
        AreaKind::Government => 6,
        AreaKind::Research => 8,
        _ => return None,
    })
}

/// The area a labourer of `kind` goes to (planet slot `0x4d8`); none for
/// kind 5 and kind 7.
pub fn area_for(kind: u8) -> Option<AreaKind> {
    Some(match kind {
        0 => AreaKind::Mine,
        1 => AreaKind::Farm,
        2 => AreaKind::Military,
        3 => AreaKind::Industry,
        4 => AreaKind::Recreation,
        6 => AreaKind::Government,
        8 => AreaKind::Research,
        _ => return None,
    })
}

/// `0x682c10`: one roll in `[0, 100)`; the labourer stays when
/// `ExpireChance + OppressFactor × slave oppression` is below it.
pub fn survives(rules: &LabourRules, slave_oppression: i64, rng: &mut GameRng) -> bool {
    let chance = rules.expire_chance + rules.oppress_factor * Fixed::from_int(slave_oppression);
    chance < Fixed::from_int(rng.range_i64(0, 100))
}

/// Whether an empire may hold forced labourers: empire setting 3 is 0
/// unless its `SlaveOppress` value is -1, which the shipped table never
/// has.
pub fn allowed(gov: &moo3_data::rules::GovernmentTables, species: i64, government: u8) -> bool {
    !gov.slave_oppression
        .get(usize::try_from(species.clamp(0, 20)).unwrap_or(0))
        .and_then(|r| r.get(usize::from(government)))
        .is_some_and(|&v| v == -1)
}

/// What the empire's step reads about its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    /// Its own people (empire `+0x80`, `+0x81`).
    pub people: crate::system::People,
    /// Setting 3 is 0: see [`allowed`] and `Empire::no_labourers`.
    pub allowed: bool,
    /// Empire `+0x204`.
    pub slave_oppression: i64,
}

/// What the step reads about one of the owner's planets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Facts {
    /// Each region's two general areas' capacity without the labourers'
    /// bonus (area slot 18 asked without it), 0 for an empty slot.
    pub capacity: Vec<[Fixed; 2]>,
    /// The planet's value (`+0x168`, [`crate::planet_value`]).
    pub value: i64,
}

/// The labourers an area holds at most: its capacity, rounded.
fn room(cap: Fixed) -> i64 {
    cap.round().max(0)
}

fn len(list: &[Labourer]) -> i64 {
    i64::try_from(list.len()).unwrap_or(i64::MAX)
}

/// A region's turn at the end of the turn, before its people grow (region
/// slot 78, `0x6bcc40`, by way of slot 80, `0x6bd4c0`): each labourer in
/// its areas may be lost, then an area lets go of any above its room (area
/// slots 1 and 17). `slave_oppression` is the holder's; a region nobody
/// holds, or one that lost the area, lets its labourers go. `capacity` is
/// its two general areas', without the labourers' bonus.
pub fn expire(
    rules: &LabourRules,
    slave_oppression: Option<i64>,
    region: &mut crate::system::Region,
    capacity: [Fixed; 2],
    rng: &mut GameRng,
) {
    for (slot, list) in region.labourers.iter_mut().enumerate() {
        match (slave_oppression, capacity.get(slot), region.areas.0[slot]) {
            (Some(o), Some(&cap), Some(_)) => {
                list.retain(|_| survives(rules, o, rng));
                list.truncate(usize::try_from(room(cap)).unwrap_or(0));
            }
            _ => list.clear(),
        }
    }
}

/// `0x683560`: each planet with more than 4 people, with a chance of its
/// people in percent, gives up to `round(Domestic Aliens) - 1` labourers
/// of random kinds. Then each FLU generator among its regions' specials
/// (`SpFLUGen`, found or not) gives `Domestic Special` labourers
/// (truncated) of its race and kind, after a roll below that number that
/// is not used. `named` gives a people's name on a labourer, which keeps the
/// race table's number: nothing reads it. The original leaves out a generator of the owner's race
/// number, but an empire's number is its slot plus 4 (`0x6cb3a0`) and a
/// generator's a row of the race table, so that never happens.
fn recruit(
    rules: &LabourRules,
    owner: &Owner,
    planets: &[(&mut Planet, Facts)],
    named: &dyn Fn(People) -> People,
    rng: &mut GameRng,
) -> Vec<Labourer> {
    let mut out = Vec::new();
    for (planet, _) in planets {
        let people: i64 = planet
            .body
            .regions
            .iter()
            .map(|r| r.population.trunc())
            .sum();
        if people > 4 && rng.range_i64(0, 100) < people {
            let n = rng.range_i64(0, rules.domestic_aliens.round());
            // The planet's first people (planet slot `0x2a8`).
            let who = planet
                .body
                .regions
                .iter()
                .find(|r| r.population > Fixed::ZERO)
                .and_then(|r| r.people)
                .unwrap_or(owner.people);
            let who = named(who);
            for _ in 0..n {
                let kind = u8::try_from(rng.range_i64(0, KINDS as i64)).unwrap_or(0);
                out.push(Labourer {
                    kind,
                    race: who.race,
                    species: who.species,
                });
            }
        }
        for region in &planet.body.regions {
            for s in region.specials.iter().take(2) {
                let crate::specials::Extra::Flu {
                    species,
                    race,
                    value,
                } = s.extra
                else {
                    continue;
                };
                if s.class != crate::specials::Class::FluGenerator {
                    continue;
                }
                let n = rules.domestic_special.trunc();
                let _ = rng.range_i64(0, n);
                for _ in 0..n.max(0) {
                    out.push(Labourer {
                        kind: value as u8,
                        race: race as u8,
                        species: species as u8,
                    });
                }
            }
        }
    }
    out
}

/// Planet slot `0x4c8` (`0x6a3ab0`): the labourers of each kind a planet
/// wants. Kind 7 asks for half its regions (rounded) less those it has,
/// when that is more; every general area asks for its room less those it
/// has, which can be below 0.
pub fn wants(planet: &Planet, facts: &Facts) -> [i64; KINDS] {
    let mut want = [0; KINDS];
    let regions = i64::try_from(planet.body.regions.len()).unwrap_or(0);
    let half = Fixed::from_ratio(regions, 2).unwrap_or(Fixed::ZERO).round();
    let have = len(&planet.labourers);
    if half > have {
        want[usize::from(HAPPY)] = half - have;
    }
    for (r, region) in planet.body.regions.iter().enumerate() {
        for slot in 0..2 {
            let Some(k) = region.areas.0[slot].and_then(kind_for) else {
                continue;
            };
            let cap = facts.capacity.get(r).map_or(Fixed::ZERO, |c| c[slot]);
            want[usize::from(k)] += cap.round() - len(&region.labourers[slot]);
        }
    }
    want
}

/// Planet slot `0x4d8` (`0x6a3c00`): take `l`, or refuse it. Kind 7 joins
/// the planet's own list. Any other goes to one of the general areas of
/// its kind with room, drawn with weight `round((capacity - labourers) ×
/// 3 × (5 - region factor) × max(10 - idle, 1))`; the region factor
/// (region slot 10) is 1 in the port.
fn accept(planet: &mut Planet, facts: &Facts, l: Labourer, rng: &mut GameRng) -> bool {
    if l.kind == HAPPY {
        planet.labourers.push(l);
        return true;
    }
    let Some(area) = area_for(l.kind) else {
        return false;
    };
    let idle = planet.economy.idle;
    let factor = (Fixed::from_int(10) - idle).max(Fixed::ONE);
    let mut places = Vec::new();
    let mut entries = Vec::new();
    for (r, region) in planet.body.regions.iter().enumerate() {
        for slot in 0..2 {
            if region.areas.0[slot] != Some(area) {
                continue;
            }
            let cap = facts.capacity.get(r).map_or(Fixed::ZERO, |c| c[slot]);
            let n = len(&region.labourers[slot]);
            if n >= room(cap) {
                continue;
            }
            let w = ((cap - Fixed::from_int(n)) * Fixed::from_int(12) * factor).round();
            if w != 0 {
                entries.push((u8::try_from(places.len()).unwrap_or(u8::MAX), w));
            }
            places.push((r, slot));
        }
    }
    if places.is_empty() {
        return false;
    }
    let pick = usize::from(crate::antarans::lottery(&entries, rng));
    let Some(&(r, slot)) = places.get(pick) else {
        return false;
    };
    planet.body.regions[r].labourers[slot].push(l);
    true
}

/// The floor of the planets' lists (`0x6843e0`): 0.2 of the average
/// squared weight.
fn floor() -> Fixed {
    Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO)
}

/// Try to place `l` as kind `k` from the planets' list for `k`. `None`
/// when that list is empty (go on to the next kind); otherwise whether it
/// was taken.
fn try_kind(
    k: u8,
    l: Labourer,
    lists: &mut [Vec<(usize, i64)>; KINDS],
    want: &mut [[i64; KINDS]],
    planets: &mut [(&mut Planet, Facts)],
    rng: &mut GameRng,
) -> Option<bool> {
    let list = &mut lists[usize::from(k)];
    if list.is_empty() {
        return None;
    }
    let Some(p) = crate::ground::weighted_pick(list, floor(), rng) else {
        return Some(false);
    };
    let (planet, facts) = &mut planets[p];
    if !accept(planet, facts, Labourer { kind: k, ..l }, rng) {
        return Some(false);
    }
    let w = &mut want[p][usize::from(k)];
    *w -= 1;
    if *w == 0 {
        list.retain(|&(q, _)| q != p);
    }
    Some(true)
}

/// Kind 5: a third of the time (a roll in `[0, 3)` above 1) it goes to
/// the empire.
fn to_empire(l: Labourer, pool: &mut Vec<Labourer>, rng: &mut GameRng) -> bool {
    if rng.range_i64(0, 3) > 1 {
        pool.push(Labourer { kind: ECONOMY, ..l });
        true
    } else {
        false
    }
}

/// Place one new labourer of kind `K` (`0x6838d0`, its last loop). A start
/// kind is drawn from 0 to `K` (weight 1 each, 2 for `K`, kind 2 left
/// out); from there it tries each kind up to `K`, then from the start down
/// to 0. A kind with planets wanting it ends the try with one draw, taken
/// or not. A labourer nobody takes is lost.
fn hand_out(
    l: Labourer,
    lists: &mut [Vec<(usize, i64)>; KINDS],
    want: &mut [[i64; KINDS]],
    planets: &mut [(&mut Planet, Facts)],
    pool: &mut Vec<Labourer>,
    rng: &mut GameRng,
) {
    let top = l.kind;
    let start: Vec<(u8, i64)> = (0..=top)
        .filter(|&k| k != SKIPPED)
        .map(|k| (k, if k == top { 2 } else { 1 }))
        .collect();
    let b = crate::antarans::lottery(&start, rng);
    for k in b..=top {
        if k == ECONOMY {
            if to_empire(l, pool, rng) {
                return;
            }
        } else if k != SKIPPED {
            match try_kind(k, l, lists, want, planets, rng) {
                Some(true) => return,
                Some(false) => break,
                None => {}
            }
        }
    }
    for k in (0..=b).rev() {
        if k == ECONOMY {
            if to_empire(l, pool, rng) {
                return;
            }
        } else if k != SKIPPED && try_kind(k, l, lists, want, planets, rng).is_some() {
            return;
        }
    }
}

/// Emancipation (`0x67d320`): an empire's own labourers and those on its
/// `planets` are let go. `PopulationPerEmancipatedFlu` is 0 in the shipped
/// data, so they join nobody.
pub fn free<'a>(pool: &mut Vec<Labourer>, planets: impl Iterator<Item = &'a mut Planet>) {
    pool.clear();
    for planet in planets {
        planet.labourers.clear();
        for region in &mut planet.body.regions {
            region.labourers = Default::default();
        }
    }
}

/// One empire's forced labour step. `pool` is the empire's own list;
/// `planets` its planets in order, with what the step reads about each.
pub fn empire_turn(
    rules: &LabourRules,
    owner: &Owner,
    pool: &mut Vec<Labourer>,
    planets: &mut [(&mut Planet, Facts)],
    named: &dyn Fn(People) -> People,
    rng: &mut GameRng,
) {
    if !owner.allowed {
        // A planet taken since is freed as well (`0x6bcb28`).
        free(pool, planets.iter_mut().map(|(p, _)| &mut **p));
        return;
    }
    // The empire's own labourers may be lost here (`0x673550`); an area's
    // are at the end of the turn ([`expire`]).
    pool.retain(|_| survives(rules, owner.slave_oppression, rng));
    let new = recruit(rules, owner, planets, named, rng);
    let mut want: Vec<[i64; KINDS]> = planets.iter().map(|(p, f)| wants(p, f)).collect();
    let mut lists: [Vec<(usize, i64)>; KINDS] = Default::default();
    for (p, ((_, facts), w)) in planets.iter().zip(&want).enumerate() {
        for k in 0..KINDS {
            // Kind 7's weight (planet slot `0x4cc`) is always 0, and a
            // weight of 0 is not added.
            if w[k] == 0 || k == usize::from(HAPPY) {
                continue;
            }
            let weight = (1000 - facts.value) / 10;
            if weight != 0 {
                lists[k].push((p, weight));
            }
        }
    }
    for l in new {
        hand_out(l, &mut lists, &mut want, planets, pool, rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::Areas;
    use crate::system::{Body, Region};

    #[test]
    fn the_empires_own_labourers_make_money() {
        let l = |species| Labourer {
            kind: 5,
            race: 0,
            species,
        };
        assert_eq!(economy_income(&[]), 0);
        assert_eq!(economy_income(&[l(3), l(0)]), 40);
        assert_eq!(economy_income(&[l(18), l(3)]), 120);
    }

    fn rules() -> LabourRules {
        LabourRules {
            expire_chance: Fixed::from_int(3),
            oppress_factor: Fixed::from_int(1),
            domestic_special: Fixed::from_int(9),
            domestic_aliens: Fixed::from_int(3),
            emancipated_population: 0,
        }
    }

    fn region(areas: [Option<AreaKind>; 3], people: i64) -> Region {
        Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::from_int(people),
            people: None,
            areas: Areas(areas),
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
    }

    fn planet(regions: Vec<Region>) -> Planet {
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
                size: regions.len() as u8,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions,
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

    fn l(kind: u8) -> Labourer {
        Labourer {
            kind,
            race: 1,
            species: 2,
        }
    }

    #[test]
    fn flu_generators_give_labourers_of_their_race() {
        use crate::specials::{construct, Class, Extra};
        let flu = |race: i64| {
            let mut s = construct(Class::FluGenerator, &[], &mut GameRng::new(1));
            s.extra = Extra::Flu {
                species: 9,
                race,
                value: 4,
            };
            s
        };
        let mut r = region([None, None, None], 0);
        r.specials = vec![flu(1), flu(0)];
        let mut p = planet(vec![r]);
        let owner = Owner {
            people: crate::system::People {
                species: 2,
                race: 1,
            },
            allowed: true,
            slave_oppression: 0,
        };
        let list = vec![(&mut p, Facts::default())];
        let new = recruit(&rules(), &owner, &list, &|p| p, &mut GameRng::new(5));
        assert_eq!(new.len(), 18);
        for (i, l) in new.iter().enumerate() {
            let race = if i < 9 { 1 } else { 0 };
            let want = Labourer {
                kind: 4,
                race,
                species: 9,
            };
            assert_eq!(*l, want);
        }
    }

    #[test]
    fn kinds_and_areas_match() {
        for k in [0u8, 1, 3, 4, 6, 8] {
            assert_eq!(area_for(k).and_then(kind_for), Some(k));
        }
        assert_eq!(area_for(ECONOMY), None);
        assert_eq!(area_for(HAPPY), None);
        assert_eq!(kind_for(AreaKind::Military), None);
        assert_eq!(kind_for(AreaKind::Spaceport), None);
    }

    #[test]
    fn wants_count_room_and_half_the_regions() {
        let f = Fixed::from_int;
        let mut p = planet(vec![
            region([Some(AreaKind::Farm), Some(AreaKind::Mine), None], 3),
            region([Some(AreaKind::Farm), Some(AreaKind::Military), None], 3),
            region([None, None, None], 0),
        ]);
        p.body.regions[0].labourers[1] = vec![l(0); 5];
        p.labourers.push(l(HAPPY));
        let facts = Facts {
            capacity: vec![
                [f(2), f(3)],
                [Fixed::from_ratio(5, 2).unwrap(), f(9)],
                [f(0); 2],
            ],
            value: 0,
        };
        let w = wants(&p, &facts);
        // Farms: 2 + round(2.5) = 2 + 3; the mine is over by 2; kind 7:
        // round(3 / 2) = 2, less the one it has.
        assert_eq!(w[1], 5);
        assert_eq!(w[0], -2);
        assert_eq!(w[usize::from(HAPPY)], 1);
        assert_eq!(w[2], 0);
    }

    #[test]
    fn accept_fills_an_area_with_room() {
        let f = Fixed::from_int;
        let mut p = planet(vec![region(
            [Some(AreaKind::Farm), Some(AreaKind::Farm), None],
            3,
        )]);
        p.body.regions[0].labourers[0] = vec![l(1); 2];
        let facts = Facts {
            capacity: vec![[f(2), f(1)]],
            value: 0,
        };
        let mut rng = GameRng::new(5);
        assert!(accept(&mut p, &facts, l(1), &mut rng));
        assert_eq!(p.body.regions[0].labourers[1].len(), 1);
        // Both farms are now full.
        assert!(!accept(&mut p, &facts, l(1), &mut rng));
        // Nothing takes a kind-5 labourer; kind 7 goes to the planet.
        assert!(!accept(&mut p, &facts, l(ECONOMY), &mut rng));
        assert!(accept(&mut p, &facts, l(HAPPY), &mut rng));
        assert_eq!(p.labourers.len(), 1);
    }

    #[test]
    fn survival_follows_the_chance() {
        let r = rules();
        let mut rng = GameRng::new(11);
        // 3 + 1 × 95 = 98: only a roll of 99 is above it; at 99 none is.
        let kept = (0..2000).filter(|_| survives(&r, 95, &mut rng)).count();
        assert!(!(0..200).any(|_| survives(&r, 96, &mut rng)));
        assert!(kept > 0 && kept < 60, "{kept}");
        assert!((0..200).all(|_| survives(&r, -4, &mut rng)));
    }

    #[test]
    fn labourers_fill_wanted_areas_and_stay_within_room() {
        let f = Fixed::from_int;
        let mut a = planet(vec![
            region([Some(AreaKind::Farm), Some(AreaKind::Mine), None], 60),
            region([Some(AreaKind::Research), None, None], 40),
        ]);
        let mut b = planet(vec![region([None, None, None], 0)]);
        let owner = Owner {
            people: crate::system::People {
                species: 2,
                race: 1,
            },
            allowed: true,
            slave_oppression: 0,
        };
        let cap = vec![[f(3), f(2)], [f(4), f(0)]];
        let mut pool = Vec::new();
        let mut rng = GameRng::new(3);
        for _ in 0..200 {
            let mut list = vec![
                (
                    &mut a,
                    Facts {
                        capacity: cap.clone(),
                        value: 100,
                    },
                ),
                (&mut b, Facts::default()),
            ];
            empire_turn(&rules(), &owner, &mut pool, &mut list, &|p| p, &mut rng);
            for (region, &c) in a.body.regions.iter_mut().zip(&cap) {
                expire(&rules(), Some(0), region, c, &mut rng);
            }
        }
        let r = &a.body.regions;
        assert!(r[0].labourers[0].len() <= 3);
        assert!(r[0].labourers[1].len() <= 2);
        assert!(r[1].labourers[0].len() <= 4);
        let placed: usize = r.iter().flat_map(|r| &r.labourers).map(Vec::len).sum();
        assert!(placed > 0);
        assert!(r[0].labourers[0].iter().all(|x| x.kind == 1 && x.race == 1));
        assert!(r[1].labourers[0].iter().all(|x| x.kind == 8));
        // Two regions want one happiness labourer; it never gets one
        // (its weight is 0).
        assert!(a.labourers.is_empty());
        assert!(pool.iter().all(|x| x.kind == ECONOMY));
        assert!(b.body.regions[0].labourers.iter().all(Vec::is_empty));

        // An area whose room shrank, and a region nobody holds.
        let mut region = a.body.regions[0].clone();
        region.labourers[0] = vec![
            Labourer {
                kind: 1,
                race: 1,
                species: 2,
            };
            3
        ];
        expire(&rules(), Some(-4), &mut region, [f(2), f(0)], &mut rng);
        assert_eq!(region.labourers[0].len(), 2);
        assert!(region.labourers[1].is_empty());
        expire(&rules(), None, &mut region, [f(2), f(2)], &mut rng);
        assert!(region.labourers.iter().all(Vec::is_empty));

        // Emancipation clears everything.
        let mut list = vec![(&mut a, Facts::default())];
        let freed = Owner {
            allowed: false,
            ..owner
        };
        empire_turn(&rules(), &freed, &mut pool, &mut list, &|p| p, &mut rng);
        assert!(pool.is_empty());
        assert!(a
            .body
            .regions
            .iter()
            .flat_map(|r| &r.labourers)
            .all(Vec::is_empty));
    }
}
