//! A host and clients on this machine: the handshake, refusals, and one
//! turn of commit, reveal, orders and hashes over real sockets.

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
        let mut mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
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
        state.empires[1].name.clone()
    });

    let (mut c, _, _) = host.accept().unwrap();
    let mut state = game();
    let turn = state.turn;
    let mut mine = CommandBuffer::new(Issuer::Empire(EmpireId(0)), turn);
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
    assert_eq!(state.empires[0].name, "Hosts");
}
