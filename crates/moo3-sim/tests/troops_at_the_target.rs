//! Troop transports already at a star its warships there pick as their target stay in
//! a computer empire's count of the troops bound for it in a game of version 1.3, and
//! not in one of the original's (original bug 31, plan row 10.26). On moo3-data's
//! made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, GameRng, ShipId, StarId, TaskForceId};
use moo3_data::rules::RuleSet;
use moo3_sim::diplomacy::{Relation, Stance};
use moo3_sim::fleet::{Design, FleetRules, HullKind, Rings, Ship, TaskForce};
use moo3_sim::ground::Trooper;
use moo3_sim::{
    Command, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer, PastRules,
    RaceRules,
};
use std::sync::Arc;

const ME: usize = 1;
const WARSHIP: u16 = 0;
const TRANSPORT: u16 = 1;

fn design(mission: u32, troop_capacity: i64) -> Design {
    Design {
        data: None,
        name: format!("Mission {mission}"),
        kind: HullKind::Star,
        mission,
        warp_speed: Fixed::from_int(40),
        colony_pods: 0,
        outpost_pods: 0,
        troop_capacity,
        hull_size: 0,
        bombard: Fixed::ZERO,
        cost: Fixed::from_int(10),
        deleted: false,
        obsolete: false,
        combat: Default::default(),
    }
}

fn ship(s: &mut GameState, design: u16, star: StarId) -> ShipId {
    let id = ShipId(s.fleets.ships.len() as u32);
    s.fleets.ships.push(Ship {
        id,
        owner: s.empires[ME].id,
        design,
        star,
        task_force: None,
        gone: false,
        regroup: 0,
        settle: None,
        people: None,
        orbit: None,
    });
    id
}

/// A task force of one ship of mine at `star`, made since my last orders.
fn task_force(s: &mut GameState, design: u16, star: StarId) -> TaskForceId {
    let id = TaskForceId(s.fleets.task_forces.len() as u32);
    let one = ship(s, design, star);
    s.fleets.ships[one.0 as usize].task_force = Some(id);
    s.fleets.task_forces.push(TaskForce {
        id,
        owner: s.empires[ME].id,
        name: String::new(),
        mission: 0,
        size: 0,
        stealth: 0,
        star,
        rings: Rings {
            core: vec![one],
            ..Default::default()
        },
        travel: None,
        route: Vec::new(),
        colonize: None,
        disbanded: false,
        disbanding: false,
        scrapping: false,
        expedition: false,
        duty: None,
        last_star: None,
        blocked: false,
        fresh: true,
        strike_orbit: None,
        landings: 0,
        troops: Vec::new(),
    });
    id
}

/// I am at war, and the enemy's home is the one star of theirs I may attack. A free
/// warship of mine is there, with `there` transports for ten units each. At home wait
/// 40 units and transports for the rest of 80, so each attack is to get 20.
fn game(edition: Edition, there: usize) -> (GameState, EmpireId, StarId) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut fleet = FleetRules::new(&g, &Default::default());
    // A transport is a ship of mission 7, which the made-up rules let in no core.
    fleet.task_forces.ships[7] = fleet.task_forces.ships[0].clone();
    fleet.task_forces.sizes[0].max = 30;
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(Arc::new(fleet)),
        ..GalaxyConfig::default()
    };
    let setup = |name: &str| EmpireSetup {
        name: name.into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let mut s = GameState::with_empires(4, &config, &[setup("E0"), setup("E1")]);
    let (me, home) = (s.empires[ME].id, s.empires[ME].home.unwrap());
    let (them, target) = (s.empires[ME + 1].id, s.empires[ME + 1].home.unwrap());
    s.fleets.ships.clear();
    s.fleets.task_forces.clear();
    for star in 0..s.galaxy.stars.len() as u32 {
        s.fog.explore(&mut s.galaxy, me, StarId(star));
    }
    s.empires[ME].designs = vec![design(0, 0), design(7, 10)];
    s.empires[ME].troop_pool = vec![Some(Trooper::default()); 40];
    s.empires[ME + 1].threatened_stars = vec![target];
    let mut sides: [moo3_sim::diplomacy::Side; 2] = Default::default();
    sides[0].border_policy = moo3_sim::diplomacy::TOTAL_WAR_FRONT;
    s.diplomacy.relations = vec![Relation {
        empires: (me, them),
        stance: Stance::War,
        contact: 1,
        relation: 0,
        base: 0,
        change: 0,
        war_turns: 1,
        peace_turns: 0,
        sides,
        war_declaration: None,
        peace: None,
        treaty: None,
        pronouncements: Vec::new(),
        trade: Vec::new(),
        trade_mult: Fixed::ONE,
    }];
    task_force(&mut s, WARSHIP, target);
    for _ in 0..there {
        task_force(&mut s, TRANSPORT, target);
    }
    for _ in there..8 {
        ship(&mut s, TRANSPORT, home);
    }
    (s, me, target)
}

/// The units sent to `target` from home, and how many task forces there are told to
/// attack it. Nothing there may be sent home.
fn sent(s: &GameState, me: EmpireId, target: StarId) -> (usize, usize) {
    let orders = moo3_sim::military_ai::deploy(s, me, &[], &mut GameRng::new(3));
    let units = orders.iter().filter_map(|c| match c {
        Command::FormTransport {
            units, target: t, ..
        } if *t == target => Some(units.len()),
        _ => None,
    });
    let told = orders
        .iter()
        .filter(|c| matches!(c, Command::SetDuty { kind: 5, target: t, .. } if *t == target));
    let home = |c: &&Command| matches!(c, Command::DisbandTaskForce { .. });
    assert_eq!(orders.iter().filter(home).count(), 0, "{orders:?}");
    (units.sum(), told.count())
}

#[test]
fn only_what_is_short_is_sent_after_transports_at_the_target() {
    for (there, short) in [(0, 20), (1, 10), (2, 0), (3, 0)] {
        let (s, me, target) = game(Edition::V1_3, there);
        let (units, told) = sent(&s, me, target);
        // A formation can come out a unit or two over.
        assert!((short..short + 3).contains(&units), "{there}: {units}");
        assert_eq!((units == 0, told), (short == 0, there + 1));
        let (s, me, target) = game(Edition::Original, there);
        let (units, told) = sent(&s, me, target);
        assert_eq!((units, told), (21, there + 1), "{there}, original");
    }
}

/// A whole turn: today's rule, and the one of earlier games of 1.3.
#[test]
fn the_rule_before_forgets_them_in_1_3_too() {
    let mut all = PastRules::ALL.into_iter();
    let before = all.find(|p| p.settlers_miscounted).unwrap();
    for (past, units) in [(PastRules::default(), 0), (before, 21)] {
        let (mut s, me, target) = game(Edition::V1_3, 2);
        let report = s.advance_by(&[], past);
        let sent = report.applied.iter().filter_map(|(who, c)| match c {
            Command::FormTransport {
                units, target: t, ..
            } if *t == target && *who == Issuer::Empire(me) => Some(units.len()),
            _ => None,
        });
        assert_eq!(sent.sum::<usize>(), units);
    }
}
