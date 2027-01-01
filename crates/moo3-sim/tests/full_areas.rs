//! Economy areas that hold every building their owner knows count for what a
//! planet is worth in a game of version 1.3 and not in one of the original's
//! (original bug 233, plan row 10.49), on moo3-data's made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{Fixed, StarId};
use moo3_data::rules::RuleSet;
use moo3_sim::economy::AreaKind;
use moo3_sim::modifiers::{Combine, Entry, Tag};
use moo3_sim::planet_buildings::Place;
use moo3_sim::planet_value::planet_value;
use moo3_sim::projects::{state::COMPLETE, Project};
use moo3_sim::system::Planet;
use moo3_sim::{Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules};
use std::sync::Arc;

/// The empire whose homeworld is built up.
const ME: usize = 1;

/// Two computers on rules with two buildings, both for research areas, of 40 and
/// 30 AU. The first empire knows both, and every area of its homeworld is a
/// research area with both.
fn game(edition: Edition) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    let apps = &mut Arc::make_mut(&mut races).research.applications;
    apps.iter_mut().for_each(|a| a.building.place = None);
    for (app, cost) in apps.iter_mut().zip([40, 30]) {
        let value = Fixed::from_int(cost);
        app.building.place = Some(Place::Area(AreaKind::Research));
        app.cost = Some(value);
        let (tag, op) = (Tag::new("Cost"), Combine::Set);
        app.values = vec![Entry { tag, op, value }];
    }
    let both: Vec<Tag> = apps[..2].iter().map(|a| Tag::new(&a.id)).collect();
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    let setup = |i: u8| EmpireSetup {
        name: format!("E{i}"),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let mut s = GameState::with_empires(4, &config, &[setup(0), setup(1)]);
    for app in &mut s.empires[ME].tech.apps[..2] {
        app.project = Some(Project {
            state: COMPLETE,
            ..Default::default()
        });
    }
    for r in &mut home(&mut s).body.regions {
        r.areas.0[..2].fill(Some(AreaKind::Research));
        r.area_buildings[..2].fill(both.clone());
    }
    s
}

fn place(s: &GameState) -> (StarId, u8) {
    let e = &s.empires[ME];
    (e.home.unwrap(), e.capital.unwrap())
}

fn home(s: &mut GameState) -> &mut Planet {
    let (star, orbit) = place(s);
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    planets.find(|p| p.orbit == orbit).unwrap()
}

/// What the homeworld's areas give it.
fn points(s: &mut GameState) -> u32 {
    let (star, p) = (place(s).0, home(s).clone());
    planet_value(s, star.0 as usize, &p).areas
}

/// How many general areas the homeworld has.
fn areas(s: &mut GameState) -> u32 {
    2 * home(s).body.regions.len() as u32
}

/// The rules of the last build without this rule.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.full_areas_idle).unwrap()
}

#[test]
fn a_full_area_is_worth_a_point_in_1_3_only() {
    let mut s = game(Edition::V1_3);
    let all = areas(&mut s);
    assert!(all >= 4);
    assert_eq!(points(&mut s), all);
    assert_eq!(points(&mut game(Edition::Original)), 0);
}

#[test]
fn an_area_that_misses_a_building_known_adds_nothing() {
    let mut s = game(Edition::V1_3);
    let all = areas(&mut s);
    home(&mut s).body.regions[0].area_buildings[1].pop();
    assert_eq!(points(&mut s), all - 1, "the others still count");
    // One not known is not missed.
    s.empires[ME].tech.apps[1].project = None;
    assert_eq!(points(&mut s), all);
    // With an area still to build none counts.
    home(&mut s).body.regions[0].areas.0[1] = None;
    assert_eq!(points(&mut s), 0);
}

/// The value a turn keeps, which the ring and the choice of a planet to assault go
/// by, has the points.
#[test]
fn a_turn_keeps_the_points() {
    let worth = |edition, past| {
        let mut s = game(edition);
        s.advance_by(&[], past);
        (home(&mut s).standing.worth.unwrap(), areas(&mut s))
    };
    let (now, all) = worth(Edition::V1_3, PastRules::default());
    let (then, _) = worth(Edition::V1_3, before());
    assert_eq!(now, then + all);
}

/// Each earlier build goes by its own rule: a point in both versions until
/// protocol 149, in neither from then to 157, and in 1.3 alone since.
#[test]
fn earlier_builds_keep_their_rule() {
    for edition in [Edition::Original, Edition::V1_3] {
        let start = game(edition);
        for past in PastRules::ALL {
            let worth = |past| {
                let mut s = start.clone();
                s.advance_by(&[], past);
                home(&mut s).standing.worth
            };
            let without = PastRules {
                full_areas_add_worth: false,
                full_areas_idle: true,
                ..past
            };
            // Since network protocol 158 they count again, in 1.3.
            let again = !edition.is_original() && !past.full_areas_idle;
            let want = match past.full_areas_add_worth || again {
                true => areas(&mut start.clone()),
                false => 0,
            };
            // The oldest builds kept no value.
            assert_eq!(worth(past), worth(without).map(|w| w + want));
        }
    }
}

/// An original game is the same turn for turn as by the build before, and one of
/// 1.3 is not.
#[test]
fn an_original_game_plays_as_before() {
    for edition in [Edition::Original, Edition::V1_3] {
        let (mut now, mut then) = (game(edition), game(edition));
        // Only this rule differs.
        let today = PastRules {
            full_areas_idle: false,
            ..before()
        };
        for turn in 0..5 {
            let same = now.advance_by(&[], today).hash == then.advance_by(&[], before()).hash;
            assert_eq!(same, edition.is_original(), "turn {turn} of {edition:?}");
        }
    }
}
