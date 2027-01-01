//! An Antaran expedition sent from a black hole's own system arrives the next
//! turn in a game of version 1.3 and never in one of the original's (original bug
//! 163, plan row 10.27), on moo3-data's made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{Fixed, ShipId, StarId, TaskForceId};
use moo3_data::rules::RuleSet;
use moo3_sim::antarans::{phase, Expedition};
use moo3_sim::fleet::{Design, FleetRules, HullKind, StartRow};
use moo3_sim::galaxy::StarKind;
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    PastRules, RaceRules,
};
use std::sync::Arc;

const ME: usize = 1;
const COMPUTER: usize = 2;

/// A person and a computer, and no black hole anywhere. Expeditions that have
/// arrived go on searching.
fn game(edition: Edition) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let design = |name: &str, kind, mission| {
        Some(Design {
            data: None,
            name: name.into(),
            kind,
            mission,
            warp_speed: Fixed::from_int(40),
            colony_pods: i64::from(name == "Colony"),
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::from_int(50),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        })
    };
    let made = [
        design("Colony", HullKind::Star, 2),
        design("Scout", HullKind::Star, 1),
        design("Guard", HullKind::System, 3),
        design("Special", HullKind::Star, 0),
    ];
    let mut fleet = FleetRules::new(&g, &Default::default());
    let rows = g.starting_ships.designs.iter().zip(made);
    fleet.start = rows
        .map(|(r, design)| StartRow {
            design,
            count: r.count,
            species: r.species,
            race: r.race,
        })
        .collect();
    let mut races = RaceRules::new(&g, 2);
    Arc::make_mut(&mut races).antarans.phases = [[1, 0, 0]; 3];
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(fleet)),
        ..GalaxyConfig::default()
    };
    let setup = |name: &str, controller| EmpireSetup {
        name: name.into(),
        controller,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let setups = [setup("E0", Controller::Human), setup("E1", Controller::Ai)];
    let mut s = GameState::with_empires(4, &config, &setups);
    for star in &mut s.galaxy.stars {
        if star.kind == StarKind::BlackHole {
            star.kind = StarKind::Normal;
        }
    }
    s
}

/// The rules before this one.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.expeditions_may_start_at_zero).unwrap()
}

/// The person's first task force with ships, moved to `star`.
fn force_at(s: &mut GameState, star: StarId) -> TaskForceId {
    let me = s.empires[ME].id;
    let mut all = s.fleets.task_forces.iter_mut();
    let t = all.find(|t| t.owner == me && !t.rings.is_empty()).unwrap();
    (t.star, t.colonize) = (star, None);
    for ship in &mut s.fleets.ships {
        if ship.task_force == Some(t.id) {
            ship.star = star;
        }
    }
    t.id
}

fn orders(s: &GameState, command: Command) -> [CommandBuffer; 1] {
    let mut b = CommandBuffer::new(Issuer::Empire(s.empires[ME].id), s.turn);
    b.push(command);
    [b]
}

/// The expedition out after the person orders `command`.
fn sent(s: &mut GameState, command: Command, past: PastRules) -> Expedition {
    let report = s.advance_by(&orders(s, command), past);
    let me = Issuer::Empire(s.empires[ME].id);
    let refused = report.rejected.iter().filter(|r| r.issuer == me);
    assert_eq!(refused.count(), 0, "{:?}", report.rejected);
    s.antarans.expeditions[0]
}

/// What becomes of a task force sent from a black hole.
fn from_a_hole(edition: Edition, past: PastRules) -> (GameState, Expedition) {
    let mut s = game(edition);
    let star = s.empires[ME].home.unwrap();
    s.galaxy.stars[star.0 as usize].kind = StarKind::BlackHole;
    let task_force = force_at(&mut s, star);
    let x = sent(&mut s, Command::SendExpedition { task_force }, past);
    (s, x)
}

#[test]
fn from_a_black_hole_it_arrives_the_next_turn_in_1_3() {
    let (_, x) = from_a_hole(Edition::V1_3, PastRules::default());
    assert_eq!((x.phase, x.countdown), (phase::DESTINATION, 0));
}

#[test]
fn from_a_black_hole_it_never_arrives_in_the_original() {
    let (mut s, x) = from_a_hole(Edition::Original, PastRules::default());
    assert_eq!((x.phase, x.countdown), (phase::TRAVEL, -1));
    for _ in 0..20 {
        s.advance_turn();
    }
    let x = s.antarans.expeditions[0];
    assert_eq!((x.phase, x.countdown), (phase::TRAVEL, -21));
}

#[test]
fn a_1_3_game_of_the_build_before_plays_as_it_did() {
    let (_, x) = from_a_hole(Edition::V1_3, before());
    assert_eq!((x.phase, x.countdown), (phase::TRAVEL, -1));
}

/// DEPLOY EXPEDITION and the computer empires form the force with the order.
#[test]
fn one_formed_at_a_black_hole_goes_by_the_same_rule() {
    for (edition, want) in [
        (Edition::V1_3, (phase::DESTINATION, 0)),
        (Edition::Original, (phase::TRAVEL, -1)),
    ] {
        let mut s = game(edition);
        let me = s.empires[ME].id;
        let star = s.empires[ME].home.unwrap();
        s.galaxy.stars[star.0 as usize].kind = StarKind::BlackHole;
        warships(&mut s, ME, 30);
        let order = moo3_sim::military_ai::expedition_of_size(&s, me, 0, &[]).unwrap();
        assert!(matches!(order, Command::FormExpedition { star: at, .. } if at == star));
        let x = sent(&mut s, order, PastRules::default());
        assert_eq!((x.phase, x.countdown), want, "{edition:?}");
    }
}

/// Gives an empire `n` more warships in reserve at its home.
fn warships(s: &mut GameState, of: usize, n: usize) {
    let me = s.empires[of].id;
    let designs = &s.empires[of].designs;
    let warship = |x: &&moo3_sim::fleet::Ship| {
        let d = &designs[usize::from(x.design)];
        x.owner == me && !x.gone && d.kind == HullKind::Star && d.name == "Scout"
    };
    let mut one = s.fleets.ships.iter().find(warship).unwrap().clone();
    (one.task_force, one.regroup) = (None, 0);
    one.star = s.empires[of].home.unwrap();
    for _ in 0..n {
        let id = ShipId(s.fleets.ships.len() as u32);
        s.fleets
            .ships
            .push(moo3_sim::fleet::Ship { id, ..one.clone() });
    }
}

#[test]
fn a_computers_expedition_goes_by_the_same_rule() {
    for (edition, want) in [
        (Edition::V1_3, (phase::DESTINATION, 0)),
        (Edition::Original, (phase::TRAVEL, -1)),
    ] {
        let mut s = game(edition);
        let them = s.empires[COMPUTER].id;
        let star = s.empires[COMPUTER].home.unwrap();
        s.galaxy.stars[star.0 as usize].kind = StarKind::BlackHole;
        warships(&mut s, COMPUTER, 200);
        s.advance_turn();
        let mut out = s.antarans.expeditions.iter();
        let x = out.find(|x| x.empire == them).expect("it sends one");
        assert_eq!((x.phase, x.countdown), want, "{edition:?}");
    }
}

/// With no black hole the way leads to the star farthest from Orion, and from
/// that one it is no way at all either. From every other star an expedition is
/// on its way as long in both versions.
#[test]
fn from_the_farthest_star_it_arrives_too() {
    let (new, old) = (game(Edition::V1_3), game(Edition::Original));
    let mut lost = 0;
    for star in (0..new.galaxy.stars.len() as u32).map(StarId) {
        let [ours, theirs] = [&new, &old].map(|s| {
            let mut s = s.clone();
            let task_force = force_at(&mut s, star);
            sent(
                &mut s,
                Command::SendExpedition { task_force },
                PastRules::default(),
            )
        });
        if theirs.countdown < 0 {
            lost += 1;
            assert_eq!((ours.phase, ours.countdown), (phase::DESTINATION, 0));
        } else {
            assert_eq!(ours, theirs, "from star {}", star.0);
        }
    }
    assert_eq!(lost, 1, "the farthest star alone");
}
