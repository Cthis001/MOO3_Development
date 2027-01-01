//! The research expected next turn in both versions (plan row 10.18): a game
//! of version 1.3 prices the additional research over what every planet buys,
//! as the turn does, and one of the original's over what the last one does.
//! On moo3-data's made-up rules with prices of its own.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed};
use moo3_data::rules::RuleSet;
use moo3_sim::spending::{research_estimate, research_estimate_by, RESEARCH};
use moo3_sim::{Controller, Edition, EmpireSetup, GalaxyConfig, GameState, RaceRules};
use std::sync::Arc;

const ME: EmpireId = EmpireId(1);

/// An empire that holds a planet for each of `planets`, with that research
/// capacity in tenths and that much money, all of it for research. A point
/// costs 1, then 2, then 4.
fn game(edition: Edition, planets: &[(i64, i64)]) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 1);
    Arc::make_mut(&mut races).dea.overdrive_research = [1, 2, 4, 4, 4, 4, 4, 4]
        .map(|price| vec![Fixed::from_int(price)])
        .to_vec();
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    let setup = EmpireSetup {
        name: "E".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let mut s = GameState::with_empires(5, &config, &[setup]);
    let all = s.galaxy.systems.iter_mut().flatten();
    let mut left = planets.iter();
    for p in all.flat_map(|s| &mut s.planets) {
        p.owner = None;
        let Some(&(tenths, money)) = left.next() else {
            continue;
        };
        p.owner = Some(ME);
        p.economy.research = Fixed::from_int(tenths).div_int(10);
        p.economy.gross_product = 0;
        p.budget = Default::default();
        p.budget.gift_on = false;
        p.budget.balance = money;
        p.budget.shares[RESEARCH] = 1000;
    }
    assert!(left.next().is_none());
    s
}

/// What is expected beyond what an empire without planets is, which finds
/// of its home system may bring.
fn expected(edition: Edition, planets: &[(i64, i64)], extra: i64) -> i64 {
    let of = |planets, extra| {
        let s = game(edition, planets);
        research_estimate_by(&s, ME, extra, &Default::default())
    };
    of(planets, extra) - of(&[], 0)
}

#[test]
fn every_planets_purchase_counts_in_1_3() {
    // Each buys 10 at 1. The 20 more find none left at that price and buy 10
    // at 2; the original has 10 left at 1, and buys 5 more with the rest.
    let two = [(100, 10), (100, 10)];
    assert_eq!(expected(Edition::V1_3, &two, 20), 20 + 10);
    assert_eq!(expected(Edition::Original, &two, 20), 20 + 15);
    // Whichever planet comes last, 1.3 says the same.
    let uneven = [(100, 0), (100, 10)];
    let turned = [(100, 10), (100, 0)];
    for planets in [uneven, turned] {
        assert_eq!(expected(Edition::V1_3, &planets, 20), 10 + 15);
    }
    assert_eq!(expected(Edition::Original, &uneven, 20), 10 + 15);
    assert_eq!(expected(Edition::Original, &turned, 20), 10 + 20);
}

/// The turn adds the planets' capacities up before it cuts them.
#[test]
fn parts_of_a_point_of_capacity_add_up_in_1_3() {
    let two = [(106, 10), (106, 10)];
    // 21 in all, so one more at 1, and 10 at 2.
    assert_eq!(expected(Edition::V1_3, &two, 21), 20 + 11);
    assert_eq!(expected(Edition::Original, &two, 20), 20 + 15);
}

/// With one planet, or nothing more to buy, the versions say the same.
#[test]
fn the_versions_agree_where_the_last_planet_is_all() {
    for (planets, extra) in [
        (&[(100, 15)][..], 40),
        (&[(100, 10), (100, 10)], 0),
        (&[], 20),
    ] {
        let [old, new] = Edition::ALL.map(|e| expected(e, planets, extra));
        assert_eq!(old, new, "{planets:?}");
    }
}

/// A computer's or a person's turn is played alike whatever was expected:
/// asking changes nothing.
#[test]
fn asking_what_is_expected_changes_nothing() {
    for edition in Edition::ALL {
        let s = game(edition, &[(100, 10), (100, 10)]);
        let before = s.state_hash();
        research_estimate(&s, ME);
        assert_eq!(s.state_hash(), before);
    }
}
