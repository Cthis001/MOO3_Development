//! What firing at recharge does to the space battles of a game of 1.3, against the original's
//! ticks (`docs/plans/fire-at-recharge-1.3.md`). Measuring tools, not tests: they assert nothing.
//!
//! `battles_by_both_ways` plays one turn from each of the original's saves, as
//! `battle_compare` does, by the rules of 1.3: with [`PastRules::fires_on_ticks`], without, and
//! with it once more on other dice, which tells what chance alone does. `a_watched_battle` does
//! the same for the battles of one save that its person watches, and `the_time_of_a_turn`
//! times turns and the largest battle.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=$HOME/MOO3_RE/longrun MOO3_BATTLE_DICE=4 \
//!   cargo test -p moo3-sim --release --test recharge_battles -- --ignored --nocapture battles_by
//! MOO3_INSTALL_DIR=... MOO3_SAVE=... MOO3_STARS=Pinell,Tania MOO3_BATTLE_DICE=12 \
//!   cargo test -p moo3-sim --release --test recharge_battles -- --ignored --nocapture watched
//! ```

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use moo3_core::{EmpireId, StarId};
use moo3_sim::battle::BattleRecord;
use moo3_sim::{Command, CommandBuffer, Controller, Edition, GameState, Issuer, PastRules};

/// The number in the variable `name`, or `otherwise`.
fn number<T: std::str::FromStr>(name: &str, otherwise: T) -> T {
    let given = std::env::var(name).ok().and_then(|v| v.parse().ok());
    given.unwrap_or(otherwise)
}

const WAYS: [&str; 3] = ["ticks", "recharge", "ticks, other dice"];

/// The rules of way `way`, and what is added to the seed.
fn rules(way: usize) -> (PastRules, u64) {
    let past = PastRules {
        fires_on_ticks: way != 1,
        ..PastRules::default()
    };
    (past, if way == 2 { 1_000_003 } else { 0 })
}

/// Who won: whoever attacked, whoever defended, or nobody.
type Winner = Option<usize>;

/// Which side of `b` attacked. Where both or neither hold their place, the lower number.
fn attacker(b: &BattleRecord) -> usize {
    usize::from(b.fought.defends == [true, false])
}

fn winner(b: &BattleRecord) -> Winner {
    let side = b.empires.iter().position(|e| Some(*e) == b.winner)?;
    Some(usize::from(side != attacker(b)))
}

/// A battle as it is found again in another way's turn.
type Key = (u32, u64, StarId, [EmpireId; 2], [u32; 2]);

#[derive(Default, Clone)]
struct Tally {
    won: [u32; 3],
    out_of_time: u32,
    lengths: Vec<i64>,
    /// Attackers', then defenders'.
    ships: [u32; 2],
    lost: [u32; 2],
    retreated: [u32; 2],
    planets: u32,
    beaten: u32,
    bases: u32,
    volleys: u64,
}

impl Tally {
    fn add(&mut self, b: &BattleRecord) {
        let first = attacker(b);
        self.won[winner(b).unwrap_or(2)] += 1;
        self.out_of_time += u32::from(b.fought.length >= b.fought.limit);
        self.lengths.push(b.fought.length);
        for (i, side) in [first, 1 - first].into_iter().enumerate() {
            self.ships[i] += b.ships[side];
            self.lost[i] += b.lost[side];
            self.retreated[i] += b.retreated[side];
            self.planets += b.planets[side];
            self.beaten += b.fought.beaten[side];
            self.bases += b.fought.bases[side];
        }
        self.volleys += u64::from(b.fought.volleys);
    }

    fn print(&mut self, name: &str) {
        self.lengths.sort_unstable();
        let n = self.lengths.len().max(1);
        let mean = self.lengths.iter().sum::<i64>() as f64 / n as f64 / 100.0;
        let median = self.lengths.get(n / 2).map_or(0.0, |&x| x as f64 / 100.0);
        let share = |i: usize| 100.0 * f64::from(self.lost[i]) / f64::from(self.ships[i].max(1));
        let all = 100.0 * f64::from(self.lost[0] + self.lost[1])
            / f64::from((self.ships[0] + self.ships[1]).max(1));
        println!(
            "  {name}: {} battles; won by attacker {}, defender {}, nobody {}; length mean {mean:.1} s, median {median:.1}, out of time {}; lost {} + {} = {} ({:.1}% + {:.1}%, {all:.1}%) of {} + {}; retreated {} + {}; planets beaten {} of {}, bases {}; volleys {}",
            self.lengths.len(), self.won[0], self.won[1], self.won[2], self.out_of_time,
            self.lost[0], self.lost[1], self.lost[0] + self.lost[1], share(0), share(1),
            self.ships[0], self.ships[1], self.retreated[0], self.retreated[1],
            self.beaten, self.planets, self.bases, self.volleys,
        );
    }
}

/// What kinds of battle `b` counts among.
fn kinds(b: &BattleRecord) -> [&'static str; 3] {
    let planet = b.planets != [0, 0];
    [
        "all",
        if planet {
            "fleet against planet"
        } else {
            "fleet against fleet"
        },
        match (planet, b.fought.launches) {
            (false, false) => "fleet against fleet, guns only",
            (false, true) => "fleet against fleet, with missiles or fighters",
            (true, false) => "fleet against planet, guns only",
            (true, true) => "fleet against planet, with missiles or fighters",
        },
    ]
}

/// Every battle fought, by way.
type Fights = [BTreeMap<Key, BattleRecord>; 3];

fn show(fights: &Fights) {
    let mut names: Vec<&str> = fights[0].values().flat_map(kinds).collect();
    names.sort_unstable();
    names.dedup();
    for kind in names {
        println!("{kind}:");
        for (way, all) in WAYS.iter().zip(fights) {
            let mut t = Tally::default();
            let its = all.values().filter(|b| kinds(b).contains(&kind));
            its.for_each(|b| t.add(b));
            t.print(way);
        }
        for way in [1, 2] {
            let (mut both, mut other, mut sides) = (0, 0, 0);
            for (key, a) in fights[0].iter().filter(|(_, b)| kinds(b).contains(&kind)) {
                if let Some(b) = fights[way].get(key) {
                    both += 1;
                    other += u32::from(winner(a) != winner(b));
                    sides +=
                        u32::from(a.winner.is_some() && b.winner.is_some() && a.winner != b.winner);
                }
            }
            println!(
                "  {} against ticks: of {both} battles alike at the start {other} end otherwise, {sides} with the other side winning",
                WAYS[way]
            );
        }
    }
}

fn in_v13(state: &GameState, die: u64) -> GameState {
    let mut s = state.clone();
    s.edition = Edition::V1_3;
    s.seed = s.seed.wrapping_add(die);
    s
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn battles_by_both_ways() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let (from, dice): (u64, u64) = (number("MOO3_DICE_FROM", 0), number("MOO3_BATTLE_DICE", 1));
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let mut fights = Fights::default();
        for n in from..from + dice {
            for (way, all) in fights.iter_mut().enumerate() {
                let (past, more) = rules(way);
                let report = in_v13(&turn.a, n + more).advance_by(&[], past);
                for b in report.battles.into_iter().filter(|b| b.fought.limit > 0) {
                    let key = (turn.number(), n, b.star, b.empires, b.ships);
                    all.insert(key, b);
                }
            }
        }
        fights
    });
    let mut fights = Fights::default();
    for turn in turns {
        for (all, its) in fights.iter_mut().zip(turn) {
            all.extend(its);
        }
    }
    show(&fights);
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and MOO3_SAVE; run with --ignored --nocapture"]
fn a_watched_battle() {
    let Ok(save) = std::env::var("MOO3_SAVE") else {
        return;
    };
    let begun = common::load(Path::new(&save), &common::config());
    let control = std::env::var("MOO3_CONTROL").is_ok();
    let wanted = std::env::var("MOO3_STARS").unwrap_or_else(|_| "Pinell,Tania".into());
    let person = begun.empires.iter();
    let me = { person }
        .find(|e| e.controller == Controller::Human)
        .unwrap()
        .id;
    let schedule = in_v13(&begun, 0).advance(&[]).schedule;
    for name in wanted.split(',') {
        let Some(row) = schedule
            .iter()
            .find(|r| begun.galaxy.names[r.star.0 as usize] == name)
        else {
            println!("{name}: no battle");
            continue;
        };
        let own = row.side_of(me).unwrap();
        println!(
            "{name}, {}:",
            if control {
                "controlled, no orders"
            } else {
                "watched"
            }
        );
        for (way, what) in WAYS.iter().enumerate() {
            let mut t = Tally::default();
            let mut each = Vec::new();
            for n in 0..number("MOO3_BATTLE_DICE", 12u64) {
                let (past, more) = rules(way);
                let mut s = in_v13(&begun, n * 7919 + more);
                let mut orders = CommandBuffer::new(Issuer::Empire(me), s.turn);
                orders.push(Command::TakePart {
                    star: row.star,
                    against: row.empires[1 - own],
                    control,
                    at: 0,
                });
                let report = s.advance_by(&[orders], past);
                let b = report.battles.iter();
                let b = { b }
                    .find(|b| b.star == row.star && b.side_of(me).is_some())
                    .unwrap();
                t.add(b);
                let decided = b.film.as_ref().and_then(|f| f.decided);
                each.push((decided.unwrap_or(-1) / 100, b.lost[own], b.lost[1 - own]));
            }
            t.print(what);
            println!("    decided at, our losses, theirs: {each:?}");
        }
    }
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn the_time_of_a_turn() {
    let saves = common::saves();
    let config = common::config();
    let rounds: u32 = number("MOO3_ROUNDS", 6);
    let every: usize = number("MOO3_EVERY", 12);
    let mut largest: Option<(u32, GameState)> = None;
    for path in saves.iter().rev().step_by(every) {
        let begun = in_v13(&common::load(path, &config), 0);
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..rounds {
            for way in [round % 2, 1 - round % 2] {
                let mut s = begun.clone();
                let start = Instant::now();
                let report = s.advance_by(&[], rules(way as usize).0);
                times[way as usize].push(start.elapsed().as_secs_f64() * 1e3);
                let most = report.battles.iter().map(|b| b.ships[0] + b.ships[1]).max();
                if largest.as_ref().map_or(true, |l| Some(l.0) < most) {
                    largest = most.map(|m| (m, begun.clone()));
                }
            }
        }
        let [ticks, recharge] = times.map(|mut t| {
            t.sort_by(f64::total_cmp);
            (t[0], t[t.len() / 2])
        });
        println!(
            "turn {}: ticks {ticks:.0?} ms, recharge {recharge:.0?} ms (least, middle)",
            begun.turn + 1
        );
    }
    let Some((ships, state)) = largest else {
        return;
    };
    let found = moo3_sim::battle::find_battles(&state);
    let at = |s: &&moo3_sim::battle::Conflict| {
        let sides = s.sides().concat();
        let here = state.fleets.ships.iter();
        here.filter(|x| !x.gone && x.star == s.star && sides.contains(&x.owner))
            .count()
    };
    let Some(most) = found.iter().max_by_key(at) else {
        return;
    };
    let mut times = [f64::MAX; 2];
    let mut records = [None, None];
    for round in 0..2 * rounds as usize {
        let way = round % 2;
        let mut s = state.clone();
        // The version also sets the few other rules 1.3 has for a battle.
        s.edition = [Edition::Original, Edition::V1_3][way];
        let start = Instant::now();
        let all = moo3_sim::battle::fight_battles(&mut s, std::slice::from_ref(most));
        times[way] = times[way].min(start.elapsed().as_secs_f64() * 1e3);
        records[way] = all
            .first()
            .map(|b| (b.ships, b.fought.length, b.fought.volleys));
    }
    println!("the largest battle found in a turn has {ships} ships; the largest of its start {records:?}: ticks {:.1} ms, recharge {:.1} ms", times[0], times[1]);
}
