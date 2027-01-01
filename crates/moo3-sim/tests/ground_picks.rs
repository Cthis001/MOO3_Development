//! Race picks that add to the ground combat rating count in a game of version
//! 1.3 and do nothing in one of the original's (original bug 56, plan row
//! 10.15), on moo3-data's made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::modifier::parse_list;
use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
use moo3_data::rules::RuleSet;
use moo3_sim::ground::{unit, GroundForce, Siege, Trooper};
use moo3_sim::shipyard::BuildItem;
use moo3_sim::system::{People, Planet};
use moo3_sim::{Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules};
use std::sync::Arc;

/// What the made-up race has of its own, and the natives.
const OWN: usize = 2;
const NATIVES: usize = 4;
/// With the picks every player of it starts with, +2 and -1.
const DEFAULT: usize = 3;
/// With the picks the changed race takes instead, +5.
const CHANGED: usize = 7;

/// The person with a race changed with CUSTOMIZE, and the computer's empire
/// with the same race as it comes.
const ME: usize = 1;
const THEM: usize = 2;

fn game(edition: Edition) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    let rules = Arc::make_mut(&mut races);
    let picks = parse_list("GndCombt += 2, GndCombt += -1").unwrap();
    rules.races[0].picks.extend(picks);
    // The third pick is any number of options, and the first of them is
    // one the race can pay for.
    rules.picks.tables[2].options[0].modifiers = parse_list("GndCombt += 5").unwrap();
    // A unit is as strong as ten times its rating, whatever else it is.
    for row in rules.ground.tables.iter_mut().flat_map(|t| &mut t.rows) {
        row.stats[stat::STRENGTH] = 0.0;
    }
    let rows = (0..10).map(|i| {
        let mut row = GroundRow::default();
        row.stats[stat::STRENGTH] = f64::from(10 * i);
        row
    });
    rules.ground.tables.retain(|t| t.name != "RaceTrait");
    rules.ground.tables.push(GroundTable {
        name: "RaceTrait".into(),
        rows: rows.collect(),
    });
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    let setup = |name: &str, controller, picks| EmpireSetup {
        name: name.into(),
        controller,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks,
    };
    let setups = [
        setup("E0", Controller::Human, Some(vec![1, 0, 1])),
        setup("E1", Controller::Ai, None),
    ];
    let mut s = GameState::with_empires(7, &config, &setups);
    for e in &mut s.empires {
        e.treasury = 10_000;
        e.troop_pool.clear();
    }
    s
}

fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.ground_picks_do_nothing).unwrap()
}

fn home(s: &mut GameState, of: usize) -> (StarId, &mut Planet) {
    let (id, star) = (s.empires[of].id, s.empires[of].home.unwrap());
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    (star, planets.find(|p| p.owner == Some(id)).unwrap())
}

/// The people of an empire, and some natives.
fn people(of: usize) -> People {
    let race = of as u8 + 4;
    People { species: 0, race }
}
const SOME_NATIVES: People = People {
    species: 1,
    race: 0,
};

/// The rating of the infantry an empire's homeworld raises, when its people
/// are `who`.
fn recruits(s: &GameState, of: usize, who: Option<People>, past: PastRules) -> usize {
    let mut s = s.clone();
    let (_, planet) = home(&mut s, of);
    for r in &mut planet.body.regions {
        r.people = who;
    }
    planet.ship_queue = vec![BuildItem {
        design: unit::INFANTRY as u16,
        count: 1,
        cost: 1,
        min_turns: 1,
        turns: 0,
        progress: 0,
        building: None,
        troop: true,
        governor: false,
        region: None,
        scrap: false,
    }];
    for _ in 0..10 {
        s.advance_by(&[], past);
        if let Some(u) = s.empires[of].troop_pool.iter().flatten().next() {
            return u.rows.race_trait;
        }
    }
    panic!("the order never finished");
}

/// The ratings of the militia an empire's homeworld raises against the
/// other's landing, and how strong the scheduler shows each of them, with
/// `who` in its first region and its own people in the rest.
fn militia(s: &GameState, of: usize, who: Option<People>, past: PastRules) -> (usize, Vec<usize>) {
    let mut s = s.clone();
    let attacker: EmpireId = s.empires[ME + THEM - of].id;
    let (star, planet) = home(&mut s, of);
    let orbit = planet.orbit;
    planet.troops = vec![GroundForce {
        empire: attacker,
        units: vec![Trooper::default(); 2],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    }];
    for r in &mut planet.body.regions {
        r.population = Fixed::ONE;
        r.unrest_state = 0;
        r.people = None;
    }
    planet.body.regions[0].people = who;
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 0,
    }];
    let r = s.advance_by(&[], past);
    let units = &r.ground[0].forces.last().unwrap().units;
    assert!(units.iter().all(|u| u.rows.kind == unit::MILITIA));
    let ratings: Vec<_> = units.iter().map(|u| u.rows.race_trait).collect();
    let (n, strength) = r.ground[0].before[1].kinds[unit::MILITIA];
    assert_eq!(n, ratings.len());
    let shown: usize = ratings.iter().map(|r| 10 * r).sum();
    assert_eq!(strength, shown as i64, "what is shown is what fights");
    (ratings[0], ratings[1..].to_vec())
}

#[test]
fn recruits_have_their_races_picks_in_1_3_only() {
    let (old, new) = (game(Edition::Original), game(Edition::V1_3));
    let today = PastRules::default();
    for (of, rating) in [(ME, CHANGED), (THEM, DEFAULT)] {
        assert_eq!(recruits(&new, of, None, today), rating);
        assert_eq!(recruits(&new, of, None, before()), OWN);
        assert_eq!(recruits(&old, of, None, today), OWN);
    }
}

/// The picks go where the people do: units raised from another empire's people
/// have that one's, and natives have none.
#[test]
fn recruits_of_other_peoples_have_those_peoples_picks() {
    let (old, new) = (game(Edition::Original), game(Edition::V1_3));
    let today = PastRules::default();
    for (of, who, rating, own) in [
        (ME, people(THEM), DEFAULT, OWN),
        (THEM, people(ME), CHANGED, OWN),
        (ME, SOME_NATIVES, NATIVES, NATIVES),
    ] {
        assert_eq!(recruits(&new, of, Some(who), today), rating);
        assert_eq!(recruits(&new, of, Some(who), before()), own);
        assert_eq!(recruits(&old, of, Some(who), today), own);
    }
}

#[test]
fn militia_have_their_races_picks_in_1_3_only() {
    let (old, new) = (game(Edition::Original), game(Edition::V1_3));
    let today = PastRules::default();
    for (of, other, rating) in [(ME, THEM, CHANGED), (THEM, ME, DEFAULT)] {
        let theirs = if other == ME { CHANGED } else { DEFAULT };
        for (who, first, own) in [
            (None, rating, OWN),
            (Some(people(other)), theirs, OWN),
            (Some(SOME_NATIVES), NATIVES, NATIVES),
        ] {
            let (one, rest) = militia(&new, of, who, today);
            assert!(!rest.is_empty());
            assert_eq!(one, first);
            assert!(rest.iter().all(|&r| r == rating), "{rest:?}");
            for (s, past) in [(&new, before()), (&old, today)] {
                let (one, rest) = militia(s, of, who, past);
                assert_eq!(one, own);
                assert!(rest.iter().all(|&r| r == OWN), "{rest:?}");
            }
        }
    }
}

/// Picks that take away stop at the table's first row.
#[test]
fn a_rating_is_never_below_the_tables_first_row() {
    let mut s = game(Edition::V1_3);
    let rules = Arc::make_mut(s.races.as_mut().unwrap());
    rules.races[0].picks = parse_list("GndCombt += -3").unwrap();
    assert_eq!(recruits(&s, THEM, None, PastRules::default()), 0);
}

/// A game of the original's goes by nothing of this.
#[test]
fn a_game_of_the_originals_plays_as_before() {
    let mut now = game(Edition::Original);
    let mut then = now.clone();
    for _ in 0..12 {
        let (a, b) = (now.advance(&[]), then.advance_by(&[], before()));
        assert_eq!(a.hash, b.hash);
    }
}
