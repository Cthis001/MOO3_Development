//! Nuclear, biological and chemical weapons used in a ground battle turn every
//! empire in contact against their user in a game of version 1.3, and nobody in
//! one of the original's (original bug 68, plan row 10.16), on moo3-data's
//! made-up rules with units and outrage of its own.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::rules::diplomacy::modifiers;
use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
use moo3_data::rules::RuleSet;
use moo3_sim::diplomacy;
use moo3_sim::ground::{place_force, GroundForce, Trooper};
use moo3_sim::senate::seat;
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    PastRules, RaceRules, TurnReport,
};
use std::sync::{Arc, OnceLock};

/// The attacker, the defender, one who looks on, all three in the Senate, and one
/// outside it, whom the attacker meets this turn.
const ATTACKER: EmpireId = EmpireId(1);
const DEFENDER: EmpireId = EmpireId(2);
const ONLOOKER: EmpireId = EmpireId(3);
const OUTSIDER: EmpireId = EmpireId(4);
const MET: [EmpireId; 3] = [ATTACKER, DEFENDER, ONLOOKER];

/// The weapons as a side orders them, and what each costs it in the Senate.
const NUCLEAR: [bool; 3] = [true, false, false];
const BIOLOGICAL: [bool; 3] = [false, true, false];
const CHEMICAL: [bool; 3] = [false, false, true];
const COST: [([bool; 3], i32); 3] = [(NUCLEAR, -24), (CHEMICAL, -40), (BIOLOGICAL, -66)];

/// What a reaction below its usual level climbs back each turn, the one it fell
/// in included.
const CLIMB: i32 = 10;

/// `CRDipGon` among a side's reactions.
const DIPLOMACY_GONE: usize = 4;

/// The attacker's troops on the defender's homeworld, each region with this many
/// people. The galaxy is made once for each version and kind of player.
fn game(edition: Edition, people: i64, controller: Controller) -> (GameState, StarId, u8) {
    static MADE: [OnceLock<(GameState, StarId, u8)>; 4] = [const { OnceLock::new() }; 4];
    let at = usize::from(edition.is_original()) * 2 + usize::from(controller == Controller::Ai);
    let (mut s, star, orbit) = MADE[at].get_or_init(|| begun(edition, controller)).clone();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    let planet = planets.find(|p| p.orbit == orbit).unwrap();
    for r in &mut planet.body.regions {
        r.population = Fixed::from_int(people);
    }
    (s, star, orbit)
}

fn begun(edition: Edition, controller: Controller) -> (GameState, StarId, u8) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    let rules = Arc::make_mut(&mut races);
    let row = |v: i32| [2 * v, v, 3 * v].map(|v| modifiers(&format!("CRDipGon+={v}")));
    // The first two rows and those for destroying a planet must not be taken.
    rules.diplomacy.moral_outrage = [-1, -1, -24, -40, -66, -1, -1, -1].map(row).to_vec();
    rules.ground.plan_matrix = vec![[100; 23]; 23];
    rules.ground.plan_params = vec![[0; 14]; 46];
    for plan in &mut rules.ground.plan_params {
        // Its rounds.
        plan[11] = 2;
    }
    let mut stats = [0.0; 18];
    for (s, v) in [
        (stat::ATTACKS, 20.0),
        (stat::ACCURACY, 60.0),
        (stat::ATTACK_STRENGTH, 5.0),
        (stat::HITS, 30.0),
        (stat::MORALE, 50.0),
        (stat::RALLY, 50.0),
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
    rules.ground.tables = vec![GroundTable {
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
    let setups = [0, 1, 2, 3].map(|i| EmpireSetup {
        name: format!("E{i}"),
        controller,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    });
    let mut s = GameState::with_empires(5, &config, &setups);
    // The three in the Senate know each other.
    s.senate.seats = [seat::OUT; 32];
    s.senate.next_law = 1000;
    s.senate.term = 1000;
    let rules = s.races.clone().unwrap();
    for (i, a) in MET.into_iter().enumerate() {
        s.senate.seats[a.0 as usize] = seat::MEMBER;
        for &b in &MET[i + 1..] {
            let (a, b) = (party(a), party(b));
            diplomacy::establish(&mut s.diplomacy, &rules.diplomacy, &a, &b, 1);
        }
    }
    let star = s.empire(DEFENDER).unwrap().home.unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    let planet = planets.find(|p| p.owner == Some(DEFENDER)).unwrap();
    let orbit = planet.orbit;
    planet.troops.clear();
    let force = |empire| GroundForce {
        empire,
        units: vec![Trooper::default(); 14],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    };
    place_force(planet, star, force(DEFENDER), &mut s.ground);
    place_force(planet, star, force(ATTACKER), &mut s.ground);
    (s, star, orbit)
}

fn party(id: EmpireId) -> diplomacy::Party {
    diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: true,
        stars: Default::default(),
    }
}

/// The rules of the build before this one.
///
/// How it counts the powers is another rule.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    PastRules {
        counts_repeat: false,
        ..all.find(|p| p.weapons_anger_nobody).unwrap()
    }
}

/// A turn in which each of `sides` orders its weapons, and nobody else has any.
fn turn(
    (mut s, star, orbit): (GameState, StarId, u8),
    sides: &[(EmpireId, [bool; 3])],
    past: PastRules,
) -> (GameState, TurnReport) {
    let orders = [ATTACKER, DEFENDER].map(|e| {
        let mut b = CommandBuffer::new(Issuer::Empire(e), s.turn);
        let special = sides.iter().find(|s| s.0 == e).map_or([false; 3], |s| s.1);
        b.push(Command::GroundWeapons {
            star,
            orbit,
            special,
            collateral: 2,
        });
        b
    });
    let report = s.advance_by(&orders, past);
    assert_eq!(report.ground.len(), 1);
    (s, report)
}

/// What `of`'s diplomacy with `about` lost by the rule: its reaction with it less
/// the one without, from the same start and dice.
fn lost(on: &GameState, off: &GameState, of: EmpireId, about: EmpireId) -> i32 {
    let at = |s: &GameState| {
        let Some(r) = s.diplomacy.relation(of, about) else {
            return 0;
        };
        r.sides[usize::from(r.empires.1 == of)].reactions[DIPLOMACY_GONE]
    };
    at(on) - at(off)
}

/// Enough people live there for the chance to be certain.
const CROWD: i64 = 20_000;

#[test]
fn each_weapon_costs_its_user_its_own_row() {
    for (weapon, cost) in COST {
        let play = |past| {
            turn(
                game(Edition::V1_3, CROWD, Controller::Human),
                &[(ATTACKER, weapon)],
                past,
            )
            .0
        };
        let (on, off) = (play(PastRules::default()), play(before()));
        for of in [DEFENDER, ONLOOKER] {
            assert_eq!(
                lost(&on, &off, of, ATTACKER),
                cost + CLIMB,
                "{weapon:?} {of:?}"
            );
            assert_eq!(lost(&on, &off, ATTACKER, of), 0, "the user minds nobody");
        }
        // The `NonSenate` column, twice as much here.
        assert_eq!(lost(&on, &off, OUTSIDER, ATTACKER), 2 * cost + CLIMB);
        assert_eq!(lost(&on, &off, ONLOOKER, DEFENDER), 0, "it used none");
    }
}

#[test]
fn several_weapons_cost_each_of_their_rows() {
    let sides = [(ATTACKER, [true; 3])];
    let play = |past| turn(game(Edition::V1_3, CROWD, Controller::Human), &sides, past).0;
    let (on, off) = (play(PastRules::default()), play(before()));
    assert_eq!(lost(&on, &off, ONLOOKER, ATTACKER), -24 - 40 - 66 + CLIMB);
}

#[test]
fn on_its_own_planet_it_costs_half() {
    let sides = [(DEFENDER, NUCLEAR)];
    let play = |past| turn(game(Edition::V1_3, CROWD, Controller::Human), &sides, past).0;
    let (on, off) = (play(PastRules::default()), play(before()));
    assert_eq!(lost(&on, &off, ONLOOKER, DEFENDER), -12 + CLIMB);
    assert_eq!(lost(&on, &off, ATTACKER, DEFENDER), -12 + CLIMB);
    assert_eq!(lost(&on, &off, ONLOOKER, ATTACKER), 0);
}

#[test]
fn nobody_minds_when_nobody_lives_there_or_no_weapon_is_used() {
    for (people, weapons) in [(0, [true; 3]), (CROWD, [false; 3])] {
        let sides = [(ATTACKER, weapons)];
        let play = |past| turn(game(Edition::V1_3, people, Controller::Human), &sides, past).0;
        let (on, off) = (play(PastRules::default()), play(before()));
        for of in [DEFENDER, ONLOOKER] {
            assert_eq!(lost(&on, &off, of, ATTACKER), 0);
        }
    }
    // Without a weapon the turn is the same to the last roll.
    let play = |past| {
        turn(game(Edition::V1_3, CROWD, Controller::Human), &[], past)
            .1
            .hash
    };
    assert_eq!(play(PastRules::default()), play(before()));
}

/// The chance goes by the people who live on the planet, not by those killed: a
/// side that never hits anyone is minded as much.
#[test]
fn people_living_there_count_not_people_killed() {
    let play = |past| {
        let (mut s, star, orbit) = game(Edition::V1_3, CROWD, Controller::Human);
        let races = Arc::make_mut(s.races.as_mut().unwrap());
        for unit in &mut races.ground.tables[0].rows {
            unit.stats[stat::ATTACKS] = 0.0;
        }
        turn((s, star, orbit), &[(ATTACKER, NUCLEAR)], past)
    };
    let ((on, report), (off, _)) = (play(PastRules::default()), play(before()));
    assert_eq!(report.ground[0].tallies.map(|t| t.fired), [0, 0]);
    assert_eq!(lost(&on, &off, ONLOOKER, ATTACKER), -24 + CLIMB);
}

/// Only relations and their dice differ: everything else of the turn is as
/// without the rule.
#[test]
fn nothing_but_relations_changes() {
    let sides = [(ATTACKER, NUCLEAR)];
    let play = |past| turn(game(Edition::V1_3, CROWD, Controller::Human), &sides, past);
    let ((_, on), (_, off)) = (play(PastRules::default()), play(before()));
    assert_eq!(on.ground, off.ground);
    let differ = on.hash.parts.iter().zip(&off.hash.parts);
    let differ: Vec<_> = differ.filter(|(a, b)| a != b).collect();
    assert_eq!(differ.len(), 1, "{differ:?}");
}

/// A game of the original's takes no roll and no row, whatever is used.
#[test]
fn a_game_of_the_originals_is_as_before() {
    let sides = [(ATTACKER, [true; 3]), (DEFENDER, [true; 3])];
    let play = |past| {
        turn(
            game(Edition::Original, CROWD, Controller::Human),
            &sides,
            past,
        )
        .1
        .hash
    };
    assert_eq!(play(PastRules::default()), play(before()));
}

/// A computer's own nuclear weapons, which it draws one time in ten, cost it
/// as much as a person's.
#[test]
fn computers_answer_for_their_own_use() {
    let mut used = 0;
    for seed in 0..60 {
        let play = |past| {
            let (mut s, ..) = game(Edition::V1_3, CROWD, Controller::Ai);
            s.seed = seed;
            let report = s.advance_by(&[], past);
            (s, report)
        };
        let ((on, report), (off, _)) = (play(PastRules::default()), play(before()));
        let battle = report
            .ground
            .iter()
            .find(|g| g.empires == [ATTACKER, DEFENDER]);
        let Some(battle) = battle else { continue };
        let cost = lost(&on, &off, ONLOOKER, ATTACKER);
        assert_eq!(cost, if battle.special[0][0] { -24 + CLIMB } else { 0 });
        used += usize::from(battle.special[0][0]);
    }
    assert!(used > 0);
}
