//! The turn pipeline and command handling (plan items 3.2 and 3.3).

use moo3_core::EmpireId;
use moo3_sim::{
    Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, Phase,
    Rejection,
};

fn game() -> GameState {
    let empires = [
        ("Humans", Controller::Human),
        ("Psilons", Controller::Human),
        ("Sakkra", Controller::Ai),
    ]
    .map(|(name, controller)| EmpireSetup {
        name: name.into(),
        controller,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    });
    GameState::with_empires(42, &GalaxyConfig::default(), &empires)
}

fn buffer(issuer: Issuer, turn: u32, commands: Vec<Command>) -> CommandBuffer {
    CommandBuffer {
        issuer,
        turn,
        commands,
    }
}

fn human(n: u32) -> Issuer {
    Issuer::Empire(EmpireId(n + 1))
}

#[test]
fn phases_run_in_the_original_order() {
    let mut g = game();
    let r = g.advance_turn();
    assert_eq!(r.phases, Phase::ALL);
    assert_eq!((r.turn, g.turn), (1, 1));
    assert_eq!(r.hash, g.state_hash());
}

/// The same orders in any submission order give the same game.
#[test]
fn order_of_submission_does_not_matter() {
    let a = buffer(
        human(0),
        0,
        vec![Command::SetName {
            name: "Terrans".into(),
        }],
    );
    let b = buffer(human(1), 0, vec![Command::Resign]);
    let mut g1 = game();
    let mut g2 = game();
    let r1 = g1.advance(&[a.clone(), b.clone()]);
    let r2 = g2.advance(&[b, a]);
    assert_eq!(g1, g2);
    assert_eq!(r1, r2);
    assert_eq!(g1.empires[1].name, "Terrans");
    assert!(!g1.empires[2].alive);
}

#[test]
fn commands_are_checked() {
    let mut g = game();
    let orders = [
        // Wrong turn.
        buffer(human(0), 5, vec![Command::Resign]),
        // AI empires don't take outside orders.
        buffer(human(2), 0, vec![Command::Resign]),
        // No such empire.
        buffer(human(9), 0, vec![Command::Resign]),
        // Players may not change controllers, and names are checked.
        buffer(
            human(1),
            0,
            vec![
                Command::SetController {
                    empire: EmpireId(1),
                    controller: Controller::Ai,
                },
                Command::SetName { name: "  ".into() },
                Command::SetName {
                    name: "Psilon Research Collective".into(),
                },
            ],
        ),
        // A second buffer from the same issuer is refused.
        buffer(human(1), 0, vec![Command::Resign]),
    ];
    let r = g.advance(&orders);
    let reasons: Vec<_> = r
        .rejected
        .iter()
        .map(|x| (x.issuer, x.command, x.reason.clone()))
        .collect();
    assert!(reasons.contains(&(
        human(0),
        None,
        Rejection::WrongTurn {
            expected: 0,
            got: 5
        }
    )));
    assert!(reasons.contains(&(human(2), None, Rejection::IssuerIsAi)));
    assert!(reasons.contains(&(human(9), None, Rejection::NoSuchIssuer)));
    assert!(reasons.contains(&(human(1), None, Rejection::DuplicateBuffer)));
    assert!(reasons.contains(&(human(1), Some(0), Rejection::NotAllowed)));
    assert!(reasons
        .iter()
        .any(|(i, c, r)| *i == human(1) && *c == Some(1) && matches!(r, Rejection::Invalid(_))));
    // The computer empires' own orders (their war footing) apply too.
    assert_eq!(r.applied.iter().filter(|(i, _)| *i == human(1)).count(), 1);
    assert_eq!(g.empires[2].name, "Psilon Research Collective");
    assert!(g.empires.iter().all(|e| e.alive));
    assert_eq!(g.empires[1].controller, Controller::Human);
}

#[test]
fn system_hands_a_dropped_player_to_the_ai() {
    let mut g = game();
    let drop = buffer(
        Issuer::System,
        0,
        vec![Command::SetController {
            empire: EmpireId(2),
            controller: Controller::Ai,
        }],
    );
    // From the next turn the AI decides for that empire.
    g.advance(&[drop]);
    assert_eq!(g.empires[2].controller, Controller::Ai);
    let r = g.advance(&[buffer(human(1), 1, vec![Command::Resign])]);
    assert_eq!(r.rejected[0].reason, Rejection::IssuerIsAi);
}

#[test]
fn buffers_survive_the_wire() {
    let mut g1 = game();
    let mut g2 = game();
    let orders = [buffer(
        human(0),
        0,
        vec![Command::SetName {
            name: "Ünited Ëarth".into(),
        }],
    )];
    let wire: Vec<_> = orders
        .iter()
        .map(|b| CommandBuffer::decode(&b.encode()).unwrap())
        .collect();
    assert_eq!(g1.advance(&orders).hash, g2.advance(&wire).hash);
}

#[test]
fn hash_tracks_every_change() {
    let mut g = game();
    let before = g.state_hash();
    g.advance(&[buffer(human(0), 0, vec![Command::Resign])]);
    let after = g.state_hash();
    assert_ne!(before.full, after.full);
    let changed: Vec<_> = before
        .parts
        .iter()
        .zip(&after.parts)
        .filter(|(a, b)| a.1 != b.1)
        .map(|(a, _)| a.0)
        .collect();
    assert_eq!(changed, ["header", "empires", "victory"]);
}

/// Pinned hash after a fixed game. CI runs this on Windows, macOS and
/// Linux, so any platform difference in the simulation fails here. If a
/// deliberate rules change alters it, update the value in the same PR.
#[test]
fn golden_hash_is_the_same_on_every_platform() {
    let mut g = game();
    for t in 0..50 {
        let mut orders = vec![];
        if t == 10 {
            orders.push(buffer(
                human(0),
                t,
                vec![Command::SetName {
                    name: "Golden".into(),
                }],
            ));
        }
        g.advance(&orders);
    }
    let h = g.state_hash();
    eprintln!("golden: {:#018x} {:?}", h.full, h.parts);
    assert_eq!(h.full, GOLDEN);
}

const GOLDEN: u64 = 0x2623_fd2d_8eb1_d8d5;

/// Two machines running the same game agree every turn; a change on one
/// shows up as a divergence naming the part, the empire and the draws.
#[test]
fn desync_is_caught_and_located() {
    use moo3_sim::desync::{compare, HashHistory};
    let mut a = game();
    let mut b = game();
    let mut history = HashHistory::new(4);
    for _ in 0..5 {
        let ra = a.advance_turn();
        let rb = b.advance_turn();
        assert!(ra.hash.draws > 0 || a.races.is_none());
        history.record(ra.turn, ra.hash.clone());
        assert_eq!(compare(ra.turn, &ra.hash, &rb.hash), None);
    }
    assert_eq!(history.turns().count(), 4);
    b.empires[2].treasury += 1;
    let d = compare(a.turn, &a.state_hash(), &b.state_hash()).unwrap();
    assert_eq!(d.parts, ["empires"]);
    assert_eq!(d.empires, [2]);
    assert_eq!(d.draws, None);
    // A different draw count alone is a desync.
    b.empires[2].treasury -= 1;
    b.draws += 1;
    let d = compare(a.turn, &a.state_hash(), &b.state_hash()).unwrap();
    assert_eq!(d.parts, ["header"]);
    assert!(d.empires.is_empty());
    assert_eq!(d.draws, Some((a.draws, a.draws + 1)));
}

/// A player who leaves or comes back does so in the turn the system says:
/// the computer orders for them at once, and a player who is back has their
/// orders taken (the original's `0x4c6ac0`).
#[test]
fn an_empire_changes_hands_in_the_same_turn() {
    let hand = |n: u32, to: Controller| Command::SetController {
        empire: EmpireId(n + 1),
        controller: to,
    };
    // Both people leave: the same turn as if the computer had them before.
    let mut left = game();
    let away = vec![hand(0, Controller::Ai), hand(1, Controller::Ai)];
    left.advance(&[buffer(Issuer::System, 0, away)]);
    let mut computers = game();
    for e in &mut computers.empires {
        e.controller = Controller::Ai;
    }
    computers.advance(&[]);
    assert_eq!(left.state_hash(), computers.state_hash());
    // One comes back, with orders.
    let name = Command::SetName {
        name: "Returned".into(),
    };
    let report = left.advance(&[
        buffer(Issuer::System, 1, vec![hand(1, Controller::Human)]),
        buffer(human(1), 1, vec![name]),
    ]);
    assert_eq!(report.rejected, []);
    assert_eq!(left.empire(EmpireId(2)).unwrap().name, "Returned");
}

/// An empire handed over as the turn ends has its turn played by whoever had
/// it: the person's orders count, or else the computer's.
#[test]
fn an_empire_handed_over_changes_hands_as_the_turn_ends() {
    let hand = |to: Controller| Command::HandOver {
        empire: EmpireId(1),
        controller: to,
    };
    let name = |n: &str| Command::SetName { name: n.into() };
    let mut g = game();
    let mut plain = game();
    let given = buffer(human(0), 0, vec![name("Mine")]);
    let report = g.advance(&[
        buffer(Issuer::System, 0, vec![hand(Controller::Ai)]),
        given.clone(),
    ]);
    assert_eq!(report.rejected, []);
    plain.advance(&[given]);
    assert_eq!(g.empires[1].name, "Mine");
    assert_eq!(g.empires[1].controller, Controller::Ai);
    // Nothing else of the turn is another.
    plain.empires[1].controller = Controller::Ai;
    assert_eq!(g.state_hash().parts, plain.state_hash().parts);
    // On the way back the computer has the turn, and the person the next.
    let report = g.advance(&[
        buffer(Issuer::System, 1, vec![hand(Controller::Human)]),
        buffer(human(0), 1, vec![name("Too soon")]),
    ]);
    assert_eq!(report.rejected.len(), 1);
    assert_eq!(report.rejected[0].reason, Rejection::IssuerIsAi);
    let report = g.advance(&[buffer(human(0), 2, vec![name("Back")])]);
    assert_eq!(report.rejected, []);
    assert_eq!(g.empires[1].name, "Back");
    // Only the system hands an empire over, and only one there is.
    let nobody = Command::HandOver {
        empire: EmpireId(9),
        controller: Controller::Ai,
    };
    let report = g.advance(&[
        buffer(Issuer::System, 3, vec![nobody]),
        buffer(human(0), 3, vec![hand(Controller::Ai)]),
    ]);
    let why: Vec<_> = report.rejected.into_iter().map(|r| r.reason).collect();
    let none = Rejection::NoSuchEmpire(EmpireId(9));
    assert_eq!(why, [none, Rejection::NotAllowed]);
    assert_eq!(g.empires[1].controller, Controller::Human);
}

/// A turn a person shares with the computer has all the computer's orders and
/// then the person's; who has the empire after is as the order says.
#[test]
fn a_shared_turn_has_the_computers_orders_and_the_persons() {
    let me = EmpireId(3);
    let name = || {
        let name = "Mine".into();
        buffer(human(2), 0, vec![Command::SetName { name }])
    };
    let share = |empire: EmpireId, controller| {
        let c = Command::ShareTurn { empire, controller };
        buffer(Issuer::System, 0, vec![c])
    };
    let mut plain = game();
    let theirs = plain.advance(&[]);
    for to in [Controller::Ai, Controller::Human] {
        let mut g = game();
        // Without the order the person's are refused.
        let refused = g.clone().advance(&[name()]);
        assert_eq!(refused.rejected[0].reason, Rejection::IssuerIsAi);
        let report = g.advance(&[share(me, to), name()]);
        assert_eq!(report.rejected, []);
        let given = |r: &moo3_sim::TurnReport| {
            let mine = r.applied.iter().filter(|(i, _)| *i == human(2));
            mine.map(|(_, c)| c.clone()).collect::<Vec<_>>()
        };
        let mut both = given(&theirs);
        both.extend(name().commands);
        assert_eq!(given(&report), both);
        let e = g.empire(me).unwrap();
        assert_eq!((e.name.as_str(), e.controller), ("Mine", to));
    }
    // Only the system shares a turn, of an empire the computer has.
    let report = game().advance(&[
        share(EmpireId(1), Controller::Ai),
        buffer(human(1), 0, share(me, Controller::Ai).commands),
    ]);
    let why: Vec<_> = report.rejected.into_iter().map(|r| r.reason).collect();
    assert_eq!(
        why,
        [Rejection::NoSuchEmpire(EmpireId(1)), Rejection::NotAllowed]
    );
}
