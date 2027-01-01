//! A person's ground battle choices: the intensity ordered is obeyed in a game
//! of version 1.3, and a game of the original's refuses it and goes by the
//! side's roll (plan row 10.14), on moo3-data's made-up rules with plans and
//! units of its own.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, StarId};
use moo3_data::rules::ground::{stat, GroundRow, GroundTable, Intensity, PlanLimits};
use moo3_data::rules::RuleSet;
use moo3_sim::ground::{place_force, GroundForce, GroundRecord, Trooper};
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    RaceRules,
};
use std::sync::{Arc, OnceLock};

/// Plans by what they fix, the attacker's and the defender's. The last needs
/// units nobody has here, and the plan fought for it leaves intensity open.
const OPEN: [u8; 2] = [4, 27];
const HIGH: [u8; 2] = [2, 25];
const LOW: [u8; 2] = [5, 28];
const VERTICAL: [u8; 2] = [3, 26];
const FALLBACK: [usize; 2] = [19, 41];

/// Where a plan's rounds are in its figures (`MiscParams`).
const ROUNDS: usize = 11;

/// The attacker and the defender.
const SIDES: [EmpireId; 2] = [EmpireId(1), EmpireId(2)];

/// Two empires, with the first's troops on the other's homeworld, whose dice
/// fall by `seed`. The galaxy is made once for each version.
fn game(edition: Edition, seed: u64) -> (GameState, StarId, u8) {
    static MADE: [OnceLock<(GameState, StarId, u8)>; 2] = [const { OnceLock::new() }; 2];
    let made = MADE[usize::from(edition.is_original())].get_or_init(|| begun(edition));
    let (mut s, star, orbit) = made.clone();
    s.seed = seed;
    (s, star, orbit)
}

fn begun(edition: Edition) -> (GameState, StarId, u8) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    let ground = &mut Arc::make_mut(&mut races).ground;
    ground.plan_matrix = vec![[100; 23]; 23];
    ground.plan_params = vec![[0; 14]; 46];
    for plan in &mut ground.plan_params {
        plan[ROUNDS] = 1;
    }
    ground.plan_limits = vec![PlanLimits::default(); 46];
    for side in 0..2 {
        let mut set = |plan: usize, intensity| ground.plan_limits[plan].intensity = intensity;
        set(OPEN[side].into(), Intensity::Either);
        set(FALLBACK[side], Intensity::Either);
        set(HIGH[side].into(), Intensity::High);
        set(VERTICAL[side].into(), Intensity::High);
        ground.plan_limits[usize::from(VERTICAL[side])].vertical = true;
    }
    let mut stats = [0.0; 18];
    for (s, v) in [
        (stat::ATTACKS, 2.0),
        (stat::ACCURACY, 60.0),
        (stat::ATTACK_STRENGTH, 50.0),
        (stat::HITS, 3.0),
        (stat::MORALE, 5.0),
        (stat::RALLY, 5.0),
        (stat::STRENGTH, 3.0),
    ] {
        stats[s] = v;
    }
    let grunt = GroundRow {
        name: "Grunt".into(),
        tag: String::new(),
        stats,
        special: String::new(),
    };
    ground.tables = vec![GroundTable {
        name: "UnitTypes".into(),
        rows: vec![grunt; 11],
    }];
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    let setups = [0, 1].map(|i| EmpireSetup {
        name: format!("E{i}"),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    });
    let mut s = GameState::with_empires(5, &config, &setups);
    let star = s.empire(SIDES[1]).unwrap().home.unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    let planet = planets.find(|p| p.owner == Some(SIDES[1])).unwrap();
    let orbit = planet.orbit;
    let force = |empire, n| GroundForce {
        empire,
        units: vec![Trooper::default(); n],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    };
    place_force(planet, star, force(SIDES[1], 12), &mut s.ground);
    place_force(planet, star, force(SIDES[0], 14), &mut s.ground);
    (s, star, orbit)
}

/// What a turn comes to: the battle, the state after it and how many orders
/// were refused.
type Turn = (GroundRecord, GameState, usize);

/// A turn in which `side` orders `plan` and each of `highs`.
fn turn(edition: Edition, seed: u64, side: usize, plan: u8, highs: &[bool]) -> Turn {
    let (mut s, star, orbit) = game(edition, seed);
    let mut b = CommandBuffer::new(Issuer::Empire(SIDES[side]), s.turn);
    b.push(Command::GroundPlan { star, orbit, plan });
    for &high in highs {
        b.push(Command::GroundIntensity { star, orbit, high });
    }
    let report = s.advance(&[b]);
    assert!(s.ground.intensities.is_empty(), "used up in the turn");
    assert_eq!(report.ground.len(), 1);
    (report.ground[0].clone(), s, report.rejected.len())
}

#[test]
fn the_intensity_ordered_is_fought_in_1_3() {
    for side in [0, 1] {
        for (plan, fought) in [
            (OPEN[side], usize::from(OPEN[side])),
            (VERTICAL[side], FALLBACK[side]),
        ] {
            let mut rolled = [0; 2];
            for seed in 0..12 {
                let fight = |highs: &[bool]| turn(Edition::V1_3, seed, side, plan, highs);
                let [low, high, roll] = [&[false][..], &[true], &[]].map(fight);
                assert_eq!((low.0.plans[side], low.2), (fought, 0));
                assert_ne!(low.0, high.0, "another round is fought");
                // Without an order the roll stands.
                let was_high = roll.0 == high.0;
                assert_eq!(
                    roll.0,
                    if was_high {
                        high.0.clone()
                    } else {
                        low.0.clone()
                    }
                );
                rolled[usize::from(was_high)] += 1;
                // The last order counts.
                assert_eq!(fight(&[true, false]).1, low.1);
            }
            assert!(rolled.iter().all(|&n| n > 0), "{rolled:?}");
        }
    }
}

#[test]
fn a_plan_that_fixes_its_intensity_keeps_it() {
    for side in [0, 1] {
        for plan in [HIGH[side], LOW[side]] {
            for seed in 0..4 {
                let fight = |highs: &[bool]| turn(Edition::V1_3, seed, side, plan, highs);
                let plain = fight(&[]);
                assert_eq!(fight(&[true]).1, plain.1);
                assert_eq!(fight(&[false]).1, plain.1);
            }
        }
    }
}

/// A game of the original's refuses the order and is played as without it, and
/// as one of 1.3 is without it.
#[test]
fn the_original_goes_by_the_roll() {
    for side in [0, 1] {
        for seed in 0..6 {
            let fight = |highs: &[bool]| turn(Edition::Original, seed, side, OPEN[side], highs);
            let plain = fight(&[]);
            for high in [false, true] {
                let ordered = fight(&[high]);
                assert_eq!((ordered.1, ordered.2), (plain.1.clone(), 1));
            }
            let newer = turn(Edition::V1_3, seed, side, OPEN[side], &[]);
            assert_eq!(newer.0, plain.0);
        }
    }
}

#[test]
fn an_intensity_is_for_a_planet_there_is() {
    let (mut s, star, orbit) = game(Edition::V1_3, 1);
    let mut b = CommandBuffer::new(Issuer::Empire(SIDES[0]), s.turn);
    for (star, orbit) in [(star, 99), (StarId(9999), orbit)] {
        let high = true;
        b.push(Command::GroundIntensity { star, orbit, high });
    }
    assert_eq!(s.advance(&[b]).rejected.len(), 2);
}

/// A state with the order waiting is another one, stores and comes back; with
/// none waiting nothing of it is stored.
#[test]
fn a_waiting_intensity_is_hashed_and_stored() {
    let (plain, star, orbit) = game(Edition::V1_3, 1);
    let mut s = plain.clone();
    s.ground.intensities.push((SIDES[0], star, orbit, true));
    assert_ne!(s.state_hash(), plain.state_hash());
    let bytes = s.to_snapshot().unwrap();
    assert_eq!(GameState::from_snapshot(&bytes, &plain).unwrap(), s);
    let bytes = plain.to_snapshot().unwrap();
    assert_eq!(GameState::from_snapshot(&bytes, &plain).unwrap(), plain);
}
