//! What sanctions, an embargo and an open border do to the trade of two empires in a
//! game of the original's (to their spaceports nothing) and in one of 1.3 (plan row 10.21,
//! `docs/plans/sanctions-trade-1.3.md`).

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::modifier::Op;
use moo3_data::rules::diplomacy::modifiers;
use moo3_data::rules::RuleSet;
use moo3_sim::diplomacy::{self as d, Message, Rolled};
use moo3_sim::economy::AreaKind;
use moo3_sim::exchange::{promises, Goods};
use moo3_sim::modifiers::Tag;
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, FleetRules, GalaxyConfig, GameState,
    Issuer, PastRules, RaceRules,
};
use std::path::Path;
use std::sync::Arc;

/// Two people's empires that have met, with a spaceport each on planets of one system.
struct World {
    s: GameState,
    me: EmpireId,
    them: EmpireId,
    star: StarId,
    orbits: [u8; 2],
}

fn world(edition: Edition) -> World {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    {
        let rules = Arc::make_mut(&mut races);
        // What local travel pays, then trade in a system and beyond, then the three rates.
        rules.dea.base_values = vec![(String::new(), Fixed::ZERO); 18];
        for _ in 0..6 {
            rules.dea.base_values.push((String::new(), Fixed::ONE));
        }
        rules.dea.population_req[7] = [Fixed::ZERO; 2];
        rules.diplomacy.promise_relation = [-200; 4];
        for (kind, offer, ongoing) in [
            (d::IMPOSE_SANCTIONS, "CRTreaty+=-20", "TradeAmt*=0.6"),
            (d::SANCTIONS_TO_EMBARGO, "CRTreaty+=-30", "TradeAmt*=0.1"),
            (d::IMPOSE_EMBARGO, "CRTreaty+=-70", "TradeAmt*=0.1"),
        ] {
            let m = &mut rules.diplomacy.messages[usize::from(kind)];
            (m.offer, m.ongoing) = (modifiers(offer), modifiers(ongoing));
        }
    }
    let config = GalaxyConfig {
        edition,
        star_count: 20,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(FleetRules::new(&g, &Default::default()))),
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
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let star = s.empires[1].home.unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    // The other empire gets a planet like the homeworld beside it.
    let home = system.planets.iter().position(|p| p.owner == Some(me));
    let home = home.unwrap();
    let mut twin = system.planets[home].clone();
    let free = |o: &u8| system.planets.iter().all(|p| p.orbit != *o);
    twin.orbit = (0..20).find(free).unwrap();
    twin.owner = Some(them);
    twin.budget = Default::default();
    let orbits = [system.planets[home].orbit, twin.orbit];
    system.planets.push(twin);
    for p in &mut system.planets {
        if orbits.contains(&p.orbit) {
            let regions = p.body.regions.iter_mut();
            let most = regions.max_by_key(|r| r.population).unwrap();
            most.areas.0[2] = Some(AreaKind::Spaceport);
        }
    }
    s.advance(&[]);
    let r = s.diplomacy.relation_mut(me, them).unwrap();
    r.contact = 1;
    World {
        s,
        me,
        them,
        star,
        orbits,
    }
}

/// `from` has this pronouncement in force on the other.
fn punish(w: &mut World, kind: u8, from: EmpireId, share: &str) {
    let to = if from == w.me { w.them } else { w.me };
    let mut m = Message::new(kind, from, to, 3, false);
    m.status = d::status::DONE;
    m.mods = vec![Vec::new(); 4];
    m.mods[3].push(Rolled {
        tag: Tag::new("TradeAmt"),
        op: Op::Mul,
        value: Fixed::parse_decimal(share).unwrap(),
    });
    let r = w.s.diplomacy.relation_mut(w.me, w.them).unwrap();
    r.pronouncements.push(m);
    r.side_mut(from).unwrap().flags |= match kind {
        d::IMPOSE_SANCTIONS => d::SANCTIONS,
        _ => d::EMBARGO,
    };
}

/// What the two planets' spaceports earn in the next turn.
fn ports(w: &World, past: PastRules) -> [i64; 2] {
    let mut s = w.s.clone();
    s.advance_by(&[], past);
    let system = s.galaxy.systems[w.star.0 as usize].as_ref().unwrap();
    w.orbits.map(|o| {
        let p = system.planets.iter().find(|p| p.orbit == o).unwrap();
        p.economy.trade
    })
}

#[test]
fn punishments_lower_the_trade_of_spaceports_in_1_3_only() {
    for edition in Edition::ALL {
        let w = world(edition);
        let free = ports(&w, PastRules::default());
        assert!(free.iter().all(|&t| t > 100), "{free:?}");
        for (kind, share) in [(d::IMPOSE_SANCTIONS, "0.6"), (d::IMPOSE_EMBARGO, "0.1")] {
            let mut held = world(edition);
            let them = held.them;
            punish(&mut held, kind, them, share);
            let now = ports(&held, PastRules::default());
            let before = PastRules {
                sanctions_spare_trade: true,
                ..Default::default()
            };
            assert_eq!(ports(&held, before), free);
            if edition.is_original() {
                assert_eq!(now, free);
                continue;
            }
            // A port earns by the root of what the other would buy.
            let root = share.parse::<f64>().unwrap().sqrt();
            for (now, free) in now.into_iter().zip(free) {
                let part = now as f64 / free as f64;
                assert!((part - root).abs() < 0.01, "{part} for {share}");
            }
        }
    }
}

#[test]
fn whoever_has_the_embargo_promises_its_end_in_1_3() {
    let offered = |w: &World, giver, taker| -> Vec<u8> {
        let all = promises(&w.s, giver, taker, giver).into_iter();
        all.filter_map(|(i, _)| match i.goods {
            Goods::Promise {
                kind,
                against: None,
            } => Some(kind),
            _ => None,
        })
        .filter(|k| (d::END_EMBARGO..=d::END_SANCTIONS).contains(k))
        .collect()
    };
    for edition in Edition::ALL {
        let mut w = world(edition);
        let (me, them) = (w.me, w.them);
        punish(&mut w, d::IMPOSE_EMBARGO, them, "0.1");
        let ends = vec![d::END_EMBARGO, d::EASE_EMBARGO];
        let (holder, other) = (offered(&w, them, me), offered(&w, me, them));
        match edition {
            Edition::Original => assert_eq!((holder, other), (vec![], ends)),
            Edition::V1_3 => assert_eq!((holder, other), (ends, vec![])),
        }
        let mut w = world(edition);
        punish(&mut w, d::IMPOSE_SANCTIONS, them, "0.6");
        let (holder, other) = (offered(&w, them, me), offered(&w, me, them));
        let ends = vec![d::END_SANCTIONS];
        match edition {
            Edition::Original => assert_eq!((holder, other), (vec![], ends)),
            Edition::V1_3 => assert_eq!((holder, other), (ends, vec![])),
        }
    }
}

/// Raised sanctions weigh by their own row: -30 on a core reaction, not an embargo's -70.
#[test]
fn raised_sanctions_have_their_own_figures_in_1_3() {
    let cost = |edition, past: PastRules| {
        let mut w = world(edition);
        let (me, them) = (w.me, w.them);
        punish(&mut w, d::IMPOSE_SANCTIONS, me, "0.6");
        let mut orders = CommandBuffer::new(Issuer::Empire(me), w.s.turn);
        orders.push(Command::SendMessage {
            to: them,
            kind: d::SANCTIONS_TO_EMBARGO,
            emphasis: 3,
            justified: false,
        });
        let mut calm = w.s.clone();
        let report = w.s.advance_by(&[orders], past);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        calm.advance_by(&[], past);
        let of = |s: &GameState| {
            let r = s.diplomacy.relation(me, them).unwrap();
            r.side(me).unwrap().reactions[0]
        };
        let r = w.s.diplomacy.relation(me, them).unwrap();
        assert_eq!(r.punishment(me), Some(d::IMPOSE_EMBARGO));
        of(&calm) - of(&w.s)
    };
    let before = PastRules {
        sanctions_spare_trade: true,
        ..Default::default()
    };
    let (dear, mild) = (
        cost(Edition::V1_3, before),
        cost(Edition::V1_3, PastRules::default()),
    );
    assert_eq!(dear - mild, 40, "{dear} and {mild}");
    assert_eq!(cost(Edition::Original, PastRules::default()), dear);
}

/// An empire that promises the end of its embargo in an exchange ends it, also one it raised
/// from sanctions, and the spaceports trade in full again.
#[test]
fn a_promise_in_an_exchange_ends_the_embargo_in_1_3() {
    let mut w = world(Edition::V1_3);
    let (me, them) = (w.me, w.them);
    let free = ports(&w, PastRules::default());
    punish(&mut w, d::IMPOSE_EMBARGO, me, "0.1");
    punish(&mut w, d::SANCTIONS_TO_EMBARGO, me, "0.1");
    w.s.diplomacy.relation_mut(me, them).unwrap().relation = 100;
    assert!(ports(&w, PastRules::default())[0] * 2 < free[0]);
    let mut offer = CommandBuffer::new(Issuer::Empire(me), w.s.turn);
    offer.push(Command::SendOffer {
        to: them,
        kind: d::EXCHANGE,
        emphasis: 3,
        gives: vec![Goods::Promise {
            kind: d::END_EMBARGO,
            against: None,
        }],
        asks: vec![],
    });
    let report = w.s.advance(&[offer]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let read = &w.s.diplomacy.relation(me, them).unwrap();
    let read = &read.side(them).unwrap().read;
    let index = read.iter().position(|m| m.kind == d::EXCHANGE).unwrap() as u32;
    let mut yes = CommandBuffer::new(Issuer::Empire(them), w.s.turn);
    yes.push(Command::ReplyMessage {
        to: me,
        index,
        status: d::status::ACCEPTED,
        emphasis: 3,
    });
    let report = w.s.advance(&[yes]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    w.s.advance(&[]);
    let r = w.s.diplomacy.relation(me, them).unwrap();
    assert_eq!(r.punishment(me), None);
    assert_eq!(r.trade_share(), Fixed::ONE);
}
