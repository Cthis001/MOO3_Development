//! An empire that cannot pay for its forces scraps only what covers the shortfall in
//! a game of version 1.3, and far more in one of the original's (original bug 30,
//! plan row 10.13): whole turns on moo3-data's made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, ShipId, TaskForceId};
use moo3_data::rules::fleet::upkeep;
use moo3_data::rules::senate::LawRules;
use moo3_data::rules::RuleSet;
use moo3_sim::fleet::{Design, FleetRules, HullKind, Ship, TaskForce};
use moo3_sim::ground::{GroundForce, Trooper};
use moo3_sim::reports::kind::MILITARY_MAINT_RESERVE_SCRAP;
use moo3_sim::senate::{seat, Bill, BillId};
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    PastRules, RaceRules, TurnReport,
};
use std::sync::Arc;

const ME: usize = 1;

/// Two people. The first has ten carriers in a task force at home, at 50 a turn
/// each and with room for two units, and ten in reserve at 10. Aboard are
/// twenty units of a division at 20 each.
fn game(edition: Edition) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut fleet = FleetRules::new(&g, &Default::default());
    let part = |n| Fixed::from_ratio(n, 64).unwrap();
    fleet.maintenance[upkeep::SHIPS_IN_RESERVE] = part(1);
    fleet.maintenance[upkeep::SHIPS_IN_SERVICE] = part(5);
    fleet.maintenance[upkeep::ARMIES_IN_RESERVE] = part(1);
    fleet.maintenance[upkeep::DIVISIONS_IN_SERVICE] = part(2);
    fleet.unit_prices = [Fixed::from_int(640); moo3_sim::ground::unit::COUNT];
    let mut races = RaceRules::new(&g, 2);
    Arc::make_mut(&mut races).senate.laws = vec![LawRules {
        id: "SenLaw01".into(),
        duration: 5,
        modifiers: moo3_data::rules::diplomacy::modifiers("FltMaint *= 0.5"),
        ..Default::default()
    }];
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(fleet)),
        ..GalaxyConfig::default()
    };
    let setup = |name: &str| EmpireSetup {
        name: name.into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let mut s = GameState::with_empires(4, &config, &[setup("E0"), setup("E1")]);
    let (me, home) = (s.empires[ME].id, s.empires[ME].home.unwrap());
    s.empires[ME].designs = vec![Design {
        data: None,
        name: "Carrier".into(),
        kind: HullKind::Star,
        mission: 1,
        warp_speed: Fixed::from_int(40),
        colony_pods: 0,
        outpost_pods: 0,
        troop_capacity: 2,
        hull_size: 0,
        bombard: Fixed::ZERO,
        cost: Fixed::from_int(640),
        deleted: false,
        obsolete: false,
        combat: Default::default(),
    }];
    for ship in s.fleets.ships.iter_mut().filter(|x| x.owner == me) {
        ship.gone = true;
    }
    for t in s.fleets.task_forces.iter_mut().filter(|t| t.owner == me) {
        (t.disbanded, t.rings) = (true, Default::default());
    }
    let id = TaskForceId(s.fleets.task_forces.len() as u32);
    let mut core = Vec::new();
    for i in 0..20 {
        let ship = ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(Ship {
            id: ship,
            owner: me,
            design: 0,
            star: home,
            task_force: (i < 10).then_some(id),
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        core.extend((i < 10).then_some(ship));
    }
    let force = GroundForce {
        empire: me,
        units: vec![Trooper::default(); 20],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    };
    s.fleets.task_forces.push(TaskForce {
        id,
        owner: me,
        name: String::new(),
        mission: 0,
        size: 0,
        stealth: 0,
        star: home,
        rings: moo3_sim::fleet::Rings {
            core,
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
        formed_with: None,
        troops: vec![force],
    });
    s.senate.seats = [seat::OUT; 32];
    s.senate.seats[0] = seat::ORION;
    s.senate.seats[ME] = seat::MEMBER;
    (s.senate.next_law, s.senate.term) = (1000, 1000);
    s
}

/// The game a turn on, when its upkeep is known, all paid for so far.
fn opened(mut s: GameState) -> GameState {
    s.empires[ME].maintenance = 1_000_000;
    let report = s.advance(&[]);
    assert!(!told(&s, &report));
    assert_eq!(forces(&s), (10, 10, 20));
    s
}

fn me(s: &GameState) -> EmpireId {
    s.empires[ME].id
}

/// The rules before this one.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.force_cuts_overshoot && !p.expeditions_may_start_at_zero)
        .unwrap()
}

/// My ships in task forces and in reserve, and my units aboard and in the pool.
fn forces(s: &GameState) -> (usize, usize, usize) {
    let mine = || {
        s.fleets
            .ships
            .iter()
            .filter(|x| x.owner == me(s) && !x.gone)
    };
    let serving = mine().filter(|x| x.task_force.is_some()).count();
    let active = s.fleets.task_forces.iter().filter(|t| t.owner == me(s));
    let aboard = active.flat_map(|t| &t.troops).map(|f| f.units.len());
    let pool = s.empires[ME].troop_pool.iter().flatten().count();
    (
        serving,
        mine().count() - serving,
        aboard.sum::<usize>() + pool,
    )
}

fn told(s: &GameState, report: &TurnReport) -> bool {
    let mut all = report.reports.iter();
    all.any(|r| r.empire == me(s) && r.kind == MILITARY_MAINT_RESERVE_SCRAP)
}

/// A turn on which I pay `short` less than my units cost, and order `also`.
fn short(s: &mut GameState, short: i64, also: &[Command], past: PastRules) -> TurnReport {
    let amount = u32::try_from(s.unit_upkeep(me(s)) - short).unwrap();
    let mut b = CommandBuffer::new(Issuer::Empire(me(s)), s.turn);
    b.push(Command::MaintenanceBudget { amount });
    b.commands.extend_from_slice(also);
    let report = s.advance_by(&[b], past);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    report
}

#[test]
fn a_fleet_loses_what_covers_the_shortfall_in_1_3() {
    let mut s = opened(game(Edition::V1_3));
    let owed = s.unit_upkeep(me(&s));
    assert_eq!(owed, 10 * 50 + 10 * 10 + 20 * 20);
    // The reserves are 100 of it, and two ships in service the rest.
    let report = short(&mut s, 200, &[], PastRules::default());
    assert!(told(&s, &report));
    assert_eq!(forces(&s), (8, 0, 20));
    let (ships, units) = (8 * 50, 16 * 20 + 4 * 10);
    assert_eq!(s.unit_upkeep(me(&s)), ships + units);
    assert!(ships + units <= owed - 200);
    // The four that two carriers had room for wait in the pool.
    let pool = s.empires[ME].troop_pool.iter().flatten();
    assert_eq!(pool.filter(|u| u.regroup > 0).count(), 4);
}

/// As counted in reserve, 100 more is all ten ships, and with them go all the
/// troops.
#[test]
fn a_fleet_loses_far_more_in_the_original() {
    let mut s = opened(game(Edition::Original));
    let mut old = s.clone();
    let report = short(&mut s, 200, &[], PastRules::default());
    assert!(told(&s, &report));
    assert_eq!(forces(&s), (0, 0, 0));
    // The rule of before is the same there, to the last die.
    let then = short(&mut old, 200, &[], before());
    assert_eq!(report.hash, then.hash);
    for _ in 0..3 {
        let (a, b) = (s.advance(&[]), old.advance_by(&[], before()));
        assert_eq!(a.hash, b.hash);
    }
}

#[test]
fn a_1_3_game_of_the_build_before_plays_as_it_did() {
    let mut s = opened(game(Edition::V1_3));
    short(&mut s, 200, &[], before());
    assert_eq!(forces(&s), (0, 0, 0));
}

/// What the turn's orders took off the cost is not scrapped for again.
#[test]
fn what_the_orders_saved_counts_in_1_3() {
    for (edition, past, want) in [
        (
            Edition::V1_3,
            PastRules::default(),
            [(10, 5, 20), (0, 10, 0)],
        ),
        (Edition::V1_3, before(), [(10, 0, 20), (0, 5, 0)]),
        (
            Edition::Original,
            PastRules::default(),
            [(10, 0, 20), (0, 5, 0)],
        ),
    ] {
        let s = opened(game(edition));
        // Five ships in reserve, marked to be scrapped.
        let mine = s.fleets.ships.iter().filter(|x| x.owner == me(&s));
        let spare = mine.filter(|x| !x.gone && x.task_force.is_none());
        let marked = Command::ScrapShips {
            ships: spare.take(5).map(|x| x.id).collect(),
            on: true,
        };
        // The task force, sent to look for Antarans.
        let mut all = s.fleets.task_forces.iter();
        let force = all.find(|t| t.owner == me(&s) && t.active()).unwrap();
        let away = Command::SendExpedition {
            task_force: force.id,
        };
        for (order, want) in [marked, away].into_iter().zip(want) {
            let sent = matches!(order, Command::SendExpedition { .. });
            let mut s = s.clone();
            let report = short(&mut s, 50, &[order], past);
            let calm = edition == Edition::V1_3 && !past.force_cuts_overshoot;
            assert_eq!(told(&s, &report), !calm);
            let (serving, reserve, units) = forces(&s);
            let left = if sent {
                (0, reserve, 0)
            } else {
                (serving, reserve, units)
            };
            assert_eq!(left, want, "{edition:?}, away: {sent}");
        }
    }
}

/// A law by which ships cost half makes each save half.
#[test]
fn a_law_on_fleets_counts_in_1_3() {
    let mut s = game(Edition::V1_3);
    let mut bill = Bill::new(BillId::Law(0), None, None);
    bill.turns = 5;
    s.senate.laws.push(bill);
    let mut s = opened(s);
    let owed = s.unit_upkeep(me(&s));
    assert_eq!(owed, 10 * 25 + 10 * 5 + 20 * 20);
    short(&mut s, 150, &[], PastRules::default());
    assert_eq!(forces(&s), (6, 0, 20));
}
