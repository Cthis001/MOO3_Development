//! A turn's battles over the network (plan 4.8): two people fight a battle
//! from two machines, one gives an order in it, and both come out with
//! the same turn as playing it here with that order would.

#![allow(clippy::unwrap_used)]

use moo3_core::EmpireId;
use moo3_net::turn::Seat;
use moo3_net::{
    build_id, client_turn_fought, data_id, host_turn_fought, BattleMove, BattleSide, Connection,
    Host, Versions, PROTOCOL,
};
use moo3_sim::battle_orders::Order;
use moo3_sim::{battle_orders::Party, TurnReport};
use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer};
use std::thread;
use std::time::Duration;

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
    use moo3_core::{Fixed, ShipId, StarId};
    use moo3_sim::combat::{Armor, Defenses, Weapon};
    use moo3_sim::fleet::{CombatProfile, Design, HullKind, Ship};
    let setups = ["Ann", "Bo"].map(|name| EmpireSetup {
        name: name.into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    });
    let mut s = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
    let gun = Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(10),
        far_damage: Fixed::from_int(10),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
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
        mission: 0,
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
        },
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

/// A person who, once the battle shows, gives `orders` (if any) and then
/// says they are done once those have come back.
struct Person {
    orders: Option<Vec<Command>>,
    shown: usize,
}

impl BattleSide for Person {
    fn shown(&mut self, _: &GameState, _: &GameState, _: &TurnReport) {
        self.shown += 1;
    }

    fn next(&mut self, wait: Duration) -> Option<BattleMove> {
        if let Some(o) = self.orders.take() {
            return Some(BattleMove::Orders(o));
        }
        thread::sleep(wait);
        // Shown at the start, then once for each order.
        (self.shown >= 2).then_some(BattleMove::Done)
    }
}

#[test]
fn a_battle_is_fought_from_two_machines() {
    let start = game();
    let (a, b) = (start.empires[1].id, start.empires[2].id);
    let probe = {
        let mut s = start.clone();
        s.advance(&[])
    };
    let battle = probe
        .battles
        .iter()
        .find(|x| x.film.is_some())
        .expect("the staged game has a battle the people are in");
    let star = battle.star;
    let film = battle.film.as_ref().unwrap();
    // The second's ship, on its own: it is sent away to the side.
    let mine = film
        .actors
        .iter()
        .map(|x| x.party)
        .find(|p| matches!(p, Party::Ship(id) if start.fleets.ships[id.0 as usize].owner == b))
        .unwrap();
    let order = Command::BattleOrder {
        star,
        at: 1,
        who: mine,
        order: Order::Move([0, 20_000]),
    };

    let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
    let addr = host.local_addr().unwrap();
    let guest_order = order.clone();
    let guest = thread::spawn(move || {
        let mut c = Connection::connect(addr).unwrap();
        c.hello(&versions(), "Bo").unwrap();
        let mut state = game();
        let mine = no_orders(b, &state);
        let mut side = Person {
            orders: Some(vec![guest_order]),
            shown: 0,
        };
        let e = b.0 as u8;
        let played =
            client_turn_fought(&mut state, &mut c, e, mine, &mut Vec::new(), &mut side).unwrap();
        (state.state_hash().full, played.orders, side.shown)
    });
    let (conn, _, _) = host.accept().unwrap();
    let mut seats = vec![Seat::new(conn, b.0 as u8)];
    let mut state = start.clone();
    let mut side = Person {
        orders: None,
        shown: 0,
    };
    let own = no_orders(a, &state);
    let played = host_turn_fought(
        &mut state,
        Some(a.0 as u8),
        Some(own),
        &mut seats,
        &mut Vec::new(),
        &mut side,
    )
    .unwrap();
    let (guest_hash, guest_orders, guest_shown) = guest.join().unwrap();
    assert_eq!(
        guest_hash,
        state.state_hash().full,
        "both came out the same"
    );
    assert_eq!(guest_orders, played.orders);
    assert_eq!(
        (side.shown, guest_shown),
        (2, 2),
        "shown, then again after the order"
    );
    // The order went in with the guest's orders, stamped no earlier than
    // when it was given.
    let given: Vec<&Command> = played
        .orders
        .iter()
        .filter(|x| x.issuer == Issuer::Empire(b))
        .flat_map(|x| &x.commands)
        .collect();
    assert!(
        matches!(given[..], [Command::BattleOrder { at, .. }] if *at >= 1),
        "{given:?}"
    );
    // Playing the turn here with those orders gives the same.
    let mut here = start.clone();
    here.advance(&played.orders);
    assert_eq!(here.state_hash().full, state.state_hash().full);
    // And the battle went otherwise than with no orders.
    let film = |r: &TurnReport| r.battles[0].film.clone().unwrap();
    assert_ne!(film(&played.report).frames, film(&probe).frames);
}
