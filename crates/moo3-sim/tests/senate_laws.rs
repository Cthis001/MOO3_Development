//! What the Orion Senate's laws do in a game of version 1.3, and that they do
//! nothing in one of the original's (plan row 10.2), on moo3-data's made-up
//! rules with each law's entries.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed};
use moo3_data::rules::diplomacy::modifiers;
use moo3_data::rules::senate::LawRules;
use moo3_data::rules::RuleSet;
use moo3_sim::fleet::{Design, HullKind};
use moo3_sim::modifiers::{Combine, Tag};
use moo3_sim::senate::{seat, Bill, BillId};
use moo3_sim::{
    Controller, Edition, EmpireSetup, FleetRules, GalaxyConfig, GameState, PastRules, RaceRules,
};
use std::sync::Arc;

/// What each law's row does, by row.
const LAWS: [&str; 25] = [
    "MeansWar += -1",
    "mPopGrow *= 0.8",
    "SPortEff *= 1.10",
    "HFofGovt += 30",
    "MineRare *= 1.3, ReseaCap *= 0.75",
    "ManufCap *= 0.99, MdUnrest *= 0.95",
    "PolprPop *= 0.85, ScrapVal *= 1.15, mMaintAU *= 1.02",
    "BioHaEff += 1, BioHRare *=1.05, gTaxColl *= 0.98",
    "MineEff += 1, MineRare *=1.05, gTaxColl *= 0.98",
    "ManufEff += 2, PolluCln *= 1.15, MdUnrest += -3",
    "TFormCst *= 1.2",
    "RecEff += 2, FltMaint *= 1.1",
    "ReseaEff += 1, gTaxColl *= 0.98",
    "OpprCost *= 0.9, TechOver+=5,TechPosO+=-5",
    "DiploPts += 10",
    "FltMaint *= 0.8, OpprCost *= 1.2",
    "mAddGold += -500",
    "SpRepel += 2, SpyCost *= 1.2",
    "OpprCost *= 1.15, SpInsert += 2",
    "UnresNBC *= 1.5",
    "UnresNBC *= 1.5",
    "UnresNBC *= 1.5",
    "OffSensr *= 1.5",
    "gTaxColl *= 0.95, MdUnrest += -10, DiploPts += 1",
    "HFofGovt *= 0.95, ManufEff *= 0.98, SPortEff *= 1.05",
];
const PEACE: u16 = 0;
const AUDIT: u16 = 3;
const HOURS: u16 = 9;
const SUMMIT: u16 = 14;
const DEFENSE: u16 = 15;
const REPARATIONS: u16 = 16;
const INSPECTIONS: u16 = 18;
const TRACKING: u16 = 22;
const RELIEF: u16 = 23;

/// Three people's empires, all but the third in the Senate, where nothing
/// comes up by itself, a turn in, when its members have met.
fn game(edition: Edition) -> GameState {
    seeded(edition, 7)
}

fn seeded(edition: Edition, seed: u64) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    Arc::make_mut(&mut races).senate.laws = LAWS
        .iter()
        .enumerate()
        .map(|(i, m)| LawRules {
            id: format!("SenLaw{:02}", i + 1),
            duration: 5,
            modifiers: modifiers(m),
            ..Default::default()
        })
        .collect();
    let mut fleet = FleetRules::new(&g, &Default::default());
    fleet.maintenance = [Fixed::from_ratio(1, 100).unwrap(); 10];
    for row in &mut fleet.start {
        row.design = Some(Design {
            data: None,
            name: "Scout".into(),
            kind: HullKind::Star,
            mission: 1,
            warp_speed: Fixed::from_int(40),
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::from_int(50),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        });
    }
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(fleet)),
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
    let mut s = GameState::with_empires(seed, &config, &setups);
    s.senate.seats = [seat::OUT; 32];
    s.senate.seats[0] = seat::ORION;
    s.senate.seats[1] = seat::MEMBER;
    s.senate.seats[2] = seat::MEMBER;
    s.senate.next_law = 1000;
    s.senate.term = 1000;
    s.advance(&[]);
    for e in &mut s.empires {
        e.treasury = 10_000;
    }
    s
}

fn pass(s: &mut GameState, law: u16, turns: i64) {
    let mut b = Bill::new(BillId::Law(law), None, None);
    b.turns = turns;
    s.senate.laws.push(b);
}

/// The game with `law` in force for five turns and without it, both a turn
/// later.
fn both(edition: Edition, law: u16) -> [GameState; 2] {
    let without = game(edition);
    let mut with = without.clone();
    pass(&mut with, law, 5);
    [with, without].map(|mut s| {
        s.advance(&[]);
        s
    })
}

const ME: EmpireId = EmpireId(1);
const ALLY: EmpireId = EmpireId(2);
const OUTSIDER: EmpireId = EmpireId(3);

fn relation(s: &GameState, a: EmpireId, b: EmpireId) -> i32 {
    s.diplomacy.relation(a, b).unwrap().relation
}

fn mul(s: &GameState, e: EmpireId, tag: &str) -> Fixed {
    s.empire_modifiers(e).mul(Tag::new(tag))
}

fn add(s: &GameState, e: EmpireId, tag: &str) -> Fixed {
    s.empire_modifiers(e).add(Tag::new(tag))
}

/// In a game of the original's every part of the state but the Senate's own
/// comes out as without the law, dice too.
#[test]
fn in_the_original_no_law_does_anything() {
    for law in 0..LAWS.len() as u16 {
        let mut games = both(Edition::Original, law);
        for _ in 0..2 {
            let [a, b] = games.each_ref().map(|s| s.state_hash().parts);
            let other = a.iter().zip(&b).filter(|(a, b)| a != b);
            let other: Vec<_> = other.map(|(a, _)| a.0).collect();
            assert_eq!(other, ["senate"], "law {law}");
            for s in &mut games {
                s.advance(&[]);
            }
        }
        let [a, b] = games;
        assert_eq!(a.empires, b.empires, "law {law}");
    }
}

/// What a law puts on a member's list, and only on a member's.
#[test]
fn a_law_reaches_every_seat_and_nobody_else() {
    use Combine::{Add, Mul};
    let d = |t: &str| Fixed::parse_decimal(t).unwrap();
    for (law, tag, op, value) in [
        (1, "mPopGrow", Mul, "0.8"),
        (AUDIT, "HFofGovt", Add, "30"),
        (4, "ReseaCap", Mul, "0.75"),
        (5, "MdUnrest", Mul, "0.95"),
        (6, "ScrapVal", Mul, "1.15"),
        (7, "BioHaEff", Add, "1"),
        (8, "gTaxColl", Mul, "0.98"),
        (HOURS, "MdUnrest", Add, "-3"),
        (10, "TFormCst", Mul, "1.2"),
        (11, "RecEff", Add, "2"),
        (12, "ReseaEff", Add, "1"),
        (13, "TechOver", Add, "5"),
        (13, "TechPosO", Add, "-5"),
        (17, "SpyCost", Mul, "1.2"),
        (17, "SpRepel", Add, "2"),
        (RELIEF, "gTaxColl", Mul, "0.95"),
        (24, "HFofGovt", Mul, "0.95"),
    ] {
        let [with, without] = both(Edition::V1_3, law);
        // The made-up rules have no race for the New Orions to add it to.
        let orions = |s: &GameState| s.empires[0].event_effects.len();
        assert!(orions(&with) > orions(&without), "law {law}");
        for e in [ME, ALLY] {
            // Each product is cut, so their order shows in the last bits.
            let close = |a: Fixed, b: Fixed| (a.raw() - b.raw()).abs() <= 16;
            let ok = match op {
                Add => add(&with, e, tag) == add(&without, e, tag) + d(value),
                _ => close(mul(&with, e, tag), mul(&without, e, tag) * d(value)),
            };
            let now = [&with, &without].map(|s| (add(s, e, tag), mul(s, e, tag)));
            assert!(ok, "law {law} {tag} of {e:?}: {now:?}");
        }
        let out = |s: &GameState| s.empire(OUTSIDER).unwrap().event_effects.clone();
        assert_eq!(out(&with), out(&without), "law {law}");
    }
}

/// An observer is bound as a member is; the empire a law is aimed at is not.
#[test]
fn observers_are_bound_and_the_target_is_not() {
    let foot = |s: &GameState, e| add(s, e, "HFofGovt");
    let mut s = game(Edition::V1_3);
    s.senate.seats[2] = seat::OBSERVER;
    pass(&mut s, AUDIT, 5);
    s.senate.laws[0].target = Some(ME);
    s.advance(&[]);
    let [_, without] = both(Edition::V1_3, AUDIT);
    assert_eq!(foot(&s, ME), foot(&without, ME));
    assert_eq!(
        foot(&s, ALLY),
        foot(&without, ALLY) + Fixed::from_int(30),
        "the observer"
    );
}

/// A law acts as many turns as it lasts, from the turn after it passes.
#[test]
fn a_law_acts_as_long_as_it_lasts() {
    let mut s = game(Edition::V1_3);
    let foot = |s: &GameState| add(s, ME, "HFofGovt");
    let before = foot(&s);
    pass(&mut s, AUDIT, 2);
    for more in [30, 30, 0, 0] {
        s.advance(&[]);
        assert_eq!(foot(&s), before + Fixed::from_int(more));
    }
}

/// Who ignores a law is spared it, and the other members resent it.
#[test]
fn ignoring_a_law_spares_its_effects_and_is_resented() {
    for edition in Edition::ALL {
        let mut s = game(edition);
        let before = add(&s, ME, "HFofGovt");
        pass(&mut s, AUDIT, 5);
        s.senate.ignore(ME, AUDIT, true);
        let other = s.clone();
        s.advance(&[]);
        assert_eq!(add(&s, ME, "HFofGovt"), before);
        let anger = |s: &GameState, who, at| {
            let r = s.diplomacy.relation(who, at).unwrap();
            r.sides[usize::from(r.empires.1 == who)].casus_belli
        };
        assert!(anger(&s, ALLY, ME) < 0);
        assert_eq!(anger(&s, ME, ALLY), 0);
        // It thinks better of it.
        let mut s = other;
        s.senate.ignore(ME, AUDIT, false);
        s.advance(&[]);
        let gained = add(&s, ME, "HFofGovt") - before;
        let want = if edition.is_original() { 0 } else { 30 };
        assert_eq!(gained, Fixed::from_int(want));
        assert_eq!(anger(&s, ALLY, ME), 0);
    }
}

/// The summit gives every two members ten points at once, the relief fund one
/// a turn, however they stand.
#[test]
fn members_who_heed_it_come_closer() {
    for (law, points) in [(SUMMIT, 10), (RELIEF, 1)] {
        for start in [-90, 0, 100] {
            let gain = |ignored: bool| {
                let run = |on: bool| {
                    let mut s = game(Edition::V1_3);
                    for r in &mut s.diplomacy.relations {
                        r.relation = start;
                    }
                    if on {
                        pass(&mut s, law, 1);
                    }
                    s.senate.ignore(ME, law, ignored);
                    s.advance(&[]);
                    s
                };
                let (on, off) = (run(true), run(false));
                [(ME, ALLY), (EmpireId(0), ALLY)]
                    .map(|(a, b)| relation(&on, a, b) - relation(&off, a, b))
            };
            assert_eq!(gain(false), [points, points], "law {law} at {start}");
            assert_eq!(gain(true), [0, points], "law {law} at {start}, ignored");
        }
    }
}

/// The peace accord takes one off each member's "this means war" count.
#[test]
fn the_peace_accord_calms_the_members() {
    let mut s = game(Edition::V1_3);
    for r in &mut s.diplomacy.relations {
        r.sides[0].means_war = 3;
        r.sides[1].means_war = 0;
    }
    pass(&mut s, PEACE, 5);
    let limits = |s: &GameState| {
        let r = s.diplomacy.relation(ME, ALLY).unwrap();
        [r.sides[0].war_limit, r.sides[1].war_limit]
    };
    let mut without = s.clone();
    without.senate.laws.clear();
    s.advance(&[]);
    without.advance(&[]);
    let r = s.diplomacy.relation(ME, ALLY).unwrap();
    assert_eq!(r.sides.each_ref().map(|s| s.means_war), [2, 0]);
    assert_eq!(limits(&s), limits(&without), "war is no nearer");
    let r = without.diplomacy.relation(ME, ALLY).unwrap();
    assert_eq!(r.sides[0].means_war, 3);
}

#[test]
fn reparations_are_paid_once() {
    let mut s = game(Edition::V1_3);
    let mut without = s.clone();
    pass(&mut s, REPARATIONS, 1);
    let less = |a: &GameState, b: &GameState| {
        [ME, ALLY, OUTSIDER].map(|e| b.empire(e).unwrap().treasury - a.empire(e).unwrap().treasury)
    };
    s.advance(&[]);
    without.advance(&[]);
    assert_eq!(less(&s, &without), [500, 500, 0]);
    // What is spent goes by the treasury, so later turns bring them together.
    for _ in 0..2 {
        s.advance(&[]);
        without.advance(&[]);
        assert!(less(&s, &without).into_iter().all(|l| l <= 500));
    }
}

/// The ships an empire pays for cost a fifth less; its troops as before.
#[test]
fn the_defense_bill_makes_fleets_cheaper() {
    for edition in Edition::ALL {
        let [with, without] = both(edition, DEFENSE);
        let ships = |s: &GameState, e| s.unit_upkeep(e) - s.ground_upkeep(e);
        let dear = |s: &GameState| {
            let mut s = s.clone();
            for d in &mut s.empires[1].designs {
                d.cost = Fixed::from_int(100_000);
            }
            (ships(&s, ME), s.ground_upkeep(ME))
        };
        let ((a, at), (b, bt)) = (dear(&with), dear(&without));
        assert!(b > 100, "{b}");
        let want = if edition.is_original() { b } else { b * 4 / 5 };
        assert!((a - want).abs() <= 1, "{a} of {b}");
        assert_eq!(at, bt);
    }
}

/// Inspections let other empires' spies in, and do not help the member's own.
#[test]
fn inspections_weaken_the_members_own_defence() {
    let [with, without] = both(Edition::V1_3, INSPECTIONS);
    assert_eq!(
        add(&with, ME, "SpRepel"),
        add(&without, ME, "SpRepel") - Fixed::from_int(2)
    );
    assert_eq!(add(&with, ME, "SpInsert"), add(&without, ME, "SpInsert"));
}

/// Cleaning up costs 15% more, rather than less.
#[test]
fn standard_hours_make_cleaning_dearer() {
    let [with, without] = both(Edition::V1_3, HOURS);
    let of = |s: &GameState| {
        let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
        let mut mine = planets.filter(|p| p.owner == Some(ME));
        let p = mine.next().unwrap().budget.pollution;
        (p.price, p.cleaning)
    };
    let ((a, clean), (b, before)) = (of(&with), of(&without));
    assert_eq!(clean, before);
    assert_eq!(a, b * Fixed::parse_decimal("1.15").unwrap());
}

#[test]
fn tracked_lanes_are_seen_farther() {
    for edition in Edition::ALL {
        let [with, without] = both(edition, TRACKING);
        let of = |s: &GameState| {
            let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
            let mut mine = planets.filter(|p| p.owner == Some(ME));
            moo3_sim::sight::range(s, ME, mine.next().unwrap())
        };
        let want = match edition.is_original() {
            true => of(&without),
            false => of(&without) * Fixed::from_ratio(3, 2).unwrap(),
        };
        assert_eq!(of(&with), want);
    }
}

/// Who uses a banned weapon in a ground battle has half as much again of five
/// unrest that turn, and the one it fights has not. The computer picks nuclear
/// weapons one time in ten.
#[test]
fn a_banned_weapon_brings_its_user_unrest() {
    use moo3_sim::staging::{stage_landing, Site};
    let unrest = |s: &GameState, e: EmpireId| {
        let list = s.empire(e).unwrap().event_effects.clone();
        moo3_sim::modifiers::Modifiers(list).add(Tag::new("MdUnrest"))
    };
    let (mut used, mut spared) = (0, 0);
    for seed in 0..24 {
        let mut begun = seeded(Edition::V1_3, seed);
        if stage_landing(&mut begun, ME, Site::Capital).is_err() {
            continue;
        }
        for row in [19, 20, 21] {
            pass(&mut begun, row, 5);
        }
        for ignored in [false, true] {
            let mut s = begun.clone();
            for e in [ME, ALLY] {
                s.senate.ignore(e, 19, ignored);
            }
            let report = s.advance(&[]);
            for (e, special) in report.ground.iter().flat_map(|g| {
                let sides = g.empires.into_iter().zip(g.special);
                sides.filter(|(e, _)| [ME, ALLY].contains(e))
            }) {
                let banned = special[0] && !ignored;
                let want = if banned {
                    Fixed::from_ratio(15, 2)
                } else {
                    Some(Fixed::ZERO)
                };
                assert_eq!(Some(unrest(&s, e)), want, "seed {seed}, {e:?}");
                used += u32::from(banned);
                spared += u32::from(!banned);
            }
            // It is over with the turn.
            s.advance(&[]);
            assert!(s.empire(OUTSIDER).unwrap().event_effects.is_empty());
        }
    }
    assert!(used > 0 && spared > 0, "{used} used, {spared} not");
}

/// A 1.3 game stored with laws in force goes on as if it never stopped, and
/// one begun before laws had effects plays its old turns without them.
#[test]
fn a_game_with_laws_is_stored_and_replayed() {
    let first = game(Edition::V1_3);
    let mut s = first.clone();
    for law in 0..LAWS.len() as u16 {
        pass(&mut s, law, 4);
    }
    s.senate.ignore(ALLY, AUDIT, true);
    let begun = s.clone();
    for _ in 0..6 {
        s.advance(&[]);
        let bytes = s.to_snapshot().unwrap();
        let mut back = GameState::from_snapshot(&bytes, &first).unwrap();
        assert_eq!(back, s);
        let mut on = s.clone();
        on.advance(&[]);
        back.advance(&[]);
        assert_eq!(back, on);
    }
    let mut all = PastRules::ALL.into_iter();
    let old = all.find(|p| p.laws_do_nothing).unwrap();
    let mut before = begun.clone();
    before.advance_by(&[], old);
    let mut today = begun;
    today.advance(&[]);
    assert_eq!(add(&before, ME, "TechOver"), add(&first, ME, "TechOver"));
    assert_ne!(add(&today, ME, "TechOver"), add(&first, ME, "TechOver"));
}
