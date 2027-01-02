//! In a game of version 1.3 an empire's power counts each planet's people once and its own
//! people as its own, and a special on a planet nobody owns counts once; in one of the
//! original's neither (original bugs 35 and 109, plan row 10.39), on moo3-data's made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{Fixed, StarId};
use moo3_data::rules::RuleSet;
use moo3_sim::events::Holdings;
use moo3_sim::modifiers::Tag;
use moo3_sim::specials::{outreach, Class, Effect, Extra, Special};
use moo3_sim::system::{People, Planet};
use moo3_sim::{Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules};
use std::sync::Arc;

const ME: usize = 1;
const NATIVES: People = People {
    species: 9,
    race: 0,
};
/// Others the made-up rules know how to grow.
const GROWING: People = People {
    species: 1,
    race: 0,
};
/// The build before.
const BEFORE: PastRules = PastRules::ALL[PastRules::ALL.len() - 117];

fn start(edition: Edition, past: PastRules) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    Arc::make_mut(&mut races).power.mods = [4, 2, 1, 100].map(Fixed::from_int);
    let config = GalaxyConfig {
        edition,
        star_count: 30,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    let setup = |i: u8| EmpireSetup {
        name: format!("E{i}"),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    GameState::with_empires_by(5, &config, &[setup(0), setup(1)], past)
}

/// The system of the first empire's homeworld.
fn planets(s: &mut GameState) -> (StarId, &mut Vec<Planet>) {
    let star = s.empires[ME].home.unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    (star, &mut system.planets)
}

/// The homeworld with 10 people in one calm region, and three planets like it, with 10
/// people each: the empire's own, natives and the other empire's. Returns their orbits.
fn settled(s: &mut GameState) -> [u8; 4] {
    let theirs = owner_people(s, 2);
    let capital = s.empires[ME].capital.unwrap();
    let (_, all) = planets(s);
    let mut home = all.iter().find(|p| p.orbit == capital).unwrap().clone();
    for (i, r) in home.body.regions.iter_mut().enumerate() {
        r.population = Fixed::from_int(if i == 0 { 10 } else { 0 });
        r.people = None;
        r.unrest_state = 0;
    }
    all.clear();
    let orbits = [0, 1, 2, 3].map(|i| capital + i);
    for (&orbit, people) in orbits.iter().zip([None, None, Some(NATIVES), theirs]) {
        let mut p = home.clone();
        p.orbit = orbit;
        p.body.regions[0].people = people;
        all.push(p);
    }
    orbits
}

/// What the people of empire `i` go by.
fn owner_people(s: &GameState, i: usize) -> Option<People> {
    let e = &s.empires[i];
    let info = s.races.as_ref().unwrap().race_for(e.id, e.race)?;
    Some(People {
        species: info.race.species as u8,
        race: info.people_race?,
    })
}

fn holdings(s: &GameState) -> Holdings {
    let all = s.power_holdings(s.races.as_ref().unwrap());
    all[ME].clone().unwrap()
}

fn people(h: &Holdings) -> [i64; 3] {
    [h.race, h.species, h.others].map(|n| n.round())
}

#[test]
fn people_count_once_and_as_their_own_in_1_3() {
    let mut s = start(Edition::V1_3, PastRules::default());
    settled(&mut s);
    assert_eq!(people(&holdings(&s)), [20, 20, 20]);
    // So does the power: 6 for each of its own, 1 for each of the rest.
    let rules = s.races.clone().unwrap();
    let with = moo3_sim::events::power(&rules.power, &holdings(&s));
    let none = Holdings {
        race: Fixed::ZERO,
        species: Fixed::ZERO,
        others: Fixed::ZERO,
        ..holdings(&s)
    };
    let without = moo3_sim::events::power(&rules.power, &none);
    assert_eq!(with - without, Fixed::from_int(140));
    // The order the planets came in and the capital make no difference.
    s.empires[ME].holdings.clear();
    planets(&mut s).1.reverse();
    assert_eq!(people(&holdings(&s)), [20, 20, 20]);
    s.empires[ME].capital = None;
    assert_eq!(people(&holdings(&s)), [20, 20, 20]);
    // A region with any unrest still counts nobody.
    let all = planets(&mut s).1;
    let mut natives = all.iter_mut().flat_map(|p| &mut p.body.regions);
    let natives = natives.find(|r| r.people == Some(NATIVES)).unwrap();
    natives.unrest_state = 1;
    assert_eq!(people(&holdings(&s)), [20, 20, 10]);
}

#[test]
fn people_pile_up_as_strangers_in_the_originals() {
    let mut s = start(Edition::Original, PastRules::default());
    settled(&mut s);
    // Four, three, two and one time: 100, its own among the strangers. The natives count
    // as its race, for it is the Humans' (species 0).
    assert_eq!(people(&holdings(&s)), [20, 0, 80]);
    s.edition = Edition::V1_3;
    assert_eq!(people(&holdings(&s)), [20, 20, 20]);
}

#[test]
fn a_game_of_1_3_opens_with_the_power_counted_right() {
    let [new, old] = [PastRules::default(), BEFORE].map(|p| start(Edition::V1_3, p));
    assert!(new.events.power[ME] > old.events.power[ME]);
    let [new, old] = [PastRules::default(), BEFORE].map(|p| start(Edition::Original, p));
    assert_eq!(new, old);
}

/// A planet nobody owns beside the homeworld with two regions of natives, the first under a
/// special that halves growth there. Returns what both grow by in a turn.
fn grown(edition: Edition, past: PastRules, planet_wide: bool) -> [Fixed; 2] {
    let mut s = start(edition, PastRules::default());
    let half = Fixed::from_ratio(1, 2).unwrap();
    let (star, all) = planets(&mut s);
    let mut p = all[0].clone();
    all.retain(|p| p.owner.is_some());
    p = Planet {
        orbit: 19,
        owner: None,
        body: all[0].body.clone(),
        ..p
    };
    p.specials.clear();
    p.buildings.clear();
    p.troops.clear();
    for (i, r) in p.body.regions.iter_mut().enumerate() {
        r.population = if i < 2 { half } else { Fixed::ZERO };
        r.people = (i < 2).then_some(GROWING);
        r.holder = None;
        r.ecosystem = 0;
        r.specials.clear();
        r.buildings.clear();
        r.areas = Default::default();
        r.area_buildings = Default::default();
    }
    let slow = Special {
        class: Class::Generic,
        name: Tag::new("spSlow"),
        description: Tag::new("spSlowD"),
        guard: 0,
        durable: 50,
        outreach: if planet_wide {
            outreach::PLANET
        } else {
            outreach::REGION
        },
        effect: vec![Effect {
            tag: Tag::new("mPopGrow"),
            op: b'*',
            value: half,
        }],
        discover: Vec::new(),
        flags: [0; 2],
        extra: Extra::None,
    };
    if planet_wide {
        p.specials.push(slow);
    } else {
        p.body.regions[0].specials.push(slow);
    }
    all.push(p);
    s.advance_by(&[], past);
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let p = system.planets.iter().find(|p| p.orbit == 19).unwrap();
    [0, 1].map(|i| p.body.regions[i].population - half)
}

#[test]
fn a_special_on_a_planet_nobody_owns_counts_once_in_1_3() {
    let close = |a: Fixed, b: Fixed| (a - b).abs() <= Fixed::from_raw(4);
    let (today, half) = (PastRules::default(), |n: Fixed| n.div_int(2));
    let [slow, plain] = grown(Edition::V1_3, today, false);
    assert!(plain > Fixed::ZERO);
    assert!(close(slow, half(plain)), "{slow} {plain}");
    // Twice in the original's, and in a game of 1.3 by the build before.
    for (edition, past) in [(Edition::Original, today), (Edition::V1_3, BEFORE)] {
        let [slow, same] = grown(edition, past, false);
        assert_eq!(same, plain);
        assert!(close(slow, half(half(plain))), "{slow} {plain}");
    }
    // One for the whole planet likewise.
    let [once, _] = grown(Edition::V1_3, today, true);
    let [twice, _] = grown(Edition::Original, today, true);
    assert!(
        close(twice, half(once)) && close(once, half(plain)),
        "{once} {twice} {plain}"
    );
}

/// The screens read the most people such a planet holds by the same rule, before the first
/// turn and after a turn played by an earlier build's rules.
#[test]
fn the_race_rules_go_by_the_games_version() {
    let once = |s: &GameState| s.races.as_ref().unwrap().specials_once;
    let mut s = start(Edition::V1_3, BEFORE);
    assert!(once(&s));
    s.advance_by(&[], BEFORE);
    assert!(once(&s));
    let mut s = start(Edition::Original, BEFORE);
    assert!(!once(&s));
    s.advance(&[]);
    assert!(!once(&s));
    let snapshot = start(Edition::V1_3, BEFORE).to_snapshot().unwrap();
    let first = start(Edition::V1_3, PastRules::default());
    assert!(once(&GameState::from_snapshot(&snapshot, &first).unwrap()));
}
