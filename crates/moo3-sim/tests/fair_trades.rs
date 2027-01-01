//! Whether a computer empire judges a trade by what it gives and takes, in a game
//! of the original's (no) and in one of 1.3 (plan rows 10.10 and 10.20,
//! `docs/plans/fair-trades-1.3.md`).

#![allow(clippy::unwrap_used)]

use moo3_core::EmpireId;
use moo3_data::rules::RuleSet;
use moo3_sim::diplomacy::{self as d, status, Message};
use moo3_sim::exchange::{Goods, Item};
use moo3_sim::{
    Command, Controller, Edition, Empire, EmpireSetup, FleetRules, GalaxyConfig, GameState,
    RaceRules,
};
use std::path::Path;
use std::sync::Arc;

/// The bands of the shipped tables that the tests use: what an empire gives for 100
/// it asks for, by the relation.
const BARS: [i64; 17] = [
    -200, -181, -157, -133, -109, -85, -61, -37, -13, 14, 38, 62, 86, 110, 134, 158, 182,
];
const SHARES: [i64; 17] = [
    158, 150, 141, 133, 125, 116, 108, 100, 91, 83, 75, 66, 58, 50, 41, 33, 25,
];

/// Two computer empires that have met, the second with a gross product of
/// 10,000.
fn game(edition: Edition) -> (GameState, EmpireId, EmpireId) {
    static RULES: std::sync::OnceLock<moo3_data::rules::GameRules> = std::sync::OnceLock::new();
    let g = RULES.get_or_init(|| {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../moo3-data/tests/fixtures/spreadsheets");
        RuleSet::from_dir(&dir).unwrap().game_rules().unwrap()
    });
    let mut races = RaceRules::new(g, 2);
    let rules = &mut Arc::make_mut(&mut races).diplomacy;
    rules.relation_bar = BARS;
    rules.min_trade = SHARES;
    rules.tone = [60, 30, 10, 5, 10, 30, 60];
    rules.tone_missed = [1.0, 0.4, 0.0, -0.2, -0.4, -0.6, -0.8];
    for (kind, bounds) in [
        (d::EXCHANGE, [30, 40, 50, 60]),
        (d::DEMAND, [121, 136, 151, 166]),
        (d::CEASE_FIRE, [34, 44, 54, 64]),
    ] {
        let m = &mut rules.messages[usize::from(kind)];
        [m.max_refuse, m.max_no_answer, m.max_stall, m.max_counter] = bounds;
    }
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
            controller: Controller::Ai,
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

/// Something worth this much to the message's sender and to its receiver. What it is
/// does not matter here.
fn thing(worth: [i32; 2]) -> Item {
    let goods = Goods::Promise {
        kind: d::END_SANCTIONS,
        against: None,
    };
    Item { goods, worth }
}

/// An offer that gives its receiver what is worth `gets` to it, for what costs it
/// `gives`.
fn offer(kind: u8, (from, to): (EmpireId, EmpireId), gets: i32, gives: i32) -> Message {
    let mut m = Message::new(kind, from, to, 3, true);
    let list = |v: i32| (v != 0).then(|| thing([v, v])).into_iter().collect();
    m.items = [list(gets), list(gives)];
    m
}

/// `to` has read `m`, at this relation and with this much goodwill for trades.
fn read(s: &mut GameState, to: EmpireId, m: Message, relation: i32, warm: i32) {
    let r = s.diplomacy.relation_mut(m.from, m.to).unwrap();
    r.relation = relation;
    let judge = r.side_mut(to).unwrap();
    judge.reactions[3] = warm;
    judge.read = vec![m];
}

/// How often the empire accepts what it has read, refuses it, answers otherwise
/// and gives no answer, over many dice.
fn answers(s: &GameState, who: EmpireId) -> [u32; 4] {
    let mut out = [0; 4];
    for seed in 0..200 {
        let mut s = s.clone();
        s.seed = seed;
        let orders = moo3_sim::ai::orders(&s, who);
        let told = orders.iter().find_map(|c| match c {
            Command::ReplyMessage { status, .. } => Some(*status),
            Command::CounterMessage { .. } => Some(status::COUNTER),
            _ => None,
        });
        out[match told {
            Some(status::ACCEPTED) => 0,
            Some(status::REFUSED) => 1,
            Some(_) => 2,
            None => 3,
        }] += 1;
    }
    out
}

fn answers_to(edition: Edition, m: (u8, i32, i32), relation: i32, warm: i32) -> [u32; 4] {
    let (mut s, a, b) = game(edition);
    read(&mut s, b, offer(m.0, (a, b), m.1, m.2), relation, warm);
    answers(&s, b)
}

/// The original goes by the relation alone; in 1.3 a friend still gives four for
/// one, but not ten, and a neutral empire gives ten for nine.
#[test]
fn an_unfair_exchange_is_never_accepted() {
    for (relation, warm, unfair, fair) in
        [(200, 60, 24, 25), (0, 160, 90, 91), (-200, 260, 157, 158)]
    {
        for gets in [0, unfair, fair] {
            let m = (d::EXCHANGE, gets, 100);
            let then = answers_to(Edition::Original, m, relation, warm);
            assert_eq!(then, [200, 0, 0, 0], "{relation} {gets}");
            let now = answers_to(Edition::V1_3, m, relation, warm);
            let want = if gets == fair {
                [200, 0, 0, 0]
            } else {
                [0, 200, 0, 0]
            };
            assert_eq!(now, want, "{relation} {gets}");
        }
    }
}

/// On cool terms a fair offer is a matter of luck, and a better one has more of it.
#[test]
fn a_generous_exchange_is_accepted_more_often() {
    let of = |edition, gets| answers_to(edition, (d::EXCHANGE, gets, 100), 0, 100)[0];
    let then = [91, 140, 400].map(|gets| of(Edition::Original, gets));
    assert_eq!(then, [then[0]; 3]);
    let now = [91, 140, 400].map(|gets| of(Edition::V1_3, gets));
    // The tone, a plain one, moves the roll by 5 at most.
    assert!(
        now[0].abs_diff(then[0]) < 12,
        "barely fair: as the relation says"
    );
    assert!(now[0] < now[1] && now[1] < now[2], "{now:?}");
    // An offer that asks for nothing is as good as one can be.
    assert_eq!(
        answers_to(Edition::V1_3, (d::EXCHANGE, 5, 0), 0, 100)[0],
        now[2]
    );
}

/// A strong empire gives in to a weak one now and then, but not to an unfair
/// exchange, and the less the more a demand asks for.
#[test]
fn giving_in_to_the_weak_has_its_limits() {
    let yields = |edition, m: (u8, i32, i32)| {
        let (mut s, a, b) = game(edition);
        s.turn = 300;
        s.events.ranks[b.0 as usize] = 1;
        s.events.ranks[a.0 as usize] = 13;
        read(&mut s, b, offer(m.0, (a, b), m.1, m.2), 0, -300);
        answers(&s, b)[0]
    };
    for m in [
        (d::EXCHANGE, 10, 100),
        (d::EXCHANGE, 95, 100),
        (d::DEMAND, 0, 1250),
    ] {
        assert!(yields(Edition::Original, m) > 80);
    }
    assert_eq!(yields(Edition::V1_3, (d::EXCHANGE, 10, 100)), 0);
    assert!(yields(Edition::V1_3, (d::EXCHANGE, 95, 100)) > 80);
    let demands = [1, 1250, 2500].map(|v| yields(Edition::V1_3, (d::DEMAND, 0, v)));
    assert!(demands[0] > 80 && demands[1] < demands[0] && demands[2] == 0);
    assert!(demands[1] > 0, "{demands:?}");
}

/// The sender learns one technology that the other does not know, and so has one thing
/// to give.
fn one_technology(s: &mut GameState, (a, b): (EmpireId, EmpireId)) -> Item {
    let rules = s.races.clone().unwrap();
    let list = |s: &GameState| moo3_sim::exchange::technologies(s, a, b, a, None);
    for at in 0..rules.research.applications.len() {
        let mut rng = moo3_core::GameRng::stream(1, &[1]);
        let tech = &mut empire(s, a).tech;
        moo3_sim::projects::know(&rules.research, tech, at, 0, &mut rng);
        if !list(s).is_empty() {
            break;
        }
    }
    list(s)[0].0
}

/// Where the relation would have it accept or haggle, an empire offered too
/// little asks for what makes the exchange fair, if there is such a thing.
#[test]
fn an_unfair_exchange_is_haggled_over() {
    for edition in [Edition::Original, Edition::V1_3] {
        let (mut s, a, b) = game(edition);
        let item = one_technology(&mut s, (a, b));
        let worth = item.worth[1];
        assert!(worth > 1);
        for id in [a, b] {
            // So that it costs the sender less than a counter-offer may.
            empire(&mut s, id).ledger.gross_product = i64::from(item.worth[0]) * 50;
        }
        // At this relation as much as it gives: what is missing is its worth.
        let mut count = |missing: i32| {
            read(
                &mut s,
                b,
                offer(d::EXCHANGE, (a, b), 1000, 1000 + missing),
                -20,
                170,
            );
            answers(&s, b)
        };
        if edition.is_original() {
            assert_eq!(count(worth), [200, 0, 0, 0]);
        } else {
            assert_eq!(count(worth), [0, 0, 200, 0]);
            assert_eq!(count(worth + 1), [0, 200, 0, 0]);
        }
    }
}

/// What an empire is asked to add to its own exchange counts by what giving it costs.
#[test]
fn a_counter_offer_counts_by_what_it_costs() {
    let take = |edition, wanted: [i32; 2], warm| {
        let (mut s, a, b) = game(edition);
        let mut m = offer(d::EXCHANGE, (b, a), 100, 50);
        m.items = [vec![thing([50, 50])], vec![thing([100, 100])]];
        (m.status, m.reply_emphasis) = (status::COUNTER, 3);
        m.counter = vec![thing(wanted)];
        read(&mut s, b, m, 0, warm);
        answers(&s, b)[0]
    };
    let (cheap, dear) = ([1, 500], [500, 1]);
    assert_eq!(take(Edition::Original, cheap, -300), 0);
    assert_eq!(take(Edition::Original, dear, -300), 200);
    assert_eq!(take(Edition::V1_3, cheap, -300), 200);
    assert_eq!(take(Edition::V1_3, dear, -300), 0);
    // On good terms the original accepts at any price.
    assert_eq!(take(Edition::Original, cheap, 300), 200);
    assert_eq!(take(Edition::V1_3, cheap, 300), 200);
    assert_eq!(take(Edition::V1_3, dear, 300), 0);
}

/// Once the sender has answered a counter-offer, the matter is settled.
#[test]
fn a_settled_counter_offer_is_not_answered_again() {
    for (edition, again) in [(Edition::Original, 200), (Edition::V1_3, 0)] {
        for settled in [status::ACCEPTED, status::REFUSED] {
            let (mut s, a, b) = game(edition);
            let mut m = offer(d::EXCHANGE, (a, b), 100, 100);
            m.counter = vec![thing([5, 5])];
            (m.status, m.reply_emphasis) = (settled, 3);
            read(&mut s, b, m, 0, 300);
            assert_eq!(answers(&s, b)[..3].iter().sum::<u32>(), again);
        }
    }
}

/// A demand is the harder to accept the more it asks for, up to a quarter of the
/// gross product.
#[test]
fn a_larger_demand_is_accepted_less() {
    let of = |edition, v| answers_to(edition, (d::DEMAND, 0, v), 200, 40)[0];
    let then = [1, 500, 1250, 2500].map(|v| of(Edition::Original, v));
    assert_eq!(then, [then[0]; 4]);
    let now = [1, 500, 1250, 2500].map(|v| of(Edition::V1_3, v));
    assert!(now[0].abs_diff(then[0]) < 12, "next to nothing");
    assert!(
        now.windows(2).all(|w| w[1] < w[0]) && now[3] == 0,
        "{now:?}"
    );
}

/// And it costs its sender that much of the relation as it is read.
#[test]
fn a_demand_sours_the_relation_by_its_size() {
    let after = |edition, v| {
        let (mut s, a, b) = game(edition);
        empire(&mut s, b).controller = Controller::Human;
        empire(&mut s, a).controller = Controller::Human;
        let r = s.diplomacy.relation_mut(a, b).unwrap();
        r.relation = 150;
        r.side_mut(b).unwrap().inbox = vec![offer(d::DEMAND, (a, b), 0, v)];
        for id in [a, b] {
            // Those with a seat in the senate stay in contact.
            s.senate.seats[id.0 as usize] = moo3_sim::senate::seat::MEMBER;
        }
        s.advance(&[]);
        let product = s.gross_product(b).0;
        (s.diplomacy.relation(a, b).unwrap().relation, product)
    };
    let (none, product) = after(Edition::Original, 1);
    assert!(product > 0);
    assert_eq!(after(Edition::Original, i32::MAX / 2).0, none);
    // A tenth of the product is 40 points and a quarter the most, 100. Between
    // friends a third of a loss counts (`0x5b1fa0`).
    let tenth = after(Edition::V1_3, (product / 10) as i32).0;
    assert!((none - tenth - 13).abs() <= 1, "{none} {tenth}");
    let all = after(Edition::V1_3, product as i32).0;
    assert!((none - all - 33).abs() <= 1, "{none} {all}");
}

/// How an offer is worded counts in 1.3: a strong tone is a gamble, a plain one is
/// not.
#[test]
fn the_tone_counts() {
    let of = |edition, emphasis| {
        let (mut s, a, b) = game(edition);
        let mut m = Message::new(d::CEASE_FIRE, a, b, emphasis, true);
        m.mods = vec![Vec::new(); 4];
        read(&mut s, b, m, 0, 0);
        let r = s.diplomacy.relation_mut(a, b).unwrap();
        // Peace goes by the casus belli: a roll of 1 to 100, and refused to 34.
        r.side_mut(b).unwrap().casus_belli = -1;
        answers(&s, b)
    };
    let then = [0, 3, 6].map(|tone| of(Edition::Original, tone));
    assert_eq!(then, [then[0]; 3]);
    let now = [0, 3, 6].map(|tone| of(Edition::V1_3, tone));
    assert!(now[0] != now[1] && now[2] != now[1], "{now:?}");
    assert!(
        now[0][1] > now[1][1],
        "begging is refused more often: {now:?}"
    );
}

/// Land full of one's own people is worth more than the same land full of
/// strangers, and a valuable planet is dearer to its owner when asked for.
#[test]
fn a_planet_costs_its_owner_more() {
    let worth = |edition, sender: fn(EmpireId, EmpireId) -> EmpireId| {
        let (mut s, a, b) = game(edition);
        // The homeworld is never an item, so another planet is the capital.
        empire(&mut s, b).capital = Some(99);
        let list = moo3_sim::exchange::planets(&s, b, a, sender(a, b));
        let (item, _) = list[0];
        let Goods::Planet { star, orbit } = item.goods else {
            panic!("a planet")
        };
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let planet = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        let plain = moo3_sim::planet_value::worth_to(&s, star.0 as usize, planet, b).round();
        // The value its last turn left.
        let value = moo3_sim::planet_value::kept_value(&s, star.0 as usize, planet);
        let people = planet.body.regions.iter().map(|r| r.population.trunc());
        // The owner's worth, then the taker's.
        let [x, y] = item.worth.map(i64::from);
        let pair = if sender(a, b) == b { [x, y] } else { [y, x] };
        (pair, plain, i64::from(value), people.sum::<i64>())
    };
    let (asked, given) = (|a, _| a, |_, b| b);
    let (then, plain_then, value, people) = worth(Edition::Original, asked);
    assert!(value > 200, "a valuable planet: {value}");
    assert_eq!(then[0], 2 * plain_then, "only twice, for its own people");
    let (now, plain, ..) = worth(Edition::V1_3, asked);
    assert!(plain > plain_then + people, "{plain} {plain_then}");
    assert_eq!(now[0], 2 * (plain + 3 * value));
    assert!(now[1] < then[1] - 3 * value + plain, "{now:?} {then:?}");
    // Offered, it costs as much as when it is asked for.
    assert_eq!(worth(Edition::V1_3, given).0, now);
}

/// A planet worth this much to the message's sender and to its receiver.
fn planet(worth: [i32; 2]) -> Item {
    let star = moo3_core::StarId(0);
    Item {
        goods: Goods::Planet { star, orbit: 0 },
        worth,
    }
}

/// However good the terms, a planet goes for no less than its worth, and the rest of
/// the swap for its share. Where the share is above the worth it holds for both.
#[test]
fn a_planet_is_never_given_below_its_worth() {
    for (relation, warm, other, enough) in [
        (200, 60, 0, 100),
        (200, 60, 100, 125),
        (0, 160, 0, 100),
        (0, 160, 100, 191),
        (-200, 260, 0, 158),
        (-200, 260, 100, 316),
    ] {
        for gets in [enough - 1, enough] {
            let answer = |edition| {
                let (mut s, a, b) = game(edition);
                let mut m = offer(d::EXCHANGE, (a, b), gets, other);
                m.items[1].push(planet([100, 100]));
                read(&mut s, b, m, relation, warm);
                answers(&s, b)
            };
            assert_eq!(answer(Edition::Original), [200, 0, 0, 0]);
            let want = match gets == enough {
                true => [200, 0, 0, 0],
                false => [0, 200, 0, 0],
            };
            assert_eq!(answer(Edition::V1_3), want, "{relation} {other} {gets}");
        }
    }
}

/// Nor is one added to an empire's own swap below its worth, by either way to take
/// a counter-offer.
#[test]
fn a_planet_in_a_counter_offer_costs_its_worth() {
    let take = |edition, wanted: Item, relation, warm| {
        let (mut s, a, b) = game(edition);
        let mut m = offer(d::EXCHANGE, (b, a), 0, 0);
        m.items = [vec![thing([50, 50])], vec![thing([200, 200])]];
        (m.status, m.reply_emphasis) = (status::COUNTER, 3);
        m.counter = vec![wanted];
        read(&mut s, b, m, relation, warm);
        answers(&s, b)[0]
    };
    // A friend gives the 50 for 13, so 187 are left for the planet.
    for (worth, taken) in [(187, 200), (188, 0)] {
        let w = [worth, worth];
        assert_eq!(take(Edition::V1_3, planet(w), 200, 60), taken, "{worth}");
        assert_eq!(take(Edition::V1_3, thing(w), 200, 60), 200);
        assert_eq!(take(Edition::Original, planet(w), 200, 60), 200);
    }
    // In a feud 1.68 times what it gets is given by what it costs, but no planet.
    let w = [250, 250];
    assert_eq!(take(Edition::V1_3, thing(w), -200, -300), 200);
    assert_eq!(take(Edition::V1_3, planet(w), -200, -300), 0);
}

/// A computer asks for no planet on top of a swap that would then cost the other
/// more than it gets, as it would refuse that itself.
#[test]
fn no_planet_is_asked_for_on_top_below_its_worth() {
    for edition in [Edition::Original, Edition::V1_3] {
        let (mut s, a, b) = game(edition);
        empire(&mut s, a).capital = Some(99);
        s.diplomacy.relation_mut(a, b).unwrap().relation = 200;
        // A poor planet with few people, and those strangers: no other is asked for
        // in return.
        let (species, race) = (7, 0);
        let all = s.galaxy.systems.iter_mut().flatten();
        for p in all
            .flat_map(|x| &mut x.planets)
            .filter(|p| p.owner == Some(a))
        {
            p.standing.worth = Some(50);
            for r in &mut p.body.regions {
                r.ecosystem = -2;
                r.population = moo3_core::Fixed::ONE;
                r.people = Some(moo3_sim::system::People { species, race });
            }
        }
        let list = moo3_sim::exchange::planets(&s, a, b, a);
        let (item, weight) = list[0];
        assert!(list.len() == 1 && weight > 0, "{list:?}");
        let costs = item.worth[0];
        // A counter-offer is worth 2% to 8% of this, and the planet 4%.
        let product = i64::from(costs) * 25;
        let asked = |gets: i32| {
            let m = offer(d::EXCHANGE, (a, b), 40, gets);
            let asks = |seed| {
                let mut rng = moo3_core::GameRng::stream(seed, &[1]);
                moo3_sim::exchange::counter(&s, b, &m, product, &mut rng)
            };
            let mut items = (0..200).filter_map(asks);
            items.any(|i| i.goods == item.goods)
        };
        // The 40 cost a friend 10 more.
        assert!(asked(costs + 10), "{edition:?}");
        assert_eq!(asked(costs + 9), edition.is_original());
    }
}

/// A game of the original's with an exchange and a demand in it is the same turn
/// for turn as by the build before, and one of 1.3 is not.
#[test]
fn an_original_game_plays_as_before() {
    let before = moo3_sim::PastRules {
        trades_unweighed: true,
        ..Default::default()
    };
    for edition in [Edition::Original, Edition::V1_3] {
        let (mut now, a, b) = game(edition);
        for id in [a, b] {
            now.senate.seats[id.0 as usize] = moo3_sim::senate::seat::MEMBER;
        }
        read(&mut now, b, offer(d::EXCHANGE, (a, b), 1, 100), 150, 100);
        let r = now.diplomacy.relation_mut(a, b).unwrap();
        let inbox = &mut r.side_mut(b).unwrap().inbox;
        inbox.push(offer(d::DEMAND, (a, b), 0, 9_000));
        let mut then = now.clone();
        for turn in 0..6 {
            let same = now.advance(&[]).hash == then.advance_by(&[], before).hash;
            assert_eq!(same, edition.is_original(), "turn {turn} of {edition:?}");
        }
    }
}

/// Proposals of every sort: peace, a treaty, a trade agreement, a demand and a fair
/// exchange.
const PROPOSALS: [u8; 5] = [
    d::CEASE_FIRE,
    d::NON_AGGRESSION_PACT,
    d::ECONOMIC_TRADE,
    d::DEMAND,
    d::EXCHANGE,
];

/// The reply roll to this kind of message always gives `status`.
fn always(s: &mut GameState, kind: u8, answer: u8) {
    let rules = &mut Arc::make_mut(s.races.as_mut().unwrap()).diplomacy;
    let m = &mut rules.messages[usize::from(kind)];
    let to = |top| if answer <= top { 10_000 } else { -10_000 };
    m.max_refuse = to(status::REFUSED);
    m.max_no_answer = to(status::NO_ANSWER);
    m.max_stall = to(status::STALL);
    m.max_counter = to(status::COUNTER);
}

/// The one who reads the offer, and the answers it gives over many dice.
fn told(edition: Edition, kind: u8, rolled: u8, product: i64) -> Vec<Option<u8>> {
    let (mut s, a, b) = game(edition);
    always(&mut s, kind, rolled);
    // What may be asked for costs the sender 2% to 8% of this.
    empire(&mut s, a).ledger.gross_product = product;
    // An empire so much stronger takes back most refusals.
    s.turn = 300;
    (s.events.ranks[a.0 as usize], s.events.ranks[b.0 as usize]) = (13, 1);
    let mut m = match kind {
        d::DEMAND => offer(kind, (a, b), 0, 1),
        d::EXCHANGE => offer(kind, (a, b), 100, 100),
        _ => offer(kind, (a, b), 0, 0),
    };
    m.mods = vec![Vec::new(); 4];
    read(&mut s, b, m, 0, 0);
    let answer = |seed| {
        let mut s = s.clone();
        s.seed = seed;
        let orders = moo3_sim::ai::orders(&s, b);
        orders.iter().find_map(|c| match c {
            Command::ReplyMessage { status, .. } => Some(*status),
            Command::CounterMessage { .. } => Some(status::COUNTER),
            _ => None,
        })
    };
    (0..50).map(answer).collect()
}

/// An empire that wants something besides and finds nothing in its price range says
/// nothing in the original, and refuses in 1.3, however weak the sender.
#[test]
fn nothing_to_ask_for_is_a_refusal() {
    for kind in PROPOSALS {
        let of = |edition| told(edition, kind, status::COUNTER, 0);
        assert_eq!(of(Edition::Original), [None; 50], "{kind}");
        assert_eq!(of(Edition::V1_3), [Some(status::REFUSED); 50], "{kind}");
    }
}

/// An empire that rolls no answer, or puts the offer off, still does.
#[test]
fn a_rolled_silence_stays() {
    for kind in PROPOSALS {
        for rolled in [status::NO_ANSWER, status::STALL] {
            for edition in [Edition::Original, Edition::V1_3] {
                assert_eq!(told(edition, kind, rolled, 0), [Some(rolled); 50], "{kind}");
            }
        }
    }
}

/// What fits the price rolled is still asked for, and the refusal draws no dice: the
/// offer read next is answered as in the original.
#[test]
fn what_fits_is_still_asked_for() {
    let of = |edition| {
        let (mut s, a, b) = game(edition);
        let item = one_technology(&mut s, (a, b));
        // Only a roll of 5 of 2 to 8 makes it cost what may be asked for.
        empire(&mut s, a).ledger.gross_product = i64::from(item.worth[0]) * 20;
        always(&mut s, d::NON_AGGRESSION_PACT, status::COUNTER);
        // The tone counts in 1.3 alone, and the other offer never makes it want more.
        let rules = &mut Arc::make_mut(s.races.as_mut().unwrap()).diplomacy;
        rules.tone = [0; 7];
        let peace = &mut rules.messages[usize::from(d::CEASE_FIRE)];
        peace.max_counter = peace.max_stall;
        let m = |kind| {
            let mut m = offer(kind, (a, b), 0, 0);
            m.mods = vec![Vec::new(); 4];
            m
        };
        read(&mut s, b, m(d::NON_AGGRESSION_PACT), 0, 0);
        let side = s.diplomacy.relation_mut(a, b).unwrap().side_mut(b).unwrap();
        side.read.push(m(d::CEASE_FIRE));
        let answers = |seed| {
            let mut s = s.clone();
            s.seed = seed;
            let mut orders = moo3_sim::ai::orders(&s, b);
            orders.retain(|c| {
                matches!(
                    c,
                    Command::ReplyMessage { .. } | Command::CounterMessage { .. }
                )
            });
            orders
        };
        (0..200).map(answers).collect::<Vec<_>>()
    };
    let (then, now) = (of(Edition::Original), of(Edition::V1_3));
    let refused = |c: &Command| matches!(c, Command::ReplyMessage { index: 0, status, .. } if *status == status::REFUSED);
    let counters = |all: &[Vec<Command>]| {
        let of = |c: &&Command| matches!(c, Command::CounterMessage { index: 0, .. });
        all.iter().flatten().filter(of).count()
    };
    let asked = counters(&now);
    assert!((1..200).contains(&asked), "{asked}");
    assert_eq!(
        now.iter().flatten().filter(|c| refused(c)).count(),
        200 - asked
    );
    for (then, mut now) in then.into_iter().zip(now) {
        now.retain(|c| !refused(c));
        assert_eq!(then, now);
    }
}
