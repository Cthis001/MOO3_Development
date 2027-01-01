//! A host and clients on this machine: the handshake, refusals, and one
//! turn of commit, reveal, orders and hashes over real sockets.

#![allow(clippy::unwrap_used)]

use moo3_core::EmpireId;
use moo3_net::{
    build_id, commit_hash, data_id, new_salt, reveal_matches, Connection, Host, Message, NetError,
    Recipients, Versions, PROTOCOL,
};
use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer};
use std::thread;

fn versions() -> Versions {
    Versions {
        protocol: PROTOCOL,
        build: build_id("test build"),
        data: data_id([("Spreadsheets.mob", &b"rules"[..])]),
    }
}

fn game() -> GameState {
    let setups = [Controller::Human, Controller::Human].map(|controller| EmpireSetup {
        name: "E".into(),
        controller,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    });
    GameState::with_empires(11, &GalaxyConfig::default(), &setups)
}

#[test]
fn a_different_build_or_data_is_refused() {
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let client = thread::spawn(move || {
        let mut v = versions();
        v.data = data_id([("Spreadsheets.mob", &b"modded"[..])]);
        let mut c = Connection::connect(addr).unwrap();
        let refused = c.hello(&v, "modder");
        let mut c = Connection::connect(addr).unwrap();
        let welcomed = c.hello(&versions(), "fair");
        (refused, welcomed)
    });
    match host.accept() {
        Err(NetError::Refused(r)) => assert!(r.contains("rule files"), "{r}"),
        other => panic!("{other:?}"),
    }
    let (_, id, name) = host.accept().unwrap();
    assert_eq!((id, name.as_str()), (1, "fair"));
    let (refused, welcomed) = client.join().unwrap();
    assert!(matches!(refused, Err(NetError::Refused(r)) if r.contains("rule files")));
    assert_eq!(welcomed.unwrap(), 1);
}

/// The host is empire 0 and the client empire 1. Both commit, the host
/// asks for reveals, checks them, sends the turn's orders, and both run
/// the turn and compare hashes.
#[test]
fn one_turn_over_the_wire() {
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let client = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        assert_eq!(c.hello(&versions(), "guest").unwrap(), 1);
        let mut state = game();
        let mut mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        mine.push(Command::SetName {
            name: "Guests".into(),
        });
        let salt = new_salt();
        c.send(&Message::Commit {
            turn: state.turn,
            empire: 1,
            hash: commit_hash(&mine, &salt),
        })
        .unwrap();
        let Message::Commit { empire: 0, .. } = c.recv().unwrap() else {
            panic!("the host's commit comes first");
        };
        assert_eq!(
            c.recv().unwrap(),
            Message::RevealRequest { turn: state.turn }
        );
        c.send(&Message::Reveal {
            turn: state.turn,
            empire: 1,
            buffer: mine,
            salt,
        })
        .unwrap();
        let Message::TurnOrders { orders, .. } = c.recv().unwrap() else {
            panic!("expected the orders");
        };
        let buffers: Vec<_> = orders.into_iter().map(|(b, _)| b).collect();
        let report = state.advance(&buffers);
        c.send(&Message::StateHash {
            turn: report.turn,
            hash: report.hash,
        })
        .unwrap();
        assert_eq!(c.recv().unwrap(), Message::TurnOk { turn: report.turn });
        c.send(&Message::Chat {
            to: Recipients::All,
            text: "gg".into(),
        })
        .unwrap();
        state.empires[2].name.clone()
    });

    let (mut c, _, _) = host.accept().unwrap();
    let mut state = game();
    let turn = state.turn;
    let mut mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), turn);
    mine.push(Command::SetName {
        name: "Hosts".into(),
    });
    let salt = new_salt();
    let Message::Commit {
        empire: 1,
        hash: their_commit,
        ..
    } = c.recv().unwrap()
    else {
        panic!("expected the client's commit");
    };
    c.send(&Message::Commit {
        turn,
        empire: 0,
        hash: commit_hash(&mine, &salt),
    })
    .unwrap();
    c.send(&Message::RevealRequest { turn }).unwrap();
    let Message::Reveal {
        buffer: theirs,
        salt: their_salt,
        ..
    } = c.recv().unwrap()
    else {
        panic!("expected the reveal");
    };
    assert!(reveal_matches(&their_commit, &theirs, &their_salt));
    let orders = vec![(mine.clone(), salt), (theirs.clone(), their_salt)];
    c.send(&Message::TurnOrders {
        turn,
        orders: orders.clone(),
    })
    .unwrap();
    let report = state.advance(&[mine, theirs]);
    let Message::StateHash { turn: t, hash } = c.recv().unwrap() else {
        panic!("expected the client's hash");
    };
    assert_eq!(t, report.turn);
    assert_eq!(moo3_sim::desync::compare(t, &report.hash, &hash), None);
    c.send(&Message::TurnOk { turn: t }).unwrap();
    assert_eq!(
        c.recv().unwrap(),
        Message::Chat {
            to: Recipients::All,
            text: "gg".into()
        }
    );
    assert_eq!(client.join().unwrap(), "Guests");
    assert_eq!(state.empires[1].name, "Hosts");
}

/// Two guests join the host's lobby, take seats and get ready; the host
/// gives a seat to the AI and starts; every machine builds the same game.
#[test]
fn a_lobby_starts_the_same_game_everywhere() {
    use moo3_net::{Lobby, LobbyChoice, Seat, Settings, StartGame};
    use moo3_sim::StartPreference;

    fn build(s: &StartGame) -> GameState {
        let mut config = GalaxyConfig::default();
        if let Some(n) = s.settings.stars {
            config.star_count = n;
        }
        GameState::with_empires(s.seed, &config, &s.empires)
    }

    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let guest = |name: &'static str, seat: u8| {
        thread::spawn(move || {
            let mut c = Connection::connect(addr).unwrap();
            c.hello(&versions(), name).unwrap();
            c.send(&Message::LobbyChoice(LobbyChoice {
                seat: Some(seat),
                race: seat,
                start: StartPreference::Inner,
                ready: true,
                name: String::new(),
                banner: Default::default(),
                picks: None,
            }))
            .unwrap();
            loop {
                match c.recv().unwrap() {
                    Message::LobbyState(_) => {}
                    Message::StartGame(s) => {
                        let state = build(&s);
                        return (s, state.state_hash());
                    }
                    other => panic!("{other:?}"),
                }
            }
        })
    };
    let settings = Settings {
        galaxy: String::new(),
        lanes: None,
        stars: Some(24),
        difficulty: 2,
        events: Settings::EVENTS,
        victories: Settings::VICTORIES,
        combat_timer: Settings::COMBAT_TIMER,
        specials: Settings::SPECIALS,
        turn_timer: Settings::TURN_TIMER,
        combats: Settings::COMBATS,
        scheduler: None,
        edition: moo3_sim::Edition::Original,
    };
    let mut lobby = Lobby::new(settings, 4);
    lobby
        .choose(
            0,
            "Host",
            &LobbyChoice {
                seat: Some(0),
                race: 0,
                start: StartPreference::Either,
                ready: true,
                name: String::new(),
                banner: Default::default(),
                picks: None,
            },
        )
        .unwrap();
    lobby.set_seat(3, Seat::Ai, 6).unwrap();
    let a = guest("Ann", 1);
    let b = guest("Bo", 2);
    let mut guests = Vec::new();
    for _ in 0..2 {
        let (mut c, id, name) = host.accept().unwrap();
        let Message::LobbyChoice(choice) = c.recv().unwrap() else {
            panic!("expected a choice");
        };
        lobby.choose(id, &name, &choice).unwrap();
        guests.push((c, id));
    }
    for (c, _) in &mut guests {
        c.send(&Message::LobbyState(lobby.state.clone())).unwrap();
    }
    assert!(lobby.can_start());
    let start = lobby.start(1234, |c| format!("client {c}")).unwrap();
    assert_eq!(start.empires.len(), 4);
    for (c, _) in &mut guests {
        c.send(&Message::StartGame(start.clone())).unwrap();
    }
    let mine = build(&start).state_hash();
    for g in [a, b] {
        let (theirs, hash) = g.join().unwrap();
        assert_eq!(theirs, start);
        assert_eq!(hash, mine);
    }
}

/// The host plays some turns, saves, and a client that joins later gets
/// the save in `Resync`, replays it and ends up in the host's exact state.
#[test]
fn a_resync_rebuilds_the_hosts_game() {
    use moo3_net::{SaveGame, Settings, StartGame};
    use moo3_sim::StartPreference;

    fn build(s: &StartGame) -> GameState {
        let mut config = GalaxyConfig::default();
        config.star_count = s.settings.stars.unwrap_or(config.star_count);
        GameState::with_empires(s.seed, &config, &s.empires)
    }

    let start = StartGame {
        game: String::new(),
        settings: Settings {
            galaxy: String::new(),
            lanes: None,
            stars: Some(24),
            difficulty: 2,
            events: Settings::EVENTS,
            victories: Settings::VICTORIES,
            combat_timer: Settings::COMBAT_TIMER,
            specials: Settings::SPECIALS,
            turn_timer: Settings::TURN_TIMER,
            combats: Settings::COMBATS,
            scheduler: None,
            edition: moo3_sim::Edition::Original,
        },
        seed: 99,
        empires: ["Host", "Ann"]
            .iter()
            .map(|n| EmpireSetup {
                name: (*n).into(),
                controller: Controller::Human,
                start: StartPreference::Either,
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect(),
        people: vec![(0, 0, "host".into()), (1, 1, "ann".into())],
    };
    let v = versions();
    let mut save = SaveGame::new(v.build, v.data, start.clone());
    let mut state = build(&start);
    for t in 0..5u32 {
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(t % 2)), state.turn);
        b.push(Command::SetName {
            name: format!("Turn {t}"),
        });
        let orders = vec![b];
        let report = state.advance(&orders);
        save.record(&orders, report.hash.full);
    }

    let played_by = save.build;
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let client = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "Ann").unwrap();
        let Message::Resync(save) = c.recv().unwrap() else {
            panic!("expected a resync");
        };
        assert_eq!(save.build, played_by);
        save.replay(build).unwrap().state_hash()
    });
    let (mut c, _, _) = host.accept().unwrap();
    c.send(&Message::Resync(Box::new(save))).unwrap();
    assert_eq!(client.join().unwrap(), state.state_hash());
}

/// Host drops a silent client and hands its empire to the AI; then the host
/// is lost, and the remaining two agree on the new host from the roster,
/// reconnect, and keep the same state.
#[test]
fn drops_and_host_migration() {
    use moo3_net::{Liveness, Roster, Settings, StartGame, DROP_AFTER};
    use moo3_sim::StartPreference;
    use std::time::Instant;

    // Bo (empire 1) will be the next host, so it listens from the start.
    let mut bo_listener = Host::bind("127.0.0.1:0", versions()).unwrap();
    let bo_addr = bo_listener.local_addr().unwrap().to_string();
    let start = StartGame {
        game: String::new(),
        settings: Settings {
            galaxy: String::new(),
            lanes: None,
            stars: Some(20),
            difficulty: 2,
            events: Settings::EVENTS,
            victories: Settings::VICTORIES,
            combat_timer: Settings::COMBAT_TIMER,
            specials: Settings::SPECIALS,
            turn_timer: Settings::TURN_TIMER,
            combats: Settings::COMBATS,
            scheduler: None,
            edition: moo3_sim::Edition::Original,
        },
        seed: 3,
        empires: ["Host", "Bo", "Cy"]
            .iter()
            .map(|n| EmpireSetup {
                name: (*n).into(),
                controller: Controller::Human,
                start: StartPreference::Either,
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect(),
        people: vec![
            (0, 1, "127.0.0.1:1".into()),
            (1, 2, bo_addr.clone()),
            (2, 3, "127.0.0.1:2".into()),
        ],
    };
    let build = |s: &StartGame| {
        let c = GalaxyConfig {
            star_count: s.settings.stars.unwrap(),
            ..GalaxyConfig::default()
        };
        GameState::with_empires(s.seed, &c, &s.empires)
    };

    // Everyone keeps a roster and a state.
    let mut rosters = [
        Roster::new(&start),
        Roster::new(&start),
        Roster::new(&start),
    ];
    let mut states = [build(&start), build(&start), build(&start)];

    // Cy goes quiet; the host notices and every machine applies PlayerLeft.
    let t0 = Instant::now();
    let mut live = Liveness::default();
    live.heard(1, t0 + DROP_AFTER);
    live.heard(2, t0);
    assert_eq!(live.dropped(t0 + DROP_AFTER), [2]);
    let empire = rosters[0].by_client(2).unwrap().empire;
    for (r, s) in rosters.iter_mut().zip(&mut states).take(2) {
        let order = r.left(empire, s.turn).unwrap();
        s.advance(&[order]);
    }
    assert_eq!(states[1].empires[3].controller, Controller::Ai);
    assert_eq!(states[0].state_hash(), states[1].state_hash());

    // The host is lost. Bo is the only one left; it is the successor.
    let next = rosters[1].successors()[0].clone();
    assert_eq!(next.empire, 2);
    assert_eq!(next.address, bo_addr);
    rosters[1].host_changed(next.empire);
    assert_eq!(rosters[1].host, 2);

    // Cy comes back and finds Bo at the address everyone was given; Bo
    // takes Cy back and the empire returns to a person.
    let cy = thread::spawn(move || {
        let mut c = Connection::connect(next.address.as_str()).unwrap();
        c.hello(&versions(), "Cy").unwrap();
        match c.recv().unwrap() {
            Message::HostChange { empire } => empire,
            other => panic!("{other:?}"),
        }
    });
    let (mut c, client, name) = bo_listener.accept().unwrap();
    assert_eq!(name, "Cy");
    c.send(&Message::HostChange { empire: 2 }).unwrap();
    assert_eq!(cy.join().unwrap(), 2);
    let order = rosters[1].joined(3, client, states[1].turn).unwrap();
    states[1].advance(&[order]);
    assert_eq!(states[1].empires[3].controller, Controller::Human);
}

/// A host and a player who cannot reach each other meet through a relay
/// with a room code, then play over it as if connected directly.
#[test]
fn a_game_through_a_relay() {
    use moo3_net::{relay, Relay, RelayRoom};

    let relay_addr = Relay::bind("127.0.0.1:0")
        .unwrap()
        .spawn()
        .local_addr()
        .unwrap();
    let mut room = RelayRoom::open(relay_addr).unwrap();
    let code = room.code().to_lowercase();
    let player = thread::spawn(move || {
        let mut c = relay::join(relay_addr, &code).unwrap();
        let id = c.hello(&versions(), "Ann").unwrap();
        c.send(&Message::Chat {
            to: Recipients::All,
            text: "hello through the relay".into(),
        })
        .unwrap();
        (id, c.recv().unwrap())
    });
    let mut host = Host::unlistening(versions());
    let (mut c, id, name) = host.admit(room.next_player().unwrap()).unwrap();
    assert_eq!((id, name.as_str()), (1, "Ann"));
    match c.recv().unwrap() {
        Message::Chat { text, .. } => assert_eq!(text, "hello through the relay"),
        other => panic!("{other:?}"),
    }
    c.send(&Message::Heartbeat { seq: 9 }).unwrap();
    let (their_id, last) = player.join().unwrap();
    assert_eq!(their_id, 1);
    assert_eq!(last, Message::Heartbeat { seq: 9 });
    // A player with a modded build is still refused through the relay.
    let code = room.code().to_owned();
    let modded = thread::spawn(move || {
        let mut v = versions();
        v.data[0] ^= 1;
        relay::join(relay_addr, &code).unwrap().hello(&v, "Mod")
    });
    assert!(host.admit(room.next_player().unwrap()).is_err());
    assert!(matches!(modded.join().unwrap(), Err(NetError::Refused(_))));
}

#[test]
fn ready_says_whether_a_message_waits_without_reading_it() {
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let client = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "Ann").unwrap();
        c
    });
    let (mut conn, _, _) = host.accept().unwrap();
    let mut c = client.join().unwrap();
    assert!(!conn.ready(std::time::Duration::from_millis(20)).unwrap());
    c.send(&Message::Chat {
        to: Recipients::All,
        text: "hello".into(),
    })
    .unwrap();
    assert!(conn.ready(std::time::Duration::from_secs(5)).unwrap());
    // Asking again reads nothing.
    assert!(conn.ready(std::time::Duration::from_millis(1)).unwrap());
    assert!(matches!(conn.recv().unwrap(), Message::Chat { text, .. } if text == "hello"));
    drop(c);
    // A closed connection is ready, for recv to report it.
    assert!(conn.ready(std::time::Duration::from_secs(5)).unwrap());
    assert!(conn.recv().is_err());
}

/// Messages that come just as a short wait runs out. On Windows a socket's
/// own read timeout then fails now and then with error 997 instead of
/// saying that nothing came, which ended games (plan 4.13).
#[test]
fn a_message_that_comes_as_the_wait_ends_is_no_error() {
    use std::time::{Duration, Instant};
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    let pairs: Vec<_> = (0..8u32)
        .map(|p| {
            let client = thread::spawn(move || {
                let mut c = Connection::connect(addr).unwrap();
                c.hello(&versions(), "Ann").unwrap();
                let mut seq = 0;
                while Instant::now() < until {
                    // Every time from none to 32 ms, in uneven steps.
                    let us = (seq * 7919 + p * 997) % 32_000;
                    thread::sleep(Duration::from_micros(us.into()));
                    if c.send(&Message::Heartbeat { seq }).is_err() {
                        break;
                    }
                    seq += 1;
                }
                seq
            });
            let (mut conn, _, _) = host.accept().unwrap();
            let reader = thread::spawn(move || {
                let (mut next, mut failed) = (0, Vec::new());
                loop {
                    match conn.ready(Duration::from_millis(1)) {
                        Ok(false) => {}
                        Ok(true) => match conn.recv() {
                            Ok(m) => {
                                assert_eq!(m, Message::Heartbeat { seq: next });
                                next += 1;
                            }
                            // The client is done.
                            Err(_) => return (next, failed),
                        },
                        Err(e) => failed.push(e.to_string()),
                    }
                }
            });
            (client, reader)
        })
        .collect();
    for (client, reader) in pairs {
        let sent = client.join().unwrap();
        let (got, failed) = reader.join().unwrap();
        assert!(failed.is_empty(), "{} of {got}: {failed:?}", failed.len());
        assert_eq!(got, sent);
    }
}

/// A timed `recv` gives up on a silent player, and one that comes later is
/// still read whole.
#[test]
fn a_timed_recv_gives_up_and_loses_nothing() {
    use std::time::Duration;
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let client = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "Ann").unwrap();
        c
    });
    let (mut conn, _, _) = host.accept().unwrap();
    let mut c = client.join().unwrap();
    conn.set_timeout(Some(Duration::from_millis(30)));
    match conn.recv() {
        Err(NetError::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::TimedOut),
        other => panic!("{other:?}"),
    }
    c.send(&Message::Heartbeat { seq: 3 }).unwrap();
    conn.set_timeout(Some(Duration::from_secs(5)));
    assert_eq!(conn.recv().unwrap(), Message::Heartbeat { seq: 3 });
}

/// Chat beside the turns (plan 6.6): lines sent before and during a turn
/// reach the players they are for, the host passes them on and hears its
/// own, and between turns a commit that comes with the chat is kept for
/// the next turn.
#[test]
fn chat_runs_beside_the_turns() {
    use moo3_net::turn::Seat;
    use moo3_net::{client_listen, client_say, client_turn_heard, host_listen, host_turn_heard};
    use moo3_net::{Heard, TurnError};
    use std::time::Duration;
    let three = || {
        let setups = [0, 1, 2].map(|_| EmpireSetup {
            name: "E".into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        GameState::with_empires(11, &GalaxyConfig::default(), &setups)
    };
    let orders =
        |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
    let heard = |from: u8, text: &str| Heard {
        from,
        text: text.into(),
    };
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let player = move |empire: u8| {
        thread::spawn(
            move || -> Result<(Vec<Heard>, Vec<Heard>, u64), TurnError> {
                let mut c = Connection::connect(addr).unwrap();
                c.hello(&versions(), "p").unwrap();
                let mut state = three();
                let mut first = Vec::new();
                if empire == 1 {
                    client_say(&mut c, Recipients::All, "hello")?;
                    client_say(&mut c, Recipients::One(2), "psst")?;
                }
                let mine = orders(empire, &state);
                client_turn_heard(&mut state, &mut c, empire, mine, &mut first)?;
                let mut then = Vec::new();
                if empire == 1 {
                    client_say(&mut c, Recipients::All, "after")?;
                } else {
                    while then.is_empty() {
                        then = client_listen(&mut c, Duration::from_millis(5))?;
                    }
                }
                let mine = orders(empire, &state);
                client_turn_heard(&mut state, &mut c, empire, mine, &mut then)?;
                Ok((first, then, state.state_hash().full))
            },
        )
    };
    let a = player(1);
    let (conn, _, _) = host.accept().unwrap();
    let b = player(2);
    let (conn_b, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn, 1), Seat::new(conn_b, 2)];
    let mut state = three();
    let mut mine = Vec::new();
    let own = orders(0, &state);
    host_turn_heard(&mut state, Some(0), Some(own), &mut seats, &mut mine).unwrap();
    assert_eq!(mine, [heard(1, "hello")], "the host hears what is for it");
    let mut later = Vec::new();
    while later.is_empty() || seats[0].held.is_empty() {
        later.extend(host_listen(&mut seats, &state, Some(0), Duration::from_millis(5)).unwrap());
    }
    assert_eq!(later, [heard(1, "after")]);
    let next = state.turn;
    assert!(
        matches!(seats[0].held[0], Message::Commit { turn, .. } if turn == next),
        "{:?}",
        seats[0].held
    );
    let own = orders(0, &state);
    host_turn_heard(&mut state, Some(0), Some(own), &mut seats, &mut mine).unwrap();
    let (a_first, a_then, a_hash) = a.join().unwrap().unwrap();
    let (b_first, b_then, b_hash) = b.join().unwrap().unwrap();
    assert!(
        a_first.is_empty() && a_then.is_empty(),
        "nobody echoes a line back"
    );
    assert_eq!(b_first, [heard(1, "hello"), heard(1, "psst")]);
    assert_eq!(b_then, [heard(1, "after")]);
    assert_eq!(
        (a_hash, b_hash),
        (state.state_hash().full, state.state_hash().full)
    );
}

/// A player who leaves in the middle of a game (plan 4.7): the host
/// drops their seat, hands their empire to the AI with a system order in
/// the turn's orders, and the game goes on with the same state on every
/// machine still in it.
#[test]
fn a_player_who_leaves_is_handed_to_the_ai() {
    use moo3_net::host_turn_played;
    use moo3_net::turn::{client_turn_played, Seat};
    let three = || {
        let setups = [0, 1, 2].map(|_| EmpireSetup {
            name: "E".into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        GameState::with_empires(11, &GalaxyConfig::default(), &setups)
    };
    let orders =
        |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    // Empire 2 plays one turn and leaves.
    let player = move |empire: u8, turns: usize| {
        thread::spawn(move || {
            let mut c = Connection::connect(addr).unwrap();
            c.hello(&versions(), "p").unwrap();
            let mut state = three();
            for _ in 0..turns {
                let mine = orders(empire, &state);
                client_turn_played(&mut state, &mut c, empire, mine).unwrap();
            }
            state
        })
    };
    let a = player(1, 2);
    let (conn, _, _) = host.accept().unwrap();
    let b = player(2, 1);
    let (conn_b, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn, 1), Seat::new(conn_b, 2)];
    let mut state = three();
    for _ in 0..2 {
        let own = orders(0, &state);
        // In the second turn the host waits on the second player, whose
        // connection closes.
        host_turn_played(&mut state, Some(0), Some(own), &mut seats).unwrap();
    }
    let gone = b.join().unwrap();
    let a = a.join().unwrap();
    assert_eq!(seats.len(), 1, "the second seat is dropped");
    assert_eq!(state.empires[2].controller, Controller::Ai);
    assert_eq!(a.empires[2].controller, Controller::Ai);
    assert_eq!(gone.empires[2].controller, Controller::Human);
    assert_eq!(a.state_hash().full, state.state_hash().full);
}

/// A player who goes after ending the turn, their commit read and kept, is
/// gone at once too, not only when the turn is played.
#[test]
fn a_player_who_goes_with_the_turn_ended_is_dropped() {
    use moo3_net::host_listen;
    use moo3_net::turn::Seat;
    use std::time::{Duration, Instant};
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let guest = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "p").unwrap();
        c
    });
    let (conn, _, _) = host.accept().unwrap();
    let mut guest = guest.join().unwrap();
    let state = GameState::with_empires(1, &GalaxyConfig::default(), &[]);
    let commit = Message::Commit {
        turn: state.turn,
        empire: 1,
        hash: [0; 32],
    };
    guest.send(&commit).unwrap();
    let mut seats = vec![Seat::new(conn, 1)];
    let begun = Instant::now();
    let listen = |seats: &mut Vec<Seat>| {
        assert!(begun.elapsed().as_secs() < 10);
        host_listen(seats, &state, Some(0), Duration::from_millis(5)).unwrap();
    };
    while seats[0].held.is_empty() {
        listen(&mut seats);
    }
    drop(guest);
    while !seats.is_empty() {
        listen(&mut seats);
    }
}

/// A player whose machine goes quiet is dropped (plan 4.7), and one whose
/// machine is only busy, for longer than silence is borne, is not (4.14).
#[test]
fn a_silent_player_is_dropped_and_a_busy_one_kept() {
    use moo3_net::host_turn_played;
    use moo3_net::turn::{client_turn_played, Seat};
    use std::time::{Duration, Instant};
    let silence = Duration::from_secs(5);
    let three = || {
        let setups = [0, 1, 2].map(|_| EmpireSetup {
            name: "E".into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        GameState::with_empires(11, &GalaxyConfig::default(), &setups)
    };
    let orders =
        |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    // Empire 1's machine makes its galaxy for twice as long as silence is
    // borne, and does nothing with the connection meanwhile.
    let busy = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "busy").unwrap();
        c.stay_heard_every(Duration::from_millis(50));
        let begun = Instant::now();
        let mut state = three();
        thread::sleep((silence * 2).saturating_sub(begun.elapsed()));
        let mine = orders(1, &state);
        client_turn_played(&mut state, &mut c, 1, mine).unwrap();
        state
    });
    let (conn, _, _) = host.accept().unwrap();
    // Empire 2 connects and says nothing, its connection still open.
    let (quiet_tx, quiet_rx) = std::sync::mpsc::channel::<()>();
    let quiet = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "quiet").unwrap();
        let _ = quiet_rx.recv();
        drop(c);
    });
    let (conn_q, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn, 1), Seat::new(conn_q, 2)];
    for s in &mut seats {
        s.silence = silence;
    }
    let mut state = three();
    let own = orders(0, &state);
    host_turn_played(&mut state, Some(0), Some(own), &mut seats).unwrap();
    quiet_tx.send(()).unwrap();
    quiet.join().unwrap();
    let theirs = busy.join().unwrap();
    assert_eq!(seats.iter().map(|s| s.empire).collect::<Vec<_>>(), [1]);
    assert_eq!(state.empires[2].controller, Controller::Ai);
    assert_eq!(theirs.state_hash().full, state.state_hash().full);
}

/// Somebody at a turn who notes what they learn of the other players.
#[derive(Default)]
struct Notes(Vec<moo3_net::News>);

impl moo3_net::BattleSide for Notes {
    fn shown(&mut self, _: &GameState, _: &GameState, _: &moo3_sim::TurnReport) {}

    fn next(&mut self, _: std::time::Duration) -> Option<moo3_net::BattleMove> {
        Some(moo3_net::BattleMove::Step(moo3_net::BattleStep::Done))
    }

    fn news(&mut self, n: moo3_net::News) {
        if !matches!(n, moo3_net::News::Ended { .. }) {
            self.0.push(n);
        }
    }
}

/// A turn of three people: the host (empire 0), a player who notes what they
/// hear (empire 1), and empire 2's, who does `acts` on their connection. Gives
/// what the host and the second player heard, who still has a seat, and who
/// plays empire 2 after it. `silence` is how long a player may say nothing.
fn turn_of_three(
    silence: std::time::Duration,
    acts: fn(Connection, GameState),
) -> ([Vec<moo3_net::News>; 2], Vec<u8>, Controller) {
    use moo3_net::turn::Seat;
    use moo3_net::{client_turn_fought, host_turn_fought};
    let three = || {
        let setups = [0, 1, 2].map(|_| EmpireSetup {
            name: "E".into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        GameState::with_empires(11, &GalaxyConfig::default(), &setups)
    };
    let orders =
        |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let join = move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "p").unwrap();
        c
    };
    let listener = thread::spawn(move || {
        let mut c = join();
        let (mut state, mut notes) = (three(), Notes::default());
        let mine = orders(1, &state);
        client_turn_fought(&mut state, &mut c, 1, mine, &mut Vec::new(), &mut notes).unwrap();
        (state, notes)
    });
    let (conn, _, _) = host.accept().unwrap();
    let other = thread::spawn(move || acts(join(), three()));
    let (conn_b, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn, 1), Seat::new(conn_b, 2)];
    for s in &mut seats {
        s.patience = std::time::Duration::from_secs(3);
    }
    seats[1].silence = silence;
    let (mut state, mut notes) = (three(), Notes::default());
    let own = orders(0, &state);
    let heard = &mut Vec::new();
    host_turn_fought(
        &mut state,
        Some(0),
        Some(own),
        &mut seats,
        heard,
        &mut notes,
    )
    .unwrap();
    let seated = seats.iter().map(|s| s.empire).collect();
    let (theirs, told) = listener.join().unwrap();
    assert_eq!(theirs.state_hash().full, state.state_hash().full);
    drop(seats);
    other.join().unwrap();
    ([notes.0, told.0], seated, state.empires[2].controller)
}

const QUIET: moo3_net::News = moo3_net::News::Silent {
    empire: 2,
    host: false,
};

/// A player who stalls for less than the others wait keeps their seat, and
/// everyone hears that they say nothing and that they answer again.
#[test]
fn everyone_hears_of_a_player_who_stalls() {
    use std::time::Duration;
    let (heard, seated, plays) = turn_of_three(Duration::from_secs(60), |mut c, mut state| {
        thread::sleep(Duration::from_secs(5));
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        moo3_net::client_turn_played(&mut state, &mut c, 2, mine).unwrap();
    });
    let both = vec![QUIET, moo3_net::News::Answers { empire: 2 }];
    assert_eq!(heard, [both.clone(), both]);
    assert_eq!((seated, plays), (vec![1, 2], Controller::Human));
}

/// A player who freezes with the turn ended, their orders not shown yet, is
/// waited for and then gone, and everyone hears both while they wait.
#[test]
fn everyone_hears_of_a_player_who_freezes_with_the_turn_ended() {
    use std::time::Duration;
    let (heard, seated, plays) = turn_of_three(Duration::from_secs(6), |mut c, state| {
        let commit = Message::Commit {
            turn: state.turn,
            empire: 2,
            hash: [0; 32],
        };
        c.send(&commit).unwrap();
        // The connection stays open until the host is done with it.
        while c.recv().is_ok() {}
    });
    let both = vec![QUIET, moo3_net::News::Left { empire: 2 }];
    assert_eq!(heard, [both.clone(), both]);
    assert_eq!((seated, plays), (vec![1], Controller::Ai));
}

/// One whose connection closes is gone at once, without a word of silence.
#[test]
fn who_is_gone_at_once_was_never_silent() {
    let begun = std::time::Instant::now();
    let silence = std::time::Duration::from_secs(600);
    let (heard, seated, plays) = turn_of_three(silence, |c, _| drop(c));
    let both = vec![moo3_net::News::Left { empire: 2 }];
    assert_eq!(heard, [both.clone(), both]);
    assert_eq!((seated, plays), (vec![1], Controller::Ai));
    assert!(begun.elapsed() < silence / 2);
}
