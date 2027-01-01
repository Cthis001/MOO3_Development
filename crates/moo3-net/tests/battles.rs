//! A turn's battles over the network (plan 4.8): two people fight a battle
//! from two machines, one gives an order in it, and both come out with
//! the same turn as playing it here with that order would.

#![allow(clippy::unwrap_used)]

use moo3_core::EmpireId;
use moo3_net::turn::Seat;
use moo3_net::{
    build_id, client_turn_fought, commit_hash, data_id, host_turn_fought, new_salt, BattleMove,
    BattleNews, BattleSide, BattleStep, Connection, Host, Meeting, Message, News, TakesPart,
    Versions, PHASES, PROTOCOL,
};
use moo3_sim::battle_orders::Order;
use moo3_sim::{battle_orders::Party, TurnReport};
use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer};
use std::collections::VecDeque;
use std::thread;
use std::time::{Duration, Instant};

fn versions() -> Versions {
    Versions {
        protocol: PROTOCOL,
        build: build_id("test build"),
        data: data_id([("Spreadsheets.mob", &b"rules"[..])]),
    }
}

/// Two people's empires (made-up names) with made-up warships at the same
/// star: two small ones of the first's against a big one of the second's.
/// With no relation yet the two are hostile.
fn game() -> GameState {
    game_of(0, &["Ann", "Bo"])
}

/// The same with ships that are no warships (design mission 7): the
/// computer would have both sides hold their position, and no fight.
fn quiet_game() -> GameState {
    game_of(7, &["Ann", "Bo"])
}

/// The first by version 1.3.
fn game_v13() -> GameState {
    let mut s = game();
    s.edition = moo3_sim::Edition::V1_3;
    s
}

/// The first with a third person, who is in no battle.
fn game_of_three() -> GameState {
    game_of(0, &["Ann", "Bo", "Cy"])
}

fn game_of(mission: u32, people: &[&str]) -> GameState {
    use moo3_core::{Fixed, ShipId, StarId};
    use moo3_sim::combat::{Armor, Defenses, Weapon};
    use moo3_sim::fleet::{CombatProfile, Design, HullKind, Ship};
    let setup = |name: &&str| EmpireSetup {
        name: (*name).into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let setups: Vec<_> = people.iter().map(setup).collect();
    let mut s = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
    let gun = Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(10),
        far_damage: Fixed::from_int(10),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
        damage_delta: None,
        shots: 1,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    let design = |guns: usize, hull: i64| Design {
        data: None,
        name: "W".into(),
        kind: HullKind::System,
        mission,
        warp_speed: Fixed::ZERO,
        colony_pods: 0,
        outpost_pods: 0,
        troop_capacity: 0,
        hull_size: 0,
        bombard: Fixed::ZERO,
        cost: Fixed::ZERO,
        deleted: false,
        obsolete: false,
        combat: CombatProfile {
            speed: Fixed::from_int(1500),
            mounts: vec![gun; guns],
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: Fixed::from_int(hull),
                destroyed: false,
            },
            weapons: Vec::new(),
        }
        .into(),
    };
    let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
    s.empires[1].designs.push(design(1, 30));
    s.empires[2].designs.push(design(4, 100));
    let star = StarId(s.galaxy.stars.len() as u32 - 1);
    for &owner in &[ids[1], ids[1], ids[2]] {
        let e = s.empire(owner).unwrap();
        let d = (e.designs.len() - 1) as u16;
        let id = ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(Ship {
            id,
            owner,
            design: d,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    }
    assert!(s.diplomacy.hostile(ids[1], ids[2]));
    s
}

fn no_orders(e: EmpireId, s: &GameState) -> CommandBuffer {
    CommandBuffer::new(Issuer::Empire(e), s.turn)
}

/// A person who chooses a mission in the scheduler (if any), thinks about it
/// for a while, commits, gives `orders` once the battle has opened, closes it
/// when they have come back, and is done with each phase.
struct Person {
    part: TakesPart,
    mission: Option<u8>,
    thinks: Duration,
    orders: Vec<Command>,
    me: EmpireId,
    began: Instant,
    moves: VecDeque<(Instant, BattleMove)>,
    news: Vec<(Duration, BattleNews)>,
    shown: usize,
}

impl Person {
    fn new(me: EmpireId, part: TakesPart, thinks: Duration) -> Person {
        Person {
            part,
            mission: None,
            thinks,
            orders: Vec::new(),
            me,
            began: Instant::now(),
            moves: VecDeque::new(),
            news: Vec::new(),
            shown: 0,
        }
    }

    fn does(&mut self, after: Duration, m: BattleMove) {
        self.moves.push_back((Instant::now() + after, m));
    }

    /// When the battle started and who it opened for, from the turn's start.
    fn started(&self) -> (Duration, Vec<u8>) {
        let of = |(t, n): &(Duration, BattleNews)| match n {
            BattleNews::Started(_, who) => Some((*t, who.clone())),
            _ => None,
        };
        self.news.iter().find_map(of).unwrap()
    }
}

impl BattleSide for Person {
    fn begin(&mut self) {
        self.began = Instant::now();
    }

    fn shown(&mut self, _: &GameState, _: &GameState, report: &TurnReport) {
        self.shown += 1;
        if self.shown > 1 {
            return;
        }
        let row = &report.schedule[0];
        let side = row.side_of(self.me).unwrap();
        if let Some(mission) = self.mission {
            let mission = Command::BattleMission {
                star: row.star,
                against: row.empires[1 - side],
                mission,
            };
            self.does(Duration::ZERO, BattleMove::Orders(vec![mission]));
        }
        let commit = BattleStep::Commit(Meeting::of(row), self.part);
        self.does(self.thinks, BattleMove::Step(commit));
    }

    fn told(&mut self, news: &BattleNews) {
        self.news.push((self.began.elapsed(), news.clone()));
        let soon = Duration::from_millis(100);
        match news {
            BattleNews::Started(m, who) if who.contains(&(self.me.0 as u8)) => {
                let orders = std::mem::take(&mut self.orders);
                self.does(Duration::ZERO, BattleMove::Orders(orders));
                self.does(soon, BattleMove::Step(BattleStep::Closed(*m)));
            }
            BattleNews::Settled(_) | BattleNews::PhaseOver => {
                self.does(Duration::ZERO, BattleMove::Step(BattleStep::Done));
            }
            _ => {}
        }
    }

    fn next(&mut self, wait: Duration) -> Option<BattleMove> {
        if self.moves.front().is_some_and(|m| m.0 <= Instant::now()) {
            return self.moves.pop_front().map(|m| m.1);
        }
        thread::sleep(wait);
        None
    }
}

/// What a machine has after the turn: its hash, everyone's orders, its report.
type Came = (u64, Vec<CommandBuffer>, TurnReport);

/// The staged turn played on two machines by the host's `mine` and the
/// guest's `theirs`.
fn play(mine: &mut Person, theirs: Person) -> (Came, Came, Person) {
    play_from(game, mine, theirs)
}

/// The same for the turn `game` stages.
fn play_from(game: fn() -> GameState, mine: &mut Person, theirs: Person) -> (Came, Came, Person) {
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let e = theirs.me;
    let guest = thread::spawn(move || {
        let mut side = theirs;
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "Bo").unwrap();
        let mut state = game();
        let mine = no_orders(e, &state);
        let id = e.0 as u8;
        let played =
            client_turn_fought(&mut state, &mut c, id, mine, &mut Vec::new(), &mut side).unwrap();
        (
            (state.state_hash().full, played.orders, played.report),
            side,
        )
    });
    let (conn, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn, e.0 as u8)];
    let mut state = game();
    let own = no_orders(mine.me, &state);
    let played = host_turn_fought(
        &mut state,
        Some(mine.me.0 as u8),
        Some(own),
        &mut seats,
        &mut Vec::new(),
        mine,
    )
    .unwrap();
    let (there, side) = guest.join().unwrap();
    let here = (state.state_hash().full, played.orders, played.report);
    assert_eq!(here.0, there.0, "both came out the same");
    assert_eq!(here.1, there.1);
    // Playing the turn here with those orders gives the same.
    let mut again = game();
    again.advance(&here.1);
    assert_eq!(again.state_hash().full, here.0);
    let phases = |p: &Person| {
        let over = |n: &&(Duration, BattleNews)| n.1 == BattleNews::PhaseOver;
        p.news.iter().filter(over).count()
    };
    assert_eq!([phases(mine), phases(&side)], [usize::from(PHASES); 2]);
    (here, there, side)
}

fn given(orders: &[CommandBuffer], by: EmpireId) -> Vec<Command> {
    let own = orders.iter().filter(|x| x.issuer == Issuer::Empire(by));
    own.flat_map(|x| x.commands.clone()).collect()
}

/// The turn as it comes out with nobody's say.
fn probe() -> TurnReport {
    game().advance(&[])
}

fn people() -> (EmpireId, EmpireId) {
    let s = game();
    (s.empires[1].id, s.empires[2].id)
}

const NOW: Duration = Duration::ZERO;

#[test]
fn a_battle_is_fought_from_two_machines() {
    let (a, b) = people();
    let probe = probe();
    let film = |r: &TurnReport| r.battles[0].film.clone().unwrap();
    let ships = game().fleets.ships;
    // The second's ship, on its own: it is sent away to the side.
    let who = film(&probe)
        .actors
        .iter()
        .map(|x| x.party)
        .find(|p| matches!(p, Party::Ship(id) if ships[id.0 as usize].owner == b))
        .unwrap();
    let mut guest = Person::new(b, TakesPart::Control, NOW);
    guest.orders = vec![Command::BattleOrder {
        star: probe.battles[0].star,
        at: 1,
        who,
        order: Order::Move([0, 20_000]),
    }];
    let mut host = Person::new(a, TakesPart::Watch, NOW);
    let (here, _, guest) = play(&mut host, guest);
    // Shown at the start, with each one's part, and after the order.
    assert_eq!((host.shown, guest.shown), (4, 4));
    let both = vec![a.0 as u8, b.0 as u8];
    assert_eq!((host.started().1, guest.started().1), (both.clone(), both));
    // The order went in with the guest's, stamped no earlier than given.
    let given = given(&here.1, b);
    assert!(
        matches!(
            given[..],
            [Command::TakePart { control: true, at: 0, .. }, Command::BattleOrder { at, .. }]
                if at >= 1
        ),
        "{given:?}"
    );
    // And the battle went otherwise than with no orders.
    assert_ne!(film(&here.2).frames, film(&probe).frames);
}

/// In a game of 1.3 weapons fire as they recharge, on both machines alike, with both
/// people leading their side ([`play_from`] compares the hashes).
#[test]
fn a_battle_of_1_3_is_led_from_two_machines() {
    let (a, b) = people();
    let probe = probe();
    let ships = game().fleets.ships;
    let film = probe.battles[0].film.clone().unwrap();
    let parties = || film.actors.iter().map(|x| x.party);
    let of = |e| {
        let its = |p: &Party| matches!(p, Party::Ship(id) if ships[id.0 as usize].owner == e);
        parties().find(its).unwrap()
    };
    let led = |e, to| {
        let mut person = Person::new(e, TakesPart::Control, NOW);
        person.orders = vec![Command::BattleOrder {
            star: probe.battles[0].star,
            at: 1,
            who: of(e),
            order: Order::Move(to),
        }];
        person
    };
    let (here, there, _) = play_from(game_v13, &mut led(a, [0, 500]), led(b, [500, 0]));
    for e in [a, b] {
        assert_eq!(given(&here.1, e).len(), 2, "{:?}", here.1);
    }
    assert_eq!(here.2.battles, there.2.battles);
    // The same orders in a game of the original's make another battle.
    let report = game().advance(&here.1);
    assert_ne!(report.battles[0].film, here.2.battles[0].film);
}

/// The scheduler stays open however long a person thinks: past the end of the
/// battle's film as it was first worked out, and longer (QA 177).
#[test]
fn a_person_who_thinks_long_keeps_their_choice() {
    let (a, b) = people();
    let film = probe().battles[0].film.as_ref().unwrap().length;
    let long = Duration::from_millis(film as u64 * 10) + Duration::from_secs(4);
    let mut host = Person::new(a, TakesPart::Cede, NOW);
    let (here, _, guest) = play(&mut host, Person::new(b, TakesPart::Control, long));
    let (at, who) = guest.started();
    assert!(at >= long, "{at:?} against {long:?}");
    // It opens for who controls it; the other stays on the scheduler.
    assert_eq!(who, [b.0 as u8]);
    assert!(given(&here.1, a).is_empty());
    let part = given(&here.1, b);
    assert!(
        matches!(
            part[..],
            [Command::TakePart {
                control: true,
                at: 0,
                ..
            }]
        ),
        "{part:?}"
    );
}

/// Where two people meet, each side goes in with its own one's mission.
#[test]
fn both_peoples_missions_count() {
    let (a, b) = people();
    let row = probe().schedule[0].clone();
    let other = |e: EmpireId| {
        let side = row.side_of(e).unwrap();
        let open = |&m: &u8| row.open[side][usize::from(m)] && m != row.missions[side];
        (side, (0..5u8).find(open))
    };
    let mut host = Person::new(a, TakesPart::Cede, Duration::from_millis(300));
    let mut guest = Person::new(b, TakesPart::Cede, Duration::from_millis(300));
    (host.mission, guest.mission) = (other(a).1, other(b).1);
    let want = [(other(a).0, host.mission), (other(b).0, guest.mission)];
    let (here, _, _) = play(&mut host, guest);
    for (side, mission) in want {
        let mission = mission.expect("another mission is open to each side");
        assert_eq!(here.2.schedule[0].missions[side], mission);
    }
}

/// A battle the computer's own missions would call off still waits for its
/// people, who may choose to fight it (QA 195).
#[test]
fn a_battle_the_computer_would_call_off_is_still_its_peoples() {
    use moo3_sim::battle_missions::{Came, HOLD, INTERCEPT};
    let (a, b) = people();
    let alone = quiet_game().advance(&[]);
    assert_eq!(alone.schedule[0].missions, [HOLD, HOLD]);
    assert_eq!(alone.schedule[0].came, Came::CalledOff);
    let wait = Duration::from_millis(300);
    // One chooses to fight: it is fought, and both see it.
    let mut host = Person::new(a, TakesPart::Watch, wait);
    host.mission = Some(INTERCEPT);
    let guest = Person::new(b, TakesPart::Watch, wait);
    let (here, _, guest) = play_from(quiet_game, &mut host, guest);
    assert_eq!(here.2.schedule[0].came, Came::Fought(None));
    let both = vec![a.0 as u8, b.0 as u8];
    assert_eq!((host.started().1, guest.started().1), (both.clone(), both));
    // Nobody does: they were asked, and it is called off.
    let mut host = Person::new(a, TakesPart::Cede, wait);
    let guest = Person::new(b, TakesPart::Cede, wait);
    let (here, _, guest) = play_from(quiet_game, &mut host, guest);
    assert!(host.shown > 0 && guest.shown > 0);
    assert_eq!(here.2.schedule[0].came, Came::CalledOff);
}

/// Somebody who watches nothing, is done with each phase at once, and notes
/// what they learn of the other players.
#[derive(Default)]
struct Bystander(Vec<News>);

impl BattleSide for Bystander {
    fn shown(&mut self, _: &GameState, _: &GameState, _: &TurnReport) {}

    fn next(&mut self, _: Duration) -> Option<BattleMove> {
        Some(BattleMove::Step(BattleStep::Done))
    }

    fn news(&mut self, n: News) {
        if !matches!(n, News::Ended { .. }) {
            self.0.push(n);
        }
    }
}

/// A player freezes in the scheduler. The others hear that they say nothing and
/// that they are gone while the turn's battles still run, and the turn goes on.
#[test]
fn everyone_hears_of_a_player_who_freezes_in_the_battles() {
    let s = game_of_three();
    let [a, b, c] = [1, 2, 3].map(|i| s.empires[i].id.0 as u8);
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let join = move || {
        let mut conn = Connection::connect(addr).unwrap();
        conn.hello(&versions(), "p").unwrap();
        conn
    };
    // Who plays the turn up to its battles by hand, and then says nothing.
    let freezes = thread::spawn(move || {
        let (mut conn, state) = (join(), game_of_three());
        let (turn, empire, salt) = (state.turn, b, new_salt());
        let buffer = no_orders(EmpireId(b.into()), &state);
        let hash = commit_hash(&buffer, &salt);
        conn.send(&Message::Commit { turn, empire, hash }).unwrap();
        loop {
            match conn.recv() {
                Ok(Message::RevealRequest { .. }) => {
                    let (buffer, salt) = (buffer.clone(), salt);
                    let reveal = Message::Reveal {
                        turn,
                        empire,
                        buffer,
                        salt,
                    };
                    conn.send(&reveal).unwrap();
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    });
    let (conn_b, _, _) = host.accept().unwrap();
    let waits = thread::spawn(move || {
        let (mut conn, mut state) = (join(), game_of_three());
        let (mut side, mine) = (Bystander::default(), no_orders(EmpireId(c.into()), &state));
        let heard = &mut Vec::new();
        client_turn_fought(&mut state, &mut conn, c, mine, heard, &mut side).unwrap();
        (state.state_hash().full, side.0)
    });
    let (conn_c, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn_b, b), Seat::new(conn_c, c)];
    for s in &mut seats {
        s.patience = Duration::from_secs(3);
    }
    seats[0].silence = Duration::from_secs(6);
    let (mut state, mut side) = (game_of_three(), Bystander::default());
    let own = no_orders(EmpireId(a.into()), &state);
    let heard = &mut Vec::new();
    host_turn_fought(&mut state, Some(a), Some(own), &mut seats, heard, &mut side).unwrap();
    let (theirs, told) = waits.join().unwrap();
    let both = vec![
        News::Silent {
            empire: b,
            host: false,
        },
        News::Left { empire: b },
    ];
    assert_eq!([side.0, told], [both.clone(), both]);
    assert_eq!(theirs, state.state_hash().full);
    assert_eq!(seats.iter().map(|s| s.empire).collect::<Vec<_>>(), [c]);
    drop(seats);
    freezes.join().unwrap();
}
