//! The radio report of version 1.3 over the original's own sheets and words
//! (plan row 10.23): many made battles, and no line that is missing, has no
//! words or goes against what happened.

#![allow(clippy::unwrap_used)]

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, StarId};
use moo3_data::rules::ground::{ATTACK_PLANS, PLANS};
use moo3_data::rules::radio::{load, words, RadioTables, ERROR};
use moo3_sim::ground::{unit, Army, GroundRecord, Tally, CONQUERED, REPULSED};
use moo3_sim::radio::report_v13;

/// A battle made up by `dice`.
fn made(dice: &mut GameRng) -> GroundRecord {
    let mut roll = |to: i64| usize::try_from(dice.range_i64(0, to)).unwrap();
    let mut tally = || {
        let fired = roll(200);
        let missed = roll(fired as i64 + 1);
        (fired, missed, roll((fired - missed) as i64 + 1))
    };
    // What missed or was stopped is on the record of the side shot at.
    let (by_a, by_d) = (tally(), tally());
    let of = |own: (usize, usize, usize), at: (usize, usize, usize)| Tally {
        fired: own.0 as u32,
        missed: at.1 as u32,
        stopped: at.2 as u32,
        wounded: 0,
        killed: 0,
    };
    let tallies = [of(by_a, by_d), of(by_d, by_a)];
    let mut army = || {
        let mut a = Army::default();
        for kind in &mut a.kinds {
            let n = roll(6).saturating_sub(2);
            *kind = (n, (n * (1 + roll(9))) as i64);
        }
        a.units = a.kinds.iter().map(|k| k.0).sum();
        a.strength = a.kinds.iter().map(|k| k.1).sum::<i64>() / (1 + roll(4) as i64);
        a
    };
    let before = [army(), army()];
    let result = [CONQUERED, REPULSED, 0, 1, 2, -1, -3][roll(7)];
    GroundRecord {
        star: StarId(1),
        orbit: 1,
        empires: [EmpireId(1), EmpireId(2)],
        plans: [
            roll(ATTACK_PLANS as i64),
            ATTACK_PLANS + roll((PLANS.len() - ATTACK_PLANS) as i64),
        ],
        result,
        tallies,
        strength: [roll(90) as i64, roll(90) as i64],
        forces: Vec::new(),
        holders: Vec::new(),
        turns: 0,
        before,
        after: Default::default(),
        ordered: [false; 2],
        person: true,
        rating: [roll(8) as i64, roll(8) as i64],
        battleground: [roll(6) as i64, roll(6) as i64],
        region: 0,
        terrain: 10,
        field: 7,
        attacker_first: true,
        special: Default::default(),
        species: [roll(15), roll(15)],
        value: 0,
        rng: GameRng::new(roll(1 << 30) as u64),
    }
}

/// Whether the event line `tag` is true for side `me`.
fn event_holds(b: &GroundRecord, me: usize, tag: &str) -> bool {
    // "RSE", two letters for the event, L for the listener or O.
    let about = match &tag[5..6] {
        "L" => me,
        _ => 1 - me,
    };
    let foe = 1 - about;
    let [own, other] = [about, foe].map(|i| b.before[i].strength);
    let hit = b.tallies[about].fired - b.tallies[foe].missed;
    match &tag[3..5] {
        "CH" => b.tallies[foe].missed * 100 > b.tallies[about].fired * 95,
        "CD" => b.tallies[foe].stopped * 100 > hit * 95,
        "GO" => other >= 3 * own && other > 0,
        "ON" => other >= 2 * own && other < 3 * own,
        "HE" => b.rating[about] >= 6 && b.rating[foe] < 6,
        "BG" => b.battleground[about] < 2 && b.battleground[foe] > 1,
        _ => false,
    }
}

fn is_event(tag: &str) -> bool {
    tag.len() == 8 && ["CH", "CD", "GO", "ON", "HE", "BG"].contains(&&tag[3..5])
}

/// The sheet's name for a plan, by the letters its tags have.
fn plan_letters(plan: usize) -> &'static str {
    match PLANS[plan].split_once('_').unwrap().1 {
        "MAS" => "MA",
        "HAR" => "HA",
        "MAN" => "MN",
        "FE" => "FN",
        "RUS" => "RS",
        "SUP" => "SU",
        "DIV" => "DV",
        "FOR" => "FR",
        "RET" => "RT",
        other => other,
    }
}

#[test]
fn the_reports_of_1_3_are_true_over_the_real_sheets() {
    let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let tables: RadioTables = load(&install.rules().unwrap());
    let strings = install.strings("English").unwrap();
    const UNITS: [&str; unit::COUNT] = [
        "INF", "MAR", "MOB", "ARM", "BAR", "", "PSY", "COM", "HAC", "CMC", "MAG",
    ];
    let mut dice = GameRng::new(1023);
    let mut told = std::collections::BTreeSet::new();
    for _ in 0..20_000 {
        let b = made(&mut dice);
        for me in [0, 1] {
            let attacker = me == 0;
            let mine = if attacker { b.result } else { -b.result };
            let lost = mine < 0 || mine == 0 && attacker;
            let report = report_v13(&b, attacker, &tables);
            let (mut plans, mut units) = (0, 0);
            for tag in &report {
                assert!(!tag.is_empty() && tag != ERROR, "{report:?}");
                if tag == "BLANK" {
                    continue;
                }
                let said = strings.get(words(tag));
                assert!(said.is_some_and(|w| !w.trim().is_empty()), "{tag}");
                let tag = tag.to_ascii_uppercase();
                told.insert(tag.clone());
                if is_event(&tag) {
                    assert!(event_holds(&b, me, &tag), "{tag} {b:?}");
                } else if let Some(plan) = tag.strip_prefix("RST") {
                    plans += 1;
                    assert_eq!(&plan[..2], plan_letters(b.plans[me]), "{tag}");
                    assert_eq!(&plan[2..3], if lost { "L" } else { "W" }, "{tag}");
                } else if tag.starts_with("RSU") || tag.starts_with("ESU") {
                    units += 1;
                    let kind = UNITS.iter().position(|u| *u == &tag[3..6]).unwrap();
                    let of = b.before[me].kinds;
                    let most = (0..unit::COUNT).filter(|&k| k != unit::MILITIA);
                    assert_eq!(Some(of[kind].0), most.map(|k| of[k].0).max(), "{tag}");
                    assert!(of[kind].0 > 0);
                    assert_eq!(&tag[6..7], if lost { "L" } else { "W" }, "{tag}");
                } else {
                    let want = match (b.result, attacker) {
                        (CONQUERED, true) => "RSEAWO",
                        (CONQUERED, false) => "RSEAWL",
                        (REPULSED, true) => "RSEDWO",
                        (REPULSED, false) => "RSEDWL",
                        (0, _) => "RSESL",
                        _ if lost => "RSEGTO",
                        _ => "RSEGTL",
                    };
                    assert!(tag.starts_with(want), "{tag}, wanted {want}");
                }
            }
            let has_plan = !["A_MF", "A_S", "D_MF", "D_S"].contains(&PLANS[b.plans[me]]);
            assert_eq!(plans, usize::from(has_plan), "{report:?}");
            assert!(units < 2, "{report:?}");
        }
    }
    eprintln!("{} different lines", told.len());
    assert!(told.len() > 150, "{}", told.len());
}
