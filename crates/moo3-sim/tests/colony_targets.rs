//! The colony and outpost target lists (plan 8.10): the Planets tab's Send
//! Colony Ship and Send Outpost Ship put planets on them, and the empire's
//! military sends ships there. On moo3-data's made-up fixtures.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, ShipId, StarId, TaskForceId};
use moo3_data::RuleSet;
use moo3_sim::fleet::{Design, FleetRules, HullKind, Ship, StartRow, TaskForce};
use moo3_sim::system::Planet;
use moo3_sim::targets::Target;
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    PastRules, RaceRules, TurnReport,
};

/// Designs by place: a colony and an outpost starship, then a colony and an
/// outpost ship that stay in their system.
const COLONY: u16 = 0;
const OUTPOST: u16 = 1;
const LOCAL_COLONY: u16 = 2;
const LOCAL_OUTPOST: u16 = 3;

fn design(name: &str, kind: HullKind, pods: (i64, i64)) -> Design {
    Design {
        data: None,
        name: name.into(),
        kind,
        mission: 2,
        // Slow, so that a task force is still on its way a turn later.
        warp_speed: Fixed::ONE,
        colony_pods: pods.0,
        outpost_pods: pods.1,
        troop_capacity: 0,
        hull_size: 0,
        bombard: Fixed::ZERO,
        cost: Fixed::from_int(50),
        deleted: false,
        obsolete: false,
        combat: Default::default(),
    }
}

struct Game {
    s: GameState,
    me: EmpireId,
    home: StarId,
}

impl Game {
    /// Two people. The second (`me`) has the four designs above and no
    /// ships; each colony pod lands `share` units on any planet.
    fn new(share: Fixed) -> Self {
        Self::of(Edition::Original, share)
    }

    fn of(edition: Edition, share: Fixed) -> Self {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
        let mut task_forces = g.task_forces.clone();
        // The fixture has three missions; colony and outpost task forces
        // are the original's rows 6 and 7.
        let settle = task_forces.missions[2].clone();
        task_forces.missions.resize(8, settle);
        let mut colonists = moo3_sim::colonize::Colonists::from_data(&g.colonists);
        colonists.colony = [share; 8];
        let fleet = FleetRules {
            start: Vec::<StartRow>::new(),
            start_task_forces: Vec::new(),
            task_forces,
            travel: moo3_sim::travel::TravelCosts::from_data(&g.star_lanes.speed),
            colonists,
            weapons: Vec::new(),
            design: None,
            maintenance: g.maintenance,
            unit_prices: moo3_sim::ground::unit_prices(&g.tech),
            scrap_values: g.scrap_values,
            guardian: None,
        };
        let config = GalaxyConfig {
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 2)),
            fleet: Some(std::sync::Arc::new(fleet)),
            edition,
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Human,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(5, &config, &setups);
        s.empires[1].designs = vec![
            design("Colony", HullKind::Star, (1, 0)),
            design("Outpost", HullKind::Star, (0, 1)),
            design("Local Colony", HullKind::System, (1, 0)),
            design("Local Outpost", HullKind::System, (0, 1)),
        ];
        s.empires[1].treasury = 1_000_000;
        s.empires[1].maintenance = 1_000_000;
        let me = s.empires[1].id;
        let home = s.empires[1].home.unwrap();
        Self { s, me, home }
    }

    fn turn(&mut self, commands: &[Command]) -> TurnReport {
        let mut b = CommandBuffer::new(Issuer::Empire(self.me), self.s.turn);
        for c in commands {
            b.push(c.clone());
        }
        self.s.advance(&[b])
    }

    fn ship(&mut self, design: u16) -> ShipId {
        let id = ShipId(self.s.fleets.ships.len() as u32);
        self.s.fleets.ships.push(Ship {
            id,
            owner: self.me,
            design,
            star: self.home,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            orbit: None,
            people: None,
        });
        id
    }

    fn free_planets(&self, star: StarId) -> Vec<u8> {
        let system = self.s.galaxy.systems[star.0 as usize].as_ref();
        let planets = system.iter().flat_map(|s| &s.planets);
        planets
            .filter(|p| p.owner.is_none() && p.body.regions.len() > 1)
            .map(|p| p.orbit)
            .collect()
    }

    /// A free planet at home.
    fn near(&self) -> (StarId, u8) {
        (self.home, self.free_planets(self.home)[0])
    }

    /// A free planet one star lane from home, its system explored.
    fn far(&mut self) -> (StarId, u8) {
        let next = |l: &moo3_sim::Lane| match (l.from == self.home, l.to == self.home) {
            (true, _) => Some(l.to),
            (_, true) => Some(l.from),
            _ => None,
        };
        let ends = self.s.galaxy.lanes.iter().filter_map(next);
        let star = ends
            .into_iter()
            .find(|&n| !self.free_planets(n).is_empty())
            .unwrap();
        self.s.fog.explore(&mut self.s.galaxy, self.me, star);
        (star, self.free_planets(star)[0])
    }

    fn planet(&mut self, (star, orbit): (StarId, u8)) -> &mut Planet {
        let system = self.s.galaxy.systems[star.0 as usize].as_mut().unwrap();
        system
            .planets
            .iter_mut()
            .find(|p| p.orbit == orbit)
            .unwrap()
    }

    /// My task forces on their way to settle, by id.
    fn sent(&self) -> Vec<TaskForce> {
        let all = self.s.fleets.task_forces.iter();
        all.filter(|t| t.owner == self.me && t.active() && t.colonize.is_some())
            .cloned()
            .collect()
    }

    fn colony_list(&self) -> &[Target] {
        &self.s.empires[1].colony_targets
    }

    fn outpost_list(&self) -> &[Target] {
        &self.s.empires[1].outpost_targets
    }
}

fn colony((star, orbit): (StarId, u8), on: bool) -> Command {
    Command::SetColonyTarget { star, orbit, on }
}

fn outpost((star, orbit): (StarId, u8), on: bool) -> Command {
    Command::SetOutpostTarget { star, orbit, on }
}

fn target((star, orbit): (StarId, u8), sent: u8) -> Target {
    Target { star, orbit, sent }
}

fn half() -> Fixed {
    Fixed::ONE.div_int(2)
}

#[test]
fn a_planet_goes_on_a_list_once_and_comes_off_it() {
    let mut g = Game::new(Fixed::ONE);
    let (a, b) = (g.near(), g.far());
    g.turn(&[colony(b, true), colony(a, true), colony(b, true)]);
    assert_eq!(g.colony_list(), [target(b, 0), target(a, 0)]);
    assert!(g.outpost_list().is_empty());
    g.turn(&[outpost(b, true), colony(b, false)]);
    assert_eq!(g.colony_list(), [target(a, 0)]);
    assert_eq!(g.outpost_list(), [target(b, 0)]);
    let other = &g.s.empires[2];
    assert!(other.colony_targets.is_empty() && other.outpost_targets.is_empty());
    // Taking off a planet that is not there changes nothing.
    let r = g.turn(&[colony(b, false), outpost(b, false), colony(a, false)]);
    assert!(r.rejected.is_empty());
    assert!(g.colony_list().is_empty() && g.outpost_list().is_empty());
}

#[test]
fn a_target_must_be_a_planet() {
    let mut g = Game::new(Fixed::ONE);
    let nowhere = [(g.home, 250), (StarId(9999), 0)];
    for t in nowhere {
        assert_eq!(
            g.turn(&[colony(t, true), outpost(t, true)]).rejected.len(),
            2
        );
    }
    assert!(g.colony_list().is_empty() && g.outpost_list().is_empty());
}

#[test]
fn lists_are_in_the_state_hash_only_when_they_hold_something() {
    let g = Game::new(Fixed::ONE);
    let at = target(g.near(), 0);
    let plain = g.s.state_hash().full;
    let with = |change: fn(&mut GameState, Target)| {
        let mut s = g.s.clone();
        change(&mut s, at);
        s.state_hash().full
    };
    let on_colony = with(|s, t| s.empires[1].colony_targets.push(t));
    let on_outpost = with(|s, t| s.empires[1].outpost_targets.push(t));
    let sent = with(|s, t| {
        let t = Target { sent: 1, ..t };
        s.empires[1].outpost_targets.push(t);
    });
    let all = [plain, on_colony, on_outpost, sent];
    let distinct: std::collections::BTreeSet<_> = all.into_iter().collect();
    assert_eq!(distinct.len(), 4);
}

#[test]
fn a_colony_ship_built_later_goes_to_the_listed_planet() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    g.turn(&[colony(at, true)]);
    g.turn(&[]);
    assert!(g.sent().is_empty());
    assert_eq!(g.colony_list(), [target(at, 0)]);
    let ship = g.ship(COLONY);
    let r = g.turn(&[]);
    let sent = g.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].colonize, sent[0].mission), (Some(at), 6));
    assert_eq!(
        g.s.fleets.ships[ship.0 as usize].task_force,
        Some(sent[0].id)
    );
    assert_eq!(g.colony_list(), [target(at, 100)]);
    // Its owner is told, as the original's military tells it.
    let kind = moo3_sim::reports::kind::COLONY_TF_CHRISTENED;
    assert!(r
        .reports
        .iter()
        .chain(&g.turn(&[]).reports)
        .any(|r| r.kind == kind));
}

#[test]
fn colony_ships_go_until_the_planet_has_its_hundred_percent() {
    let mut g = Game::new(half());
    let at = g.far();
    for _ in 0..4 {
        g.ship(COLONY);
    }
    g.turn(&[colony(at, true)]);
    assert_eq!(g.sent().len(), 2);
    assert_eq!(g.colony_list(), [target(at, 100)]);
    g.turn(&[]);
    assert_eq!(g.sent().len(), 2);
}

#[test]
fn one_outpost_ship_goes_to_an_outpost_target() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    g.ship(OUTPOST);
    g.ship(OUTPOST);
    g.turn(&[outpost(at, true)]);
    let sent = g.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].colonize, sent[0].mission), (Some(at), 7));
    assert_eq!(g.outpost_list(), [target(at, 1)]);
    g.turn(&[]);
    assert_eq!(g.sent().len(), 1);
}

#[test]
fn each_list_takes_only_its_own_kind_of_ship() {
    let mut g = Game::new(Fixed::ONE);
    let (a, b) = (g.near(), g.far());
    g.ship(COLONY);
    g.turn(&[outpost(b, true)]);
    assert!(g.sent().is_empty());
    g.turn(&[outpost(b, false)]);
    for s in &mut g.s.fleets.ships {
        s.gone = true;
    }
    g.ship(OUTPOST);
    g.turn(&[colony(a, true)]);
    assert!(g.sent().is_empty());
}

#[test]
fn taking_a_planet_off_the_list_calls_no_ship_back() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.sent().len(), 1);
    g.turn(&[colony(at, false)]);
    assert_eq!(g.sent().len(), 1);
    assert!(g.colony_list().is_empty());
    // Put on again, the ship under way counts.
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 100)]);
    assert_eq!(g.sent().len(), 1);
}

#[test]
fn a_new_entry_counts_the_people_already_there() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    let me = g.me;
    let r = &mut g.planet(at).body.regions[0];
    (r.holder, r.population) = (Some(me), Fixed::from_ratio(3, 8).unwrap());
    let mut next = g.s.clone();
    let mut b = CommandBuffer::new(Issuer::Empire(me), next.turn);
    b.push(colony(at, true));
    next.advance(&[b]);
    // 37.5 rounds to 38.
    assert_eq!(next.empires[1].colony_targets, [target(at, 38)]);
}

#[test]
fn a_disbanded_task_force_gives_its_share_back() {
    let mut g = Game::new(half());
    let at = g.far();
    g.ship(COLONY);
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 100)]);
    let gone = g.sent()[0].id;
    g.turn(&[Command::DisbandTaskForce { task_force: gone }]);
    let left: Vec<TaskForceId> = g.sent().iter().map(|t| t.id).collect();
    assert!(!left.contains(&gone));
    // The other one's half is still counted.
    let covered = 50 * left.len() as u8;
    assert_eq!(g.colony_list(), [target(at, covered)]);
}

/// CANCEL COLONY and CANCEL OUTPOST: order 73 with mission -1.
#[test]
fn a_task_force_called_back_settles_nothing_and_keeps_its_way() {
    let mut g = Game::new(half());
    let at = g.far();
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 50)]);
    let before = g.sent()[0].clone();
    let back = Command::CallBackSettlers {
        task_force: before.id,
    };
    // Another empire cannot call it back.
    let other = g.s.empires[2].id;
    let mut s = g.s.clone();
    let mut b = CommandBuffer::new(Issuer::Empire(other), s.turn);
    b.push(back.clone());
    s.advance(&[b]);
    let same = |t: &&TaskForce| t.id == before.id;
    assert!(s.fleets.task_forces.iter().find(same).unwrap().colonize == Some(at));
    // Off the list, or the military would send it again at once.
    g.turn(&[colony(at, false), back]);
    let now = g.s.fleets.task_forces.iter().find(same).unwrap();
    assert!(now.active() && now.colonize.is_none());
    assert!(now.travel.is_some() || now.star == at.0, "still on its way");
}

/// My first task force on its way to settle is destroyed.
fn lose(g: &mut Game) {
    let t = g.sent()[0].id.0 as usize;
    let rings = std::mem::take(&mut g.s.fleets.task_forces[t].rings);
    let ships = rings.core.iter().chain(&rings.escorts);
    for id in ships.chain(&rings.pickets) {
        let s = &mut g.s.fleets.ships[id.0 as usize];
        (s.gone, s.task_force) = (true, None);
    }
}

/// The original takes a dead ship out of its task force before it works
/// out what share to give back: an outpost target is open again, a colony
/// target stays covered (docs/original-bugs.md).
#[test]
fn only_a_lost_outpost_ship_is_replaced() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    g.ship(OUTPOST);
    g.turn(&[outpost(at, true)]);
    let first = g.sent()[0].id;
    lose(&mut g);
    let second = g.ship(OUTPOST);
    g.turn(&[]);
    let now = g.sent();
    assert_eq!(now.len(), 1);
    assert_ne!(now[0].id, first);
    assert_eq!(
        g.s.fleets.ships[second.0 as usize].task_force,
        Some(now[0].id)
    );

    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    lose(&mut g);
    g.ship(COLONY);
    g.turn(&[]);
    assert!(g.sent().is_empty());
    assert_eq!(g.colony_list(), [target(at, 100)]);
}

#[test]
fn a_planet_with_an_owner_leaves_both_lists() {
    let mut g = Game::new(Fixed::ONE);
    let (a, b) = (g.near(), g.far());
    g.turn(&[
        colony(a, true),
        outpost(a, true),
        colony(b, true),
        outpost(b, true),
    ]);
    let other = g.s.empires[2].id;
    let p = g.planet(a);
    p.owner = Some(other);
    p.body.regions[0].holder = Some(other);
    p.body.regions[0].population = Fixed::from_int(3);
    g.turn(&[]);
    assert_eq!(g.colony_list(), [target(b, 0)]);
    assert_eq!(g.outpost_list(), [target(b, 0)]);
    // One's own outpost only leaves the outpost list.
    let me = g.me;
    let p = g.planet(b);
    p.outpost = Some(0);
    p.body.regions[0].holder = Some(me);
    p.body.regions[0].population = Fixed::from_ratio(1, 4).unwrap();
    g.turn(&[]);
    assert_eq!(g.colony_list(), [target(b, 0)]);
    assert!(g.outpost_list().is_empty());
}

#[test]
fn system_ships_at_the_listed_planets_star_are_sent_there() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.near();
    let ship = g.ship(LOCAL_COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.s.fleets.ships[ship.0 as usize].settle, Some(at.1));
    assert_eq!(g.colony_list(), [target(at, 100)]);
    // Not the advisers' own choice, so it is not on their list.
    assert!(g.s.empires[1].settling.is_empty());

    let mut g = Game::new(Fixed::ONE);
    let at = g.near();
    let ship = g.ship(LOCAL_OUTPOST);
    g.turn(&[outpost(at, true)]);
    assert_eq!(g.s.fleets.ships[ship.0 as usize].settle, Some(at.1));
    assert_eq!(g.outpost_list(), [target(at, 1)]);
    g.turn(&[]);
    assert_eq!(g.planet(at).outpost_of(), Some(g.me));
    assert!(g.outpost_list().is_empty());
}

#[test]
fn an_idle_task_force_at_the_star_is_sent_to_the_planet() {
    for (d, on, mission) in [(COLONY, true, 6), (OUTPOST, false, 7)] {
        let mut g = Game::new(Fixed::ONE);
        let at = g.near();
        let ship = g.ship(d);
        g.turn(&[Command::FormTaskForce {
            star: g.home,
            mission,
            size: 0,
        }]);
        let tf = g.s.fleets.ships[ship.0 as usize].task_force.unwrap();
        g.turn(&[if on {
            colony(at, true)
        } else {
            outpost(at, true)
        }]);
        assert_eq!(g.sent().iter().map(|t| t.id).collect::<Vec<_>>(), [tf]);
        assert_eq!(g.sent()[0].colonize, Some(at));
    }
}

#[test]
fn a_ship_that_finds_no_room_takes_its_planet_off_the_lists() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.near();
    g.ship(COLONY);
    g.turn(&[colony(at, true), outpost(at, true)]);
    assert_eq!(g.sent().len(), 1);
    let other = g.s.empires[2].id;
    for r in &mut g.planet(at).body.regions {
        (r.holder, r.population) = (Some(other), Fixed::from_ratio(1, 8).unwrap());
    }
    g.turn(&[]);
    assert!(g.colony_list().is_empty() && g.outpost_list().is_empty());
}

#[test]
fn the_policy_sends_its_own_ships_elsewhere() {
    let mut g = Game::new(Fixed::ONE);
    g.s.turn = 20;
    let at = g.near();
    for _ in 0..3 {
        g.ship(COLONY);
    }
    g.turn(&[Command::SetAutoColonize { on: true }, colony(at, true)]);
    let to_it = g.sent().iter().filter(|t| t.colonize == Some(at)).count();
    assert_eq!(to_it, 1);
    assert_eq!(g.colony_list(), [target(at, 100)]);
}

/// Order 36 runs on into order 67 with a percent of 0.
#[test]
fn a_migration_order_opens_the_colony_target_again() {
    let mut g = Game::new(Fixed::ONE);
    let at = g.far();
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 100)]);
    let (star, orbit) = at;
    g.turn(&[Command::SetMigrationTarget {
        star,
        orbit,
        on: false,
    }]);
    assert_eq!(g.colony_list(), [target(at, 0)]);
}

/// The percent is kept in a byte with no limit that works.
#[test]
fn a_percent_over_255_wraps() {
    let mut g = Game::new(Fixed::from_int(3));
    let at = g.far();
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 44)]);
}

#[test]
fn a_computer_empire_that_takes_over_serves_the_lists() {
    let mut g = Game::new(Fixed::ONE);
    g.s.turn = 20;
    let at = g.far();
    g.s.empires[1].colony_targets.push(target(at, 0));
    g.s.empires[1].controller = Controller::Ai;
    g.ship(COLONY);
    g.s.advance(&[]);
    assert!(g.sent().iter().any(|t| t.colonize == Some(at)));
    assert_eq!(g.colony_list(), [target(at, 100)]);
}

#[test]
fn two_machines_agree() {
    let mut g = Game::new(half());
    let (a, b) = (g.near(), g.far());
    let mut other = g.s.clone();
    let turns = [
        vec![colony(a, true), colony(b, true), outpost(b, true)],
        vec![outpost(a, true)],
        vec![colony(a, false)],
        vec![],
        vec![outpost(b, false)],
    ];
    for commands in turns {
        for d in [COLONY, OUTPOST, LOCAL_COLONY] {
            let id = g.ship(d);
            other
                .fleets
                .ships
                .push(g.s.fleets.ships[id.0 as usize].clone());
        }
        let mut b = CommandBuffer::new(Issuer::Empire(g.me), g.s.turn);
        for c in commands {
            b.push(c);
        }
        let sent = CommandBuffer::decode(&b.encode()).unwrap();
        assert_eq!(sent, b);
        assert_eq!(g.s.advance(&[b]).hash, other.advance(&[sent]).hash);
    }
}

#[test]
fn a_task_force_without_ships_leaves_the_list_and_its_place() {
    let mut g = Game::new(half());
    g.ship(COLONY);
    let far = g.far();
    g.turn(&[colony(far, true)]);
    let lost = g.sent()[0].id;
    let made = &g.s.fleets.task_forces[lost.0 as usize];
    let (name, places) = (made.name.clone(), g.s.fleets.places_of(g.me));
    assert!(name.ends_with("  Col Det"), "{name}");
    assert_eq!(name, format!("{}  Col Det", places - 1));

    // Lost, as a space battle leaves it: the ship gone, the rings empty.
    let ship = made.rings.core[0];
    g.s.fleets.ships[ship.0 as usize].gone = true;
    g.s.fleets.ships[ship.0 as usize].task_force = None;
    g.s.fleets.task_forces[lost.0 as usize].rings = Default::default();
    g.turn(&[]);
    let gone = &g.s.fleets.task_forces[lost.0 as usize];
    assert!(!gone.active());
    assert!(gone.colonize.is_none() && gone.travel.is_none() && gone.route.is_empty());

    // The next one takes the empty place: the list is no longer than it
    // was, and the name says so.
    let other = g.ship(COLONY);
    let form = Command::FormColonyTaskForce {
        ship: other,
        star: None,
        target: None,
        route: Vec::new(),
    };
    let report = g.turn(&[form]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    assert_eq!(g.s.fleets.places_of(g.me), places);
    let next = g.s.fleets.task_forces.last().unwrap();
    assert_eq!(next.name, format!("{places}  Col Det"));
}

/// The computer has both empires as the turn opens, and I end it: auto-run was
/// stopped, a save made during one was loaded, or I am back in a network game.
fn opened_by_the_computer() -> Game {
    let mut g = Game::new(Fixed::ONE);
    let ids = [g.me, g.s.empires[2].id];
    let away = ids.map(|empire| Command::HandOver {
        empire,
        controller: Controller::Ai,
    });
    g.s.advance(&[system(&g.s, away.to_vec())]);
    assert_eq!(g.s.empires[1].controller, Controller::Ai);
    g
}

fn system(s: &GameState, commands: Vec<Command>) -> CommandBuffer {
    CommandBuffer {
        issuer: Issuer::System,
        turn: s.turn,
        commands,
    }
}

fn hand(empire: EmpireId, controller: Controller) -> Command {
    Command::SetController { empire, controller }
}

/// My advisers still set that turn's budgets, so no ships go for want of
/// maintenance, and I saw it before I ended the turn.
#[test]
fn ships_are_paid_for_on_the_turn_the_empire_is_mine_again() {
    let mut g = opened_by_the_computer();
    let me = g.me;
    for _ in 0..10 {
        g.ship(COLONY);
    }
    let rules = std::sync::Arc::make_mut(g.s.fleet_rules.as_mut().unwrap());
    rules.maintenance = [Fixed::ONE; 10];
    let owed = g.s.unit_upkeep(me);
    g.s.empires[1].maintenance = 0;
    assert!(owed > 1, "{owed}");
    let ships = |s: &GameState| {
        let all = s.fleets.ships.iter();
        all.filter(|x| x.owner == me && !x.gone).count()
    };
    let told = |r: &TurnReport| {
        let scrap = moo3_sim::reports::kind::MILITARY_MAINT_RESERVE_SCRAP;
        let mut all = r.reports.iter();
        all.any(|r| r.empire == me && r.kind == scrap)
    };
    let had = ships(&g.s);
    let back = [system(&g.s, vec![hand(me, Controller::Human)])];

    let shown = g.s.opened_for(me);
    assert_eq!(shown.empires[1].controller, Controller::Human);
    assert_eq!(shown.empires[1].maintenance, owed);

    let mut now = g.s.clone();
    let report = now.advance(&back);
    assert!(!told(&report));
    assert_eq!(ships(&now), had);

    // Saves from before play as they did.
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    let past = builds.find(|p| p.back_without_advisers).unwrap();
    let mut then = g.s.clone();
    assert!(told(&then.advance_by(&back, past)));
    assert!(ships(&then) < had);
}

/// Gone and back in one turn that opened as mine: my advisers had their say.
#[test]
fn advisers_give_a_turn_their_orders_once() {
    let mut g = Game::new(Fixed::ONE);
    let me = g.me;
    let mut plain = g.s.clone();
    let both = vec![hand(me, Controller::Ai), hand(me, Controller::Human)];
    let hash = g.s.advance(&[system(&g.s, both)]).hash;
    assert_eq!(hash, plain.advance(&[]).hash);
}

/// The advisers may form a task force as the turn opens for me. Orders still
/// name mine by the numbers I saw, whoever else is back the same turn.
#[test]
fn a_new_task_force_goes_by_the_number_seen_beside_the_advisers() {
    let mut g = opened_by_the_computer();
    let me = g.me;
    let at = g.far();
    let settler = g.ship(COLONY);
    let mine = g.ship(OUTPOST);
    g.s.empires[1].colony_targets = vec![target(at, 0)];
    // So do those of another player who is back, played before mine.
    let designs = g.s.empires[1].designs.clone();
    let other = &mut g.s.empires[2];
    let (them, their_home) = (other.id, other.home.unwrap());
    other.designs = designs;
    let theirs = g.ship(COLONY);
    let ship = &mut g.s.fleets.ships[theirs.0 as usize];
    (ship.owner, ship.star) = (them, their_home);
    let near = g.free_planets(their_home)[0];
    g.s.empires[2].colony_targets = vec![target((their_home, near), 0)];
    let first = g.s.fleets.task_forces.len();
    let shown = g.s.opened_for(me);
    let formed = shown.fleets.task_forces.len();
    assert_eq!(formed, first + 1, "the advisers send the settler");

    let orders = vec![
        Command::FormColonyTaskForce {
            ship: mine,
            star: None,
            target: None,
            route: Vec::new(),
        },
        Command::AddWaypoint {
            task_force: moo3_core::TaskForceId(formed as u32),
            star: Some(at.0),
        },
    ];
    let seen = shown.with_orders_shown(me, &orders);
    let number = |s: &GameState, ship: ShipId| s.fleets.ships[ship.0 as usize].task_force;
    let known = Some(moo3_core::TaskForceId(formed as u32));
    assert_eq!(number(&seen, mine), known);
    let buffer = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: g.s.turn,
        commands: orders,
    };
    let hands = [them, me].map(|e| hand(e, Controller::Human));
    let back = system(&g.s, hands.to_vec());
    let report = g.s.advance(&[back, buffer]);
    assert_eq!(report.rejected, []);
    assert_ne!(number(&g.s, mine), known);
    let of = |ship: ShipId| {
        let id = g.s.fleets.ships[ship.0 as usize].task_force.unwrap();
        &g.s.fleets.task_forces[id.0 as usize]
    };
    assert!(of(mine).travel.is_some() || of(mine).star != g.home);
    assert!(of(settler).colonize.is_some());
}

/// The rules of every game of 1.3 begun before protocol 176.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    let past = all.find(|p| p.settlers_miscounted).unwrap();
    assert!(!past.counts_repeat);
    past
}

/// Plays a turn of mine by `past`.
fn turn_by(g: &mut Game, past: PastRules, commands: &[Command]) {
    let mut b = CommandBuffer::new(Issuer::Empire(g.me), g.s.turn);
    for c in commands {
        b.push(c.clone());
    }
    g.s.advance_by(&[b], past);
}

const BOTH: [Edition; 2] = [Edition::Original, Edition::V1_3];

/// In 1.3 a lost colony ship is replaced, and by the rule before it was not.
#[test]
fn in_1_3_a_lost_colony_ship_is_replaced() {
    for (past, replaced) in [(PastRules::default(), true), (before(), false)] {
        let mut g = Game::of(Edition::V1_3, Fixed::ONE);
        let at = g.far();
        g.ship(COLONY);
        turn_by(&mut g, past, &[colony(at, true)]);
        assert_eq!(g.colony_list(), [target(at, 100)]);
        lose(&mut g);
        turn_by(&mut g, past, &[]);
        let left = if replaced { 0 } else { 100 };
        assert_eq!(g.colony_list(), [target(at, left)]);
        g.ship(COLONY);
        turn_by(&mut g, past, &[]);
        assert_eq!(g.sent().len(), usize::from(replaced));
        assert_eq!(g.colony_list(), [target(at, 100)]);
    }
}

/// One of two ships in a task force counts for itself.
#[test]
fn in_1_3_a_task_force_counts_for_the_ships_it_has_left() {
    for (edition, left) in BOTH.into_iter().zip([100, 50]) {
        let mut g = Game::of(edition, half());
        let at = g.far();
        g.ship(COLONY);
        g.ship(COLONY);
        g.turn(&[colony(at, true)]);
        let sent = g.sent();
        assert_eq!(sent.len(), 2);
        let ship = sent[0].rings.core[0];
        g.s.fleets.ships[ship.0 as usize].gone = true;
        g.turn(&[]);
        assert_eq!(g.colony_list(), [target(at, left)], "{edition:?}");
    }
}

/// A system ship that is lost before it lands gives its part back: another
/// empire's ships keep it from landing meanwhile.
#[test]
fn in_1_3_a_lost_system_ship_is_replaced() {
    for (edition, again) in BOTH.into_iter().zip([false, true]) {
        for (kind, other) in [(LOCAL_COLONY, LOCAL_OUTPOST), (LOCAL_OUTPOST, LOCAL_COLONY)] {
            let mut g = Game::of(edition, Fixed::ONE);
            let at = g.near();
            let order = match kind {
                LOCAL_COLONY => colony(at, true),
                _ => outpost(at, true),
            };
            let ship = g.ship(kind);
            g.turn(&[order]);
            assert_eq!(g.s.fleets.ships[ship.0 as usize].settle, Some(at.1));
            g.s.fleets.ships[ship.0 as usize].gone = true;
            g.turn(&[]);
            // The wrong kind of ship does not go.
            let wrong = g.ship(other);
            let next = g.ship(kind);
            g.turn(&[]);
            let aim = |s: ShipId| g.s.fleets.ships[s.0 as usize].settle;
            assert_eq!(aim(wrong), None);
            assert_eq!(aim(next), again.then_some(at.1), "{edition:?} {kind}");
        }
    }
}

#[test]
fn in_1_3_a_percent_stops_at_250() {
    let mut g = Game::of(Edition::V1_3, Fixed::from_int(3));
    let at = g.far();
    g.ship(COLONY);
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 250)]);
    g.turn(&[]);
    assert_eq!(g.sent().len(), 1);
    // Off and on the list again, it is counted the same.
    g.turn(&[colony(at, false)]);
    g.turn(&[colony(at, true)]);
    assert_eq!(g.colony_list(), [target(at, 250)]);
}

#[test]
fn in_1_3_a_migration_order_leaves_the_colony_target_alone() {
    let mut g = Game::of(Edition::V1_3, Fixed::ONE);
    let at = g.far();
    g.ship(COLONY);
    g.turn(&[colony(at, true)]);
    let (star, orbit) = at;
    let me = g.me;
    for on in [true, false] {
        let order = Command::SetMigrationTarget { star, orbit, on };
        // As shown before END TURN, and after it.
        let shown = g.s.with_orders_shown(me, std::slice::from_ref(&order));
        assert_eq!(shown.empires[1].colony_targets, [target(at, 100)]);
        g.turn(&[order]);
        assert_eq!(g.planet(at).migration_targets != 0, on);
        assert_eq!(g.colony_list(), [target(at, 100)]);
    }
}

/// A task force at the planet's star that got away from a battle there.
#[test]
fn in_1_3_a_blocked_task_force_is_not_counted() {
    for (edition, counted) in BOTH.into_iter().zip([100, 0]) {
        let mut g = Game::of(edition, Fixed::ONE);
        let at = g.near();
        let ship = g.ship(COLONY);
        g.turn(&[Command::FormTaskForce {
            star: g.home,
            mission: 6,
            size: 0,
        }]);
        let tf = g.s.fleets.ships[ship.0 as usize].task_force.unwrap();
        let away = Command::HandOver {
            empire: g.me,
            controller: Controller::Ai,
        };
        g.s.advance(&[system(&g.s, vec![away])]);
        g.s.fleets.task_forces[tf.0 as usize].blocked = true;
        g.s.empires[1].colony_targets.push(target(at, 0));
        // The turn opens for me, and my military gives its orders.
        g.s = g.s.opened_for(g.me);
        assert_eq!(g.s.empires[1].controller, Controller::Human);
        let now = &g.s.fleets.task_forces[tf.0 as usize];
        assert!(now.active() && now.colonize.is_none(), "{edition:?}");
        assert_eq!(g.colony_list(), [target(at, counted)], "{edition:?}");
        // The next turn it may go, if its planet still wants a ship.
        g.turn(&[]);
        let went = g.sent().iter().any(|t| t.id == tf);
        assert_eq!(went, edition == Edition::V1_3, "{edition:?}");
    }
}

/// What the original's count and the new one agree on.
#[test]
fn a_plain_list_plays_the_same_in_both_versions() {
    let [a, b] = BOTH.map(|edition| {
        let mut g = Game::of(edition, half());
        let at = g.far();
        for _ in 0..3 {
            g.ship(COLONY);
        }
        g.ship(OUTPOST);
        g.turn(&[colony(at, true), outpost(at, true)]);
        g.turn(&[]);
        (
            g.colony_list().to_vec(),
            g.outpost_list().to_vec(),
            g.sent().len(),
        )
    });
    assert_eq!(a, b);
    assert_eq!((a.0[0].sent, a.1[0].sent, a.2), (100, 1, 3));
}
