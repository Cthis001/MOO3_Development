//! Tribute, in a game of the original's and in one of 1.3 (plan row 10.7).
//!
//! What a tribute moves is told by a twin: the same game without it.

#![allow(clippy::unwrap_used)]

use moo3_core::EmpireId;
use moo3_data::rules::RuleSet;
use moo3_sim::diplomacy::{self as d, status, Message};
use moo3_sim::exchange::{Goods, Item};
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, Empire, EmpireSetup, FleetRules, GalaxyConfig,
    GameState, Issuer, PastRules, RaceRules,
};
use std::path::Path;
use std::sync::Arc;

/// Three people's empires that have met and keep their money.
fn game(edition: Edition) -> (GameState, [EmpireId; 3]) {
    static RULES: std::sync::OnceLock<moo3_data::rules::GameRules> = std::sync::OnceLock::new();
    let g = RULES.get_or_init(|| {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../moo3-data/tests/fixtures/spreadsheets");
        RuleSet::from_dir(&dir).unwrap().game_rules().unwrap()
    });
    let config = GalaxyConfig {
        edition,
        star_count: 20,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(g, 2)),
        fleet: Some(Arc::new(FleetRules::new(g, &Default::default()))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..3)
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
    let ids = [s.empires[1].id, s.empires[2].id, s.empires[3].id];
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
    for (i, j) in [(0, 1), (0, 2), (1, 2)] {
        let rules = s.races.clone().unwrap();
        let (a, b) = (party(ids[i]), party(ids[j]));
        if s.diplomacy.relation(a.id, b.id).is_none() {
            d::establish(&mut s.diplomacy, &rules.diplomacy, &a, &b, 1);
        }
    }
    for id in ids {
        // Those with a seat in the senate stay in contact.
        s.senate.seats[id.0 as usize] = moo3_sim::senate::seat::MEMBER;
        let e = empire(&mut s, id);
        e.treasury = 100_000;
        e.budget_shares = [0; 4];
        e.budget_items = [0; 4];
    }
    (s, ids)
}

fn empire(s: &mut GameState, id: EmpireId) -> &mut Empire {
    s.empires.iter_mut().find(|e| e.id == id).unwrap()
}

/// `from` pays `to` this much a turn from now on.
fn pays(s: &mut GameState, from: EmpireId, to: EmpireId, amount: i64) {
    let mut m = Message::new(d::PAY_TRIBUTE, from, to, 3, true);
    m.status = status::DONE;
    m.tribute = amount;
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    r.pronouncements.push(m);
    r.side_mut(from).unwrap().flags |= d::PAYS_TRIBUTE;
    r.side_mut(to).unwrap().flags |= d::GETS_TRIBUTE;
}

fn treasury(s: &GameState, id: EmpireId) -> i64 {
    s.empire(id).unwrap().treasury
}

/// How much more each has than in the twin.
fn moved(s: &GameState, twin: &GameState, ids: [EmpireId; 3]) -> [i64; 3] {
    ids.map(|id| treasury(s, id) - treasury(twin, id))
}

/// What the forecasts count more than in the twin: costs, then income.
fn forecast(s: &GameState, twin: &GameState, id: EmpireId) -> (i64, i64) {
    let (a, b) = (s.cash_flow(id), twin.cash_flow(id));
    (a.0 - b.0, a.1 - b.1)
}

fn order(from: EmpireId, s: &GameState, c: Command) -> CommandBuffer {
    let mut b = CommandBuffer::new(Issuer::Empire(from), s.turn);
    b.push(c);
    b
}

/// Six turns with a tribute of 40 from the first to the second by the rules of
/// `past`: what the payer paid each turn, and after each the totals of the payer and
/// the receiver. Nobody gets the money.
fn six_turns(past: PastRules) -> (Vec<i64>, Vec<[i64; 2]>) {
    let (mut s, ids) = game(Edition::Original);
    let mut twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    let (mut paid, mut totals) = (Vec::new(), Vec::new());
    for turn in 0..6 {
        if turn == 4 {
            // The receiver lets the payer off.
            let r = s.diplomacy.relation_mut(ids[0], ids[1]).unwrap();
            r.pronouncements.clear();
        }
        let before = moved(&s, &twin, ids);
        s.advance_by(&[], past);
        twin.advance_by(&[], past);
        let after = moved(&s, &twin, ids);
        paid.push(before[0] - after[0]);
        assert_eq!(after[1..], [0, 0]);
        let of = |id| s.empire(id).unwrap();
        let (payer, taker) = (of(ids[0]), of(ids[1]));
        assert_eq!((payer.tribute_received, taker.tribute_paid), (0, 0));
        totals.push([payer.tribute_paid, taker.tribute_received]);
    }
    (paid, totals)
}

/// The original's: the same amount each turn, from the turn after it is agreed to
/// the turn after it ends, and nobody gets it.
#[test]
fn in_the_original_the_payer_pays_the_same_every_turn() {
    let (paid, totals) = six_turns(PastRules::default());
    assert_eq!(totals, [[40; 2], [40; 2], [40; 2], [40; 2], [0; 2], [0; 2]]);
    assert_eq!(paid, [0, 40, 40, 40, 40, 0]);
}

/// The rules of the build before the two figures were cleared each turn.
fn before_cleared() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.tribute_never_cleared).unwrap()
}

/// By the rules before protocol 162 it adds up, and is paid on when it has ended.
#[test]
fn by_the_rule_before_the_payer_pays_more_every_turn() {
    let (paid, totals) = six_turns(before_cleared());
    assert_eq!(totals, [40, 80, 120, 160, 160, 160].map(|t| [t; 2]));
    assert_eq!(paid, [0, 40, 80, 120, 160, 160]);
}

/// 1.3 never reads the original's two figures: its turns come out the same by
/// both rules, whatever stands in them.
#[test]
fn in_1_3_the_clearing_changes_nothing() {
    let (mut s, ids) = game(Edition::V1_3);
    pays(&mut s, ids[0], ids[1], 40);
    empire(&mut s, ids[0]).tribute_paid = 7;
    let mut old = s.clone();
    // How it counts the powers is another rule.
    let before = PastRules {
        counts_repeat: false,
        ..before_cleared()
    };
    for _ in 0..4 {
        let today = s.advance(&[]).hash.full;
        assert_eq!(today, old.advance_by(&[], before).hash.full);
        assert_eq!(s.empire(ids[0]).unwrap().tribute_paid, 7);
    }
}

/// Games of 1.3 begun while its tribute went by the original's two figures do
/// read them: what a load leaves out of the rules it tries must keep that.
#[test]
fn in_1_3_the_clearing_counts_by_the_rules_of_before_its_own() {
    let all = moo3_sim::PastRules::ALL;
    let before = *all.iter().find(|p| p.tribute_adds_up).unwrap();
    let asked = before.in_a_turn(Edition::V1_3);
    assert!(asked.tribute_never_cleared);
    assert!(
        !before_cleared()
            .in_a_turn(Edition::V1_3)
            .tribute_never_cleared
    );
    let (mut s, ids) = game(Edition::V1_3);
    pays(&mut s, ids[0], ids[1], 40);
    let mut other = s.clone();
    for turn in 1..=4 {
        s.advance_by(&[], before);
        other.advance_by(&[], asked);
        assert_eq!(s.empire(ids[0]).unwrap().tribute_paid, 40 * turn);
        assert_eq!(s, other);
    }
}

/// 1.3: each turn the same amount goes from the one to the other, and is what
/// the forecasts said before it.
#[test]
fn in_1_3_the_amount_goes_from_payer_to_receiver_each_turn() {
    let (mut s, ids) = game(Edition::V1_3);
    let mut twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    for turn in 1..=5 {
        assert_eq!(forecast(&s, &twin, ids[0]), (40, 0), "turn {turn}");
        assert_eq!(forecast(&s, &twin, ids[1]), (0, 40), "turn {turn}");
        let left = |s: &GameState| s.budget_available(ids[0]).unwrap() - treasury(s, ids[0]);
        assert_eq!(left(&twin) - left(&s), 40);
        s.advance(&[]);
        twin.advance(&[]);
        assert_eq!(moved(&s, &twin, ids), [-40 * turn, 40 * turn, 0]);
    }
}

/// Several at once add up, both ways between two empires too.
#[test]
fn several_tributes_add_up() {
    let (mut s, ids) = game(Edition::V1_3);
    let mut twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    pays(&mut s, ids[0], ids[1], 5);
    pays(&mut s, ids[0], ids[2], 7);
    pays(&mut s, ids[1], ids[0], 11);
    pays(&mut s, ids[2], ids[1], 100);
    assert_eq!(forecast(&s, &twin, ids[0]), (52, 11));
    assert_eq!(forecast(&s, &twin, ids[1]), (11, 145));
    for turn in 1..=3 {
        s.advance(&[]);
        twin.advance(&[]);
        assert_eq!(moved(&s, &twin, ids), [-41 * turn, 134 * turn, -93 * turn]);
    }
}

/// In debt it is paid all the same.
#[test]
fn a_payer_in_debt_pays_in_full() {
    let (mut s, ids) = game(Edition::V1_3);
    empire(&mut s, ids[0]).treasury = -50;
    let mut twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    s.advance(&[]);
    twin.advance(&[]);
    assert_eq!(moved(&s, &twin, ids), [-40, 40, 0]);
}

/// Neither treasury moves when one of the two is gone, this turn or before.
#[test]
fn the_dead_neither_pay_nor_are_paid() {
    for gone in [0, 1] {
        for before in [false, true] {
            let (mut s, ids) = game(Edition::V1_3);
            let mut twin = s.clone();
            pays(&mut s, ids[0], ids[1], 40);
            let mut orders = Vec::new();
            if before {
                for s in [&mut s, &mut twin] {
                    empire(s, ids[gone]).alive = false;
                }
                let other = ids[1 - gone];
                assert_eq!(forecast(&s, &twin, other), (0, 0));
            } else {
                orders.push(order(ids[gone], &s, Command::Resign));
            }
            s.advance(&orders);
            twin.advance(&orders);
            s.advance(&[]);
            twin.advance(&[]);
            assert_eq!(moved(&s, &twin, ids), [0; 3], "{gone} gone, {before}");
        }
    }
}

/// One ended is paid as the ledger showed it on that turn, and then no more.
#[test]
fn an_ended_tribute_stops() {
    for (by, kind) in [(0, d::END_TRIBUTE), (1, d::END_THEIR_TRIBUTE)] {
        let (mut s, ids) = game(Edition::V1_3);
        let mut twin = s.clone();
        pays(&mut s, ids[0], ids[1], 40);
        let end = Command::SendMessage {
            to: ids[1 - by],
            kind,
            emphasis: 3,
            justified: false,
        };
        let report = s.advance(&[order(ids[by], &s, end)]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        twin.advance(&[]);
        assert_eq!(moved(&s, &twin, ids), [-40, 40, 0]);
        assert_eq!(s.cash_flow(ids[0]).0, twin.cash_flow(ids[0]).0);
        s.advance(&[]);
        twin.advance(&[]);
        assert_eq!(moved(&s, &twin, ids), [-40, 40, 0]);
    }
}

/// War ends it, and it does not come back with peace.
#[test]
fn war_ends_a_tribute() {
    let (mut s, ids) = game(Edition::V1_3);
    pays(&mut s, ids[0], ids[1], 40);
    let war = Command::SendMessage {
        to: ids[1],
        kind: d::DECLARE_WAR,
        emphasis: 3,
        justified: false,
    };
    let report = s.advance(&[order(ids[0], &s, war)]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let r = s.diplomacy.relation(ids[0], ids[1]).unwrap();
    assert_eq!(r.stance, d::Stance::War);
    assert!(r.pronouncements.iter().all(|m| m.kind != d::PAY_TRIBUTE));
    let owed = s.diplomacy.relations.iter().flat_map(|r| &r.sides);
    assert!(owed.into_iter().all(|x| x.flags & 0xc == 0));
}

/// The finance adviser plans with this turn's tribute and orders none.
#[test]
fn the_adviser_counts_this_turns_tribute() {
    use moo3_sim::finance_ai::{input, orders, TRIBUTE};
    let (mut s, ids) = game(Edition::V1_3);
    s.advance(&[]);
    let twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    for computer in [false, true] {
        let of = |s: &GameState, id| input(s, id, computer, &[]).unwrap();
        let (payer, before) = (of(&s, ids[0]), of(&twin, ids[0]));
        assert_eq!((payer.fixed[TRIBUTE], payer.items[TRIBUTE]), (40, 40));
        let (taker, was) = (of(&s, ids[1]), of(&twin, ids[1]));
        assert_eq!((taker.fixed[TRIBUTE], taker.items[TRIBUTE]), (0, 0));
        // Neither side of the net goes below 0.
        assert!(before.net - payer.net <= 40 && payer.net <= before.net);
        assert!(taker.net - was.net <= 40 && taker.net > was.net);
        let mut rng = moo3_core::GameRng::new(1);
        let sent = orders(&s, ids[0], computer, &[], &mut rng);
        assert!(!sent.is_empty());
        let item = |c: &Command| matches!(c, Command::TributeBudget { .. });
        assert!(!sent.iter().any(item), "{sent:?}");
    }
}

/// Out of contact nothing is paid; the tribute goes on when they meet again.
#[test]
fn a_tribute_rests_while_contact_is_lost() {
    let (mut s, ids) = game(Edition::V1_3);
    let mut twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    let mut all = Vec::new();
    for met in [0, 0, 1, 1] {
        for s in [&mut s, &mut twin] {
            s.diplomacy.relation_mut(ids[0], ids[1]).unwrap().contact = met;
        }
        s.advance(&[]);
        twin.advance(&[]);
        let [a, b, _] = moved(&s, &twin, ids);
        assert_eq!(a, -b);
        all.push(b);
    }
    assert_eq!(all, [0, 0, 40, 80]);
}

/// The order that sets item 7 in the original moves nothing.
#[test]
fn nobody_sets_what_is_paid() {
    let (mut s, ids) = game(Edition::V1_3);
    let mut twin = s.clone();
    pays(&mut s, ids[0], ids[1], 40);
    let less = Command::TributeBudget { amount: 1 };
    s.advance(&[order(ids[0], &s, less)]);
    twin.advance(&[]);
    assert_eq!(moved(&s, &twin, ids), [-40, 40, 0]);
}

/// An accepted surrender's tribute is paid while its peace lasts.
#[test]
fn a_surrenders_tribute_is_paid_while_the_peace_lasts() {
    let (mut s, ids) = game(Edition::V1_3);
    let mut twin = s.clone();
    for (s, amount) in [(&mut s, 30), (&mut twin, 0)] {
        let mut m = Message::new(d::UNCONDITIONAL_SURRENDER, ids[0], ids[1], 3, false);
        m.status = status::ACCEPTED;
        m.tribute = amount;
        let r = s.diplomacy.relation_mut(ids[0], ids[1]).unwrap();
        r.stance = d::Stance::EnforcedPeace;
        r.peace = Some(m);
        r.peace_turns = 3;
    }
    let mut all = Vec::new();
    for _ in 0..5 {
        s.advance(&[]);
        twin.advance(&[]);
        let [a, b, _] = moved(&s, &twin, ids);
        assert_eq!(a, -b);
        all.push(b);
    }
    assert_eq!(all, [30, 60, 90, 90, 90]);
}

/// A tribute in a deal, offered by who pays it or demanded by who gets it: in
/// 1.3 both pay what it was weighed at, in the original a demanded one pays two
/// thirds.
#[test]
fn a_deal_pays_what_it_was_weighed_at() {
    for edition in Edition::ALL {
        for demanded in [false, true] {
            let (mut s, ids) = game(edition);
            let mut twin = s.clone();
            let (kind, from, to) = match demanded {
                false => (d::GIFT, ids[0], ids[1]),
                true => (d::DEMAND, ids[1], ids[0]),
            };
            let tribute = Item {
                goods: Goods::Promise {
                    kind: d::PAY_TRIBUTE,
                    against: None,
                },
                // To the sender, then to who reads it: 18 times to the giver.
                worth: if demanded {
                    [12 * 30, 18 * 30]
                } else {
                    [18 * 30, 12 * 30]
                },
            };
            let mut m = Message::new(kind, from, to, 3, false);
            m.status = status::ACCEPTED;
            m.items[usize::from(demanded)].push(tribute);
            let r = s.diplomacy.relation_mut(from, to).unwrap();
            r.side_mut(to).unwrap().read.push(m);
            // Settled this turn, paid from the next.
            s.advance(&[]);
            twin.advance(&[]);
            assert_eq!(moved(&s, &twin, ids), [0; 3]);
            let amount = match (edition.is_original(), demanded) {
                (true, true) => 20,
                _ => 30,
            };
            let r = s.diplomacy.relation(ids[0], ids[1]).unwrap();
            let kept: Vec<_> = r.pronouncements.iter().map(|m| m.tribute).collect();
            assert_eq!(kept, [amount], "{edition:?}, demanded: {demanded}");
            s.advance(&[]);
            twin.advance(&[]);
            let got = if edition.is_original() { 0 } else { amount };
            assert_eq!(moved(&s, &twin, ids), [-amount, got, 0]);
        }
    }
}
