//! What becomes of a gift by its answer, in a game of the original's (it is given
//! whatever the answer, and again after a stall) and in one of 1.3, where it takes a
//! yes (bug 178, plan row 10.19, `docs/plans/ambassadors-speak-1.3.md`).

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, StarId};
use moo3_data::rules::RuleSet;
use moo3_sim::diplomacy::{self as d, status};
use moo3_sim::exchange::{technologies, Goods};
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, Empire, EmpireSetup, FleetRules, GalaxyConfig,
    GameState, Issuer, RaceRules, TurnReport,
};
use std::path::Path;
use std::sync::Arc;

/// Two people's empires that have met.
fn game(edition: Edition) -> (GameState, EmpireId, EmpireId) {
    static RULES: std::sync::OnceLock<moo3_data::rules::GameRules> = std::sync::OnceLock::new();
    let g = RULES.get_or_init(|| {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../moo3-data/tests/fixtures/spreadsheets");
        RuleSet::from_dir(&dir).unwrap().game_rules().unwrap()
    });
    let races = RaceRules::new(g, 2);
    let config = GalaxyConfig {
        edition,
        star_count: 20,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(FleetRules::new(g, &Default::default()))),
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
    let (a, b) = (s.empires[1].id, s.empires[2].id);
    let party = |id| d::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    if s.diplomacy.relation(a, b).is_none() {
        let rules = s.races.clone().unwrap();
        d::establish(&mut s.diplomacy, &rules.diplomacy, &party(a), &party(b), 1);
    }
    for id in [a, b] {
        empire(&mut s, id).ledger.gross_product = 10_000;
        s.senate.seats[id.0 as usize] = moo3_sim::senate::seat::MEMBER;
    }
    // Nobody is placed above the other.
    s.events.ranks = [1; moo3_sim::events::SLOTS];
    let r = s.diplomacy.relation_mut(a, b).unwrap();
    for side in &mut r.sides {
        (side.base_core, side.government, side.reactions) = (0, 0, [0; 6]);
        side.read.clear();
    }
    (s, a, b)
}

fn empire(s: &mut GameState, id: EmpireId) -> &mut Empire {
    s.empires.iter_mut().find(|e| e.id == id).unwrap()
}

/// `from` learns one technology that `to` does not know.
fn learns(s: &mut GameState, from: EmpireId, to: EmpireId) -> Goods {
    let rules = s.races.clone().unwrap();
    for at in 0..rules.research.applications.len() {
        let mut rng = moo3_core::GameRng::stream(1, &[1]);
        let tech = &mut empire(s, from).tech;
        moo3_sim::projects::know(&rules.research, tech, at, 0, &mut rng);
        if let Some(i) = technologies(s, from, to, from, None).first() {
            return i.0.goods;
        }
    }
    panic!("nothing to give");
}

fn has(s: &GameState, who: EmpireId, goods: Goods) -> bool {
    let Goods::Tech(app) = goods else {
        panic!("a technology");
    };
    let e = s.empire(who).unwrap();
    let project = e.tech.apps[usize::from(app)].project.as_ref();
    project.is_some_and(|p| p.state == moo3_sim::projects::state::COMPLETE)
}

fn owner(s: &GameState, star: StarId, orbit: u8) -> Option<EmpireId> {
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let planet = system.planets.iter().find(|p| p.orbit == orbit);
    planet.unwrap().owner
}

fn play(s: &mut GameState, by: EmpireId, command: Command) -> TurnReport {
    let order = CommandBuffer {
        issuer: Issuer::Empire(by),
        turn: s.turn,
        commands: vec![command],
    };
    let r = s.advance(&[order]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    r
}

fn gift(to: EmpireId, goods: Goods) -> Command {
    Command::SendOffer {
        to,
        kind: d::GIFT,
        emphasis: 3,
        gives: vec![goods],
        asks: Vec::new(),
    }
}

/// The place and the status of the gift `who` has before it.
fn before(s: &GameState, who: EmpireId, other: EmpireId) -> Option<(u32, u8)> {
    let r = s.diplomacy.relation(who, other).unwrap();
    let side = &r.sides[usize::from(r.empires.0 != who)];
    let at = side.read.iter().position(|m| m.kind == d::GIFT)?;
    Some((at as u32, side.read[at].status))
}

fn answer(s: &mut GameState, who: EmpireId, to: EmpireId, status: u8) {
    let index = before(s, who, to).expect("a gift to answer").0;
    let command = Command::ReplyMessage {
        to,
        index,
        status,
        emphasis: 3,
    };
    play(s, who, command);
}

/// How much `who` holds what it was given in favour of `from`.
fn goodwill(s: &GameState, who: EmpireId, from: EmpireId) -> i32 {
    let r = s.diplomacy.relation(who, from).unwrap();
    r.sides[usize::from(r.empires.0 != who)].base_core
}

/// A gift from the first to the second, read, and what it gives.
fn given(edition: Edition) -> (GameState, [EmpireId; 2], Goods) {
    let (mut s, a, b) = game(edition);
    let goods = learns(&mut s, a, b);
    play(&mut s, a, gift(b, goods));
    assert_eq!(before(&s, b, a).unwrap().1, status::NEW);
    assert!(!has(&s, b, goods), "only read so far");
    (s, [a, b], goods)
}

#[test]
fn a_gift_is_had_once_it_is_accepted() {
    for edition in Edition::ALL {
        for said in [
            Some(status::ACCEPTED),
            Some(status::REFUSED),
            Some(status::NO_ANSWER),
            None,
        ] {
            let (mut s, [a, b], goods) = given(edition);
            let was = goodwill(&s, b, a);
            match said {
                Some(said) => answer(&mut s, b, a, said),
                None => drop(s.advance(&[])),
            }
            let gets = edition.is_original() || said == Some(status::ACCEPTED);
            assert_eq!(has(&s, b, goods), gets, "{edition:?} {said:?}");
            assert_eq!(goodwill(&s, b, a) > was, gets, "{edition:?} {said:?}");
            // The giver keeps what it knows, and it is over.
            assert!(has(&s, a, goods));
            s.advance(&[]);
            s.advance(&[]);
            assert_eq!(has(&s, b, goods), gets);
            assert_eq!(before(&s, b, a), None);
        }
    }
}

#[test]
fn a_gift_put_off_can_be_accepted_later() {
    for edition in Edition::ALL {
        let (mut s, [a, b], goods) = given(edition);
        for _ in 0..2 {
            answer(&mut s, b, a, status::STALL);
            assert_eq!(before(&s, b, a).unwrap().1, status::STALL);
            assert_eq!(has(&s, b, goods), edition.is_original());
        }
        let mut no = s.clone();
        answer(&mut no, b, a, status::REFUSED);
        assert_eq!(has(&no, b, goods), edition.is_original());
        let was = goodwill(&s, b, a);
        answer(&mut s, b, a, status::ACCEPTED);
        assert!(has(&s, b, goods));
        // The original warms for it every time.
        assert_eq!(goodwill(&s, b, a), was + 1);
    }
}

/// What the taker found or the giver lost while the gift was put off is not given,
/// and earns nothing.
#[test]
fn a_gift_that_can_no_longer_be_given_is_nothing() {
    for edition in Edition::ALL {
        let (mut s, [a, b], goods) = given(edition);
        answer(&mut s, b, a, status::STALL);
        let Goods::Tech(app) = goods else {
            panic!("a technology");
        };
        let app = usize::from(app);
        let known = empire(&mut s, a).tech.apps[app].project.clone();
        empire(&mut s, b).tech.apps[app].project = known;
        let was = goodwill(&s, b, a);
        answer(&mut s, b, a, status::ACCEPTED);
        assert_eq!(goodwill(&s, b, a) > was, edition.is_original());
    }
}

/// A planet given, put off, and by then somebody else's.
#[test]
fn a_planet_lost_since_is_not_given() {
    for lost in [false, true] {
        let (mut s, a, b) = game(Edition::V1_3);
        let e = empire(&mut s, a);
        let (star, orbit) = (e.home.unwrap(), e.capital.take().unwrap());
        play(&mut s, a, gift(b, Goods::Planet { star, orbit }));
        answer(&mut s, b, a, status::STALL);
        assert_eq!(owner(&s, star, orbit), Some(a), "put off, it stays");
        let third = s.empires[0].id;
        if lost {
            assert!(s.hand_over(star, orbit, a, third));
        }
        let was = goodwill(&s, b, a);
        answer(&mut s, b, a, status::ACCEPTED);
        assert_eq!(owner(&s, star, orbit), Some(if lost { third } else { b }));
        assert_eq!(goodwill(&s, b, a) > was, !lost);
    }
}

/// Asked for something more, the giver has a bargain before it: both things change
/// hands once it agrees, and nothing does otherwise.
#[test]
fn a_counter_offer_makes_a_gift_a_bargain() {
    for edition in Edition::ALL {
        for said in [Some(status::ACCEPTED), Some(status::REFUSED), None] {
            let (mut s, [a, b], goods) = given(edition);
            let was = goodwill(&s, b, a);
            // What is asked for is the giver's too: its planet.
            let e = empire(&mut s, a);
            let (star, orbit) = (e.home.unwrap(), e.capital.take().unwrap());
            let second = Goods::Planet { star, orbit };
            let index = before(&s, b, a).unwrap().0;
            let asks = vec![second];
            let counter = Command::CounterMessage {
                to: a,
                index,
                emphasis: 3,
                asks,
            };
            play(&mut s, b, counter);
            let original = edition.is_original();
            assert_eq!(has(&s, b, goods), original);
            assert_eq!(before(&s, a, b).unwrap().1, status::COUNTER);
            match said {
                Some(said) => answer(&mut s, a, b, said),
                None => drop(s.advance(&[])),
            }
            let yes = said == Some(status::ACCEPTED);
            assert_eq!(has(&s, b, goods), original || yes, "{edition:?} {said:?}");
            let holder = if !original && yes { b } else { a };
            assert_eq!(owner(&s, star, orbit), Some(holder), "{edition:?} {said:?}");
            if !original {
                assert_eq!(goodwill(&s, b, a), was, "a bargain earns none");
            }
            s.advance(&[]);
            s.advance(&[]);
            assert_eq!(has(&s, b, goods), original || yes);
        }
    }
}

/// A computer empire takes every gift in 1.3, without a roll; in the original it
/// says nothing and has it all the same. The giver hears of the yes.
#[test]
fn a_computer_accepts_every_gift() {
    for edition in Edition::ALL {
        for relation in [-200, 0, 200] {
            let (mut s, [a, b], goods) = given(edition);
            empire(&mut s, b).controller = Controller::Ai;
            s.diplomacy.relation_mut(a, b).unwrap().relation = relation;
            let replies = |s: &GameState| -> Vec<(u8, u8)> {
                let all = moo3_sim::ai::orders(s, b);
                let all = all.iter().filter_map(|c| match c {
                    Command::ReplyMessage {
                        to,
                        status,
                        emphasis,
                        ..
                    } if *to == a => Some((*status, *emphasis)),
                    _ => None,
                });
                all.collect()
            };
            let want = match edition.is_original() {
                true => vec![],
                false => vec![(status::ACCEPTED, 2)],
            };
            for seed in 0..20 {
                s.seed = seed;
                assert_eq!(replies(&s), want);
            }
            // Its other orders come from the same dice as without the gift.
            let others = |s: &GameState| {
                let mut all = moo3_sim::ai::orders(s, b);
                all.retain(|c| !matches!(c, Command::ReplyMessage { .. }));
                all
            };
            let mut without = s.clone();
            let r = without.diplomacy.relation_mut(a, b).unwrap();
            r.side_mut(b).unwrap().read.clear();
            assert_eq!(others(&s), others(&without));
            s.advance(&[]);
            assert!(has(&s, b, goods), "{edition:?} {relation}");
            let heard = before(&s, a, b).map(|m| m.1);
            let want = (!edition.is_original()).then_some(status::ACCEPTED);
            assert_eq!(heard, want);
        }
    }
}

/// The New Orions take one too, and so does a senator from an empire the senate
/// has isolated.
#[test]
fn nobody_is_too_proud_for_a_gift() {
    let (mut s, a, b) = game(Edition::V1_3);
    let orions = s.empires[0].id;
    let put = |s: &mut GameState, to: EmpireId| {
        let Some(r) = s.diplomacy.relation_mut(a, to) else {
            return false;
        };
        let m = d::Message::new(d::GIFT, a, to, 3, true);
        let side = r.side_mut(to).unwrap();
        side.read = vec![m];
        true
    };
    s.senate.punished[a.0 as usize] |= 1 << moo3_sim::senate::punish::ISOLATION;
    for to in [orions, b] {
        if !put(&mut s, to) {
            assert_eq!(to, orions);
            let party = |id| d::Party {
                id,
                species: 0,
                government: 0,
                no_slaves: false,
                mods: Default::default(),
                gross_product: 0,
                research: 0,
                taxes: 0,
                series: 0,
                member: false,
                stars: Default::default(),
            };
            let rules = s.races.clone().unwrap();
            d::establish(&mut s.diplomacy, &rules.diplomacy, &party(a), &party(to), 1);
            assert!(put(&mut s, to));
        }
        empire(&mut s, to).controller = Controller::Ai;
        let all = moo3_sim::ai::orders(&s, to);
        let yes = all.iter().any(|c| {
            matches!(c, Command::ReplyMessage { to, status: status::ACCEPTED, emphasis: 2, .. } if *to == a)
        });
        assert!(yes, "{to:?}");
    }
}
