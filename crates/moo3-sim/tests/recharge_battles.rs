//! What a rule of 1.3 does to its space battles. Measuring tools, not tests: they assert
//! nothing but that a battle the rule cannot touch comes out the same.
//!
//! `MOO3_RULE` names the rule: `recharge`, each weapon fires as it recharges
//! (`docs/plans/fire-at-recharge-1.3.md`, the one measured when none is named), `weigh`,
//! computers weigh a battle rightly (`docs/plans/weigh-battles-1.3.md`), or `parts`,
//! sensors, ECM and cloaks count (`docs/plans/sensors-cloaks-1.3.md`).
//!
//! `battles_by_both_ways` plays one turn from each of the original's saves, as
//! `battle_compare` does, by the rules of 1.3: without the rule, with it, and without it once
//! more on other dice, which tells what chance alone does. `a_watched_battle` does
//! the same for the battles of one save that its person watches, and `the_time_of_a_turn`
//! times turns and the largest battle. `whole_games_by_both_ways` plays `MOO3_GAMES` new games
//! to turn `MOO3_TURNS`, every empire a computer's, and counts wars, planets, ships and empires.
//! `part_by_part` fights even battles between fleets that differ in one sensor, ECM or cloak.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=$HOME/MOO3_RE/longrun MOO3_BATTLE_DICE=4 \
//!   cargo test -p moo3-sim --release --test recharge_battles -- --ignored --nocapture battles_by
//! MOO3_INSTALL_DIR=... MOO3_SAVE=... MOO3_STARS=Pinell,Tania MOO3_BATTLE_DICE=12 \
//!   cargo test -p moo3-sim --release --test recharge_battles -- --ignored --nocapture watched
//! ```

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use moo3_core::{EmpireId, Fixed, ShipId, StarId, TaskForceId};
use moo3_data::ships::{Component, Item, Tag};
use moo3_sim::battle::{fight_battles, BattleRecord, Conflict};
use moo3_sim::battle_missions::{Came, Scheduled, ASSAULT};
use moo3_sim::battle_orders::{Chosen, Part};
use moo3_sim::designer::Catalog;
use moo3_sim::diplomacy::Stance;
use moo3_sim::fleet::{Design, HullKind, Rings, Ship, TaskForce};
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    PastRules,
};
use new_game::{number, set_up};

const WAYS: [&str; 3] = ["without", "with the rule", "without, other dice"];

/// Whether sensors, ECM and cloaks are what is measured.
fn of_parts() -> bool {
    match std::env::var("MOO3_RULE").as_deref() {
        Ok("parts") => true,
        Ok("recharge" | "weigh") | Err(_) => false,
        Ok(other) => panic!("no rule {other}"),
    }
}

/// The rules of way `way`, and what is added to the seed. The other rules are measured as
/// they came, before the parts counted.
fn rules(way: usize) -> (PastRules, u64) {
    let mut past = PastRules {
        range_parts_idle: !of_parts(),
        ..PastRules::default()
    };
    let field = match std::env::var("MOO3_RULE").as_deref() {
        Ok("weigh") => &mut past.battles_weighed_wrongly,
        Ok("parts") => &mut past.range_parts_idle,
        _ => &mut past.fires_on_ticks,
    };
    *field = way != 1;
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
    /// Battles with a side that broke off.
    broken: u32,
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
        self.broken += u32::from(b.retreated != [0, 0]);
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
            "  {name}: {} battles; won by attacker {}, defender {}, nobody {}; length mean {mean:.1} s, median {median:.1}, out of time {}; lost {} + {} = {} ({:.1}% + {:.1}%, {all:.1}%) of {} + {}; retreated {} + {} in {} battles; planets beaten {} of {}, bases {}; volleys {}",
            self.lengths.len(), self.won[0], self.won[1], self.won[2], self.out_of_time,
            self.lost[0], self.lost[1], self.lost[0] + self.lost[1], share(0), share(1),
            self.ships[0], self.ships[1], self.retreated[0], self.retreated[1], self.broken,
            self.beaten, self.planets, self.bases, self.volleys,
        );
    }
}

/// What kinds of battle `b` counts among.
fn kinds(b: &BattleRecord) -> [&'static str; 4] {
    let planet = b.planets != [0, 0];
    let any = |i: usize| b.fought.carried.iter().any(|side| side[i]);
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
        match (any(0), any(1)) {
            (false, false) => "no sensor, ECM or cloak",
            (true, false) => "a sensor or ECCM, no ECM or cloak",
            (false, true) => "an ECM or cloak, no sensor or ECCM",
            (true, true) => "both a sensor or ECCM and an ECM or cloak",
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
                "  {} against without: of {both} battles alike at the start {other} end otherwise, {sides} with the other side winning",
                WAYS[way]
            );
        }
    }
}

/// A battle without any of the parts is the same battle, rule or no rule.
fn check_the_untouched(fights: &Fights) {
    if !of_parts() {
        return;
    }
    let (mut same, mut differ) = (0, 0);
    for (key, a) in &fights[0] {
        let Some(b) = fights[1].get(key) else {
            continue;
        };
        if a.fought.carried == [[false; 2]; 2] {
            assert_eq!(a, b, "{key:?}");
            same += 1;
        } else {
            differ += u32::from(a != b);
        }
    }
    println!(
        "{same} battles without the parts are the same in every figure; {differ} with them are not"
    );
}

/// Every battle as it went, written to the file `MOO3_RECORDS` if that is set: for showing
/// that a change meant only to save time changes nothing.
fn record(lines: impl Iterator<Item = String>) {
    if let Ok(file) = std::env::var("MOO3_RECORDS") {
        std::fs::write(file, lines.map(|l| l + "\n").collect::<String>()).unwrap();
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
        let mut rows = [[0; 3]; 3];
        for n in from..from + dice {
            for (way, all) in fights.iter_mut().enumerate() {
                let (past, more) = rules(way);
                let report = in_v13(&turn.a, n + more).advance_by(&[], past);
                let unfought = |r: &&Scheduled| !matches!(r.came, Came::Fought(_));
                let all_rows = &report.schedule;
                rows[way][0] += all_rows.len() as u32;
                rows[way][1] += all_rows.iter().filter(unfought).count() as u32;
                rows[way][2] += assaults(all_rows);
                for b in report.battles.into_iter().filter(|b| b.fought.limit > 0) {
                    let key = (turn.number(), n, b.star, b.empires, b.ships);
                    all.insert(key, b);
                }
            }
        }
        (fights, rows)
    });
    let mut fights = Fights::default();
    let mut rows = [[0; 3]; 3];
    for (turn, its) in turns {
        for (sum, n) in rows.iter_mut().flatten().zip(its.iter().flatten()) {
            *sum += n;
        }
        for (all, its) in fights.iter_mut().zip(turn) {
            all.extend(its);
        }
    }
    check_the_untouched(&fights);
    let all = WAYS.iter().zip(&fights);
    record(all.flat_map(|(way, its)| its.iter().map(move |b| format!("{way}: {b:?}"))));
    show(&fights);
    for (way, [met, unfought, assaults]) in WAYS.iter().zip(rows) {
        println!("{way}: {met} met, {unfought} never fought, {assaults} sides assault");
    }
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
    let mut all = Vec::new();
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
                all.push(format!("{name}, {what}, {n}: {:?}", report.hash));
                all.extend(report.battles.iter().map(|b| format!("{b:?}")));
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
    record(all.into_iter());
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn the_time_of_a_turn() {
    let saves = common::saves();
    let config = common::config();
    let rounds: u32 = number("MOO3_ROUNDS", 6);
    let every: usize = number("MOO3_EVERY", 12);
    let mut battles = Vec::new();
    for path in saves.iter().rev().step_by(every) {
        let begun = in_v13(&common::load(path, &config), 0);
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..rounds {
            for way in [round % 2, 1 - round % 2] {
                let mut s = begun.clone();
                let start = Instant::now();
                s.advance_by(&[], rules(way as usize).0);
                times[way as usize].push(start.elapsed().as_secs_f64() * 1e3);
            }
        }
        let [without, with] = times.map(|mut t| {
            t.sort_by(f64::total_cmp);
            (t[0], t[t.len() / 2])
        });
        println!(
            "turn {}: without {without:.0?} ms, with {with:.0?} ms (least, middle)",
            begun.turn + 1
        );
        // The fleets arrive within the turn, so that is played without its battles first.
        let mut there = begun.clone();
        there.skip.space_battles = true;
        there.advance(&[]);
        for c in moo3_sim::battle::find_battles(&there) {
            let mut times = [f64::MAX; 2];
            let mut what = [String::new(), String::new()];
            for round in 0..6 {
                let way = round % 2;
                let mut s = there.clone();
                // The version also sets the few other rules 1.3 has for a battle.
                s.edition = [Edition::Original, Edition::V1_3][way];
                let start = Instant::now();
                let all = moo3_sim::battle::fight_battles(&mut s, std::slice::from_ref(&c));
                times[way] = times[way].min(start.elapsed().as_secs_f64() * 1e3);
                what[way] = all.first().map_or_else(String::new, |b| {
                    let (secs, volleys) = (b.fought.length / 100, b.fought.volleys);
                    format!("{:?} ships, {secs} s, {volleys} volleys", b.ships)
                });
            }
            let [a, b] = what;
            let line = format!(
                "turn {}: {:.1} ms ({a}), {:.1} ms ({b})",
                begun.turn + 1,
                times[0],
                times[1]
            );
            battles.push((times[1].max(times[0]), line));
        }
    }
    battles.sort_by(|a: &(f64, String), b| b.0.total_cmp(&a.0));
    println!("the battles that take longest, by the original's rules and by 1.3:");
    for (_, line) in battles.iter().take(5) {
        println!("  {line}");
    }
}

/// What came of a whole game: wars begun, over, and won (the side that took more planets
/// from the other in it), planets that went from one empire to another, ships lost in
/// battle, battles, those with a side that broke off and the ships that did, those a person
/// was in that were never fought for the missions chosen, those fought at a planet, and
/// empires dead.
#[derive(Default, Clone, Copy)]
struct Game {
    begun: u32,
    over: u32,
    won: u32,
    taken: u32,
    lost: u32,
    fights: u32,
    broken: u32,
    fled: u32,
    refused: u32,
    at_planets: u32,
    dead: u32,
    turns: u32,
    secs: f64,
}

fn begun(config: &GalaxyConfig, playable: &[u8], n: u64) -> GameState {
    let races = config.races.as_ref().unwrap();
    let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let count = number("MOO3_COMPUTERS", 7);
    let mut empires: Vec<_> = moo3_sim::start::computer_races(seed, &[], count, playable)
        .into_iter()
        .map(|race| EmpireSetup {
            name: String::new(),
            controller: Controller::Ai,
            start: Default::default(),
            race,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    moo3_sim::start::by_race(&mut empires, |race| races.start(race));
    GameState::with_empires(seed, config, &empires)
}

fn owners(s: &GameState) -> BTreeMap<(usize, usize), EmpireId> {
    let mut out = BTreeMap::new();
    for (star, system) in s.galaxy.systems.iter().enumerate() {
        for (at, p) in system.iter().flat_map(|x| &x.planets).enumerate() {
            if let Some(owner) = p.owner {
                out.insert((star, at), owner);
            }
        }
    }
    out
}

fn at_war(s: &GameState) -> Vec<(EmpireId, EmpireId)> {
    let all = s.diplomacy.relations.iter();
    let war = all.filter(|r| r.stance == Stance::War);
    let living = |id| s.empires.iter().any(|e| e.id == id && e.alive);
    war.map(|r| r.empires)
        .filter(|&(a, b)| living(a) && living(b))
        .collect()
}

/// How many sides went in to assault a planet.
fn assaults(rows: &[Scheduled]) -> u32 {
    let sides = rows.iter().flat_map(|r| r.missions);
    sides.filter(|&m| m == ASSAULT).count() as u32
}

fn play(mut s: GameState, turns: u32, way: usize) -> Game {
    let (past, more) = rules(way);
    s.seed = s.seed.wrapping_add(more);
    let begin = Instant::now();
    let mut g = Game::default();
    // Planets each side of a war took from the other since it began.
    let mut wars: BTreeMap<(EmpireId, EmpireId), [u32; 2]> = BTreeMap::new();
    while s.turn < turns && !s.victory.over() {
        let held = owners(&s);
        let report = s.advance_by(&[], past);
        for b in &report.battles {
            g.fights += u32::from(b.fought.limit > 0);
            g.lost += b.lost[0] + b.lost[1];
            g.fled += b.retreated[0] + b.retreated[1];
            g.broken += u32::from(b.retreated != [0, 0]);
            g.at_planets += u32::from(b.planets != [0, 0]);
        }
        let unfought = |r: &&Scheduled| !matches!(r.came, Came::Fought(_));
        g.refused += report.schedule.iter().filter(unfought).count() as u32;
        for (place, now) in owners(&s) {
            let Some(&was) = held.get(&place).filter(|&&was| was != now) else {
                continue;
            };
            g.taken += 1;
            for (i, pair) in [(was, now), (now, was)].into_iter().enumerate() {
                if let Some(score) = wars.get_mut(&pair) {
                    score[1 - i] += 1;
                }
            }
        }
        let now = at_war(&s);
        wars.retain(|pair, score| {
            let on = now.contains(pair);
            g.over += u32::from(!on);
            g.won += u32::from(!on && score[0] != score[1]);
            on
        });
        for pair in now {
            wars.entry(pair).or_insert_with(|| {
                g.begun += 1;
                [0; 2]
            });
        }
    }
    g.dead = s.empires.iter().filter(|e| !e.alive).count() as u32;
    (g.turns, g.secs) = (s.turn, begin.elapsed().as_secs_f64());
    g
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn whole_games_by_both_ways() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (mut config, playable) = set_up(&key);
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 6usize), number("MOO3_TURNS", 150));
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![Game::default(); games * WAYS.len()]);
    std::thread::scope(|scope| {
        for _ in 0..number("MOO3_THREADS", 4) {
            scope.spawn(|| loop {
                let job = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if job >= games * WAYS.len() {
                    break;
                }
                let n = first + (job / WAYS.len()) as u64;
                let g = play(begun(&config, &playable, n), turns, job % WAYS.len());
                done.lock().unwrap()[job] = g;
            });
        }
    });
    let done = done.into_inner().unwrap();
    for (way, what) in WAYS.iter().enumerate() {
        let its = || done.iter().skip(way).step_by(WAYS.len());
        let mean = |of: fn(&Game) -> u32| {
            let n = games as f64;
            let all = its().map(|g| f64::from(of(g)));
            let mean = all.clone().sum::<f64>() / n;
            let spread = all.map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
            format!("{mean:.1} (give or take {:.1})", (spread / n).sqrt())
        };
        println!(
            "{what}, a game: wars begun {}, over {}, won {}; planets taken {}; battles {}, with a retreat {}, never fought {}, at a planet {}; ships lost {}, fled {}; empires dead {}",
            mean(|g| g.begun), mean(|g| g.over), mean(|g| g.won), mean(|g| g.taken),
            mean(|g| g.fights), mean(|g| g.broken), mean(|g| g.refused),
            mean(|g| g.at_planets), mean(|g| g.lost),
            mean(|g| g.fled), mean(|g| g.dead),
        );
    }
    for (job, g) in done.iter().enumerate() {
        println!(
            "game {}, {}: to turn {} in {:.0} s; wars begun {}, over {}, won {}; planets taken {}; battles {}, with a retreat {}, never fought {}, at a planet {}; ships lost {}, fled {}; empires dead {}",
            first + (job / WAYS.len()) as u64, WAYS[job % WAYS.len()],
            g.turns, g.secs, g.begun, g.over, g.won, g.taken, g.fights, g.broken, g.refused, g.at_planets,
            g.lost, g.fled, g.dead,
        );
    }
}

/// What one side carries.
type Parts = Vec<Component>;

/// What a made battle came to, for the fleet that has the first of two sets of parts.
#[derive(Default, Clone)]
struct Duel {
    fought: u32,
    won: u32,
    lost: u32,
    length: i64,
    /// Ships lost and got away, its own first.
    gone: [u32; 2],
    away: [u32; 2],
    /// Frames until it was decided, and in how many each was out of sight.
    frames: u64,
    unseen: [u64; 2],
}

impl Duel {
    fn add(&mut self, b: &BattleRecord, mine: EmpireId) {
        let own = b.side_of(mine).unwrap();
        self.fought += 1;
        self.won += u32::from(b.winner == Some(mine));
        self.lost += u32::from(b.winner.is_some() && b.winner != Some(mine));
        self.length += b.fought.length;
        for (i, side) in [own, 1 - own].into_iter().enumerate() {
            self.gone[i] += b.lost[side];
            self.away[i] += b.retreated[side];
        }
        let Some(film) = &b.film else { return };
        let end = film.decided.unwrap_or(film.length) / 20;
        for frame in film.frames.iter().take(end.max(1) as usize) {
            self.frames += 1;
            for (i, side) in [own, 1 - own].into_iter().enumerate() {
                let place = film.actors.iter().find(|a| usize::from(a.side) == side);
                self.unseen[i] += u64::from(!frame[place.unwrap().piece].seen);
            }
        }
    }

    fn join(&mut self, o: &Duel) {
        self.fought += o.fought;
        self.won += o.won;
        self.lost += o.lost;
        self.length += o.length;
        self.frames += o.frames;
        for i in 0..2 {
            self.gone[i] += o.gone[i];
            self.away[i] += o.away[i];
            self.unseen[i] += o.unseen[i];
        }
    }

    fn print(&self, name: &str) {
        let n = f64::from(self.fought.max(1));
        let share = |x: u32| 100.0 * f64::from(x) / n;
        let ships = |x: u32| share(x) / SHIPS as f64;
        let dark = |x: u64| 100.0 * x as f64 / self.frames.max(1) as f64;
        println!(
            "  {name:<34} won {:5.1}% lost {:5.1}% | ships lost {:5.1}% against {:5.1}% | got away {:4.1}% against {:4.1}% | {:5.1} s | unseen {:4.1}% against {:4.1}%",
            share(self.won), share(self.lost), ships(self.gone[0]), ships(self.gone[1]),
            ships(self.away[0]), ships(self.away[1]), self.length as f64 / n / 100.0,
            dark(self.unseen[0]), dark(self.unseen[1]),
        );
    }
}

/// Ships a side in a made battle.
const SHIPS: usize = 10;

/// `state` with a battle between two task forces of [`SHIPS`] ships of `design` each, far from
/// any planet, those of `sides[0]` with `parts[0]` besides and the others with `parts[1]`.
fn even_battle(
    state: &GameState,
    design: &Design,
    sides: [EmpireId; 2],
    parts: [&Parts; 2],
    watched: bool,
) -> (GameState, Conflict) {
    let mut s = state.clone();
    let taken = |star: StarId| {
        let system = s.galaxy.systems[star.0 as usize].as_ref();
        system.is_some_and(|x| x.planets.iter().any(|p| p.owner.is_some()))
            || s.fleets.ships.iter().any(|x| !x.gone && x.star == star)
    };
    let star = (0..s.galaxy.stars.len() as u32)
        .map(StarId)
        .find(|&x| !taken(x))
        .unwrap();
    let pattern = s
        .fleets
        .task_forces
        .iter()
        .rfind(|t| !t.disbanded && t.mission == 1);
    let pattern = pattern.unwrap().clone();
    for (owner, parts) in sides.into_iter().zip(parts) {
        let mut own = design.clone();
        let mut data = moo3_data::ShipDesign::clone(own.data.as_ref().unwrap());
        data.items.extend(parts.iter().cloned());
        own.data = Some(data.into());
        let e = s.empires.iter_mut().find(|e| e.id == owner).unwrap();
        let index = e.designs.len() as u16;
        e.designs.push(own);
        let id = TaskForceId(s.fleets.task_forces.len() as u32);
        let first = s.fleets.ships.iter().find(|x| !x.gone && x.orbit.is_none());
        let first = first.unwrap().clone();
        let mut core = Vec::new();
        for _ in 0..SHIPS {
            let ship = Ship {
                id: ShipId(s.fleets.ships.len() as u32),
                owner,
                design: index,
                star,
                task_force: Some(id),
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                ..first.clone()
            };
            core.push(ship.id);
            s.fleets.ships.push(ship);
        }
        s.fleets.task_forces.push(TaskForce {
            id,
            owner,
            star,
            rings: Rings {
                core,
                ..Rings::default()
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanding: false,
            scrapping: false,
            troops: Vec::new(),
            expedition: false,
            duty: None,
            blocked: false,
            ..pattern.clone()
        });
    }
    let [a, b] = sides;
    let orders = &mut s.fleets.battle_orders;
    *orders = Default::default();
    for (by, against) in [(a, b), (b, a)] {
        let mission = moo3_sim::battle_missions::INTERCEPT;
        orders.missions.push(Chosen {
            by,
            star,
            against,
            mission,
        });
        let person = state.empire(by).unwrap().controller == Controller::Human;
        if watched && person {
            orders.parts.push(Part {
                by,
                star,
                against,
                control: false,
                at: 0,
            });
        }
    }
    let conflict = Conflict {
        star,
        empires: (a.min(b), a.max(b)),
        allies: Default::default(),
    };
    (s, conflict)
}

/// The commonest star ships of a save that have guns alone, mostly missiles and mostly
/// fighters, without any of the parts.
fn plain_designs(s: &GameState) -> Vec<(&'static str, Design)> {
    let mut built: BTreeMap<(EmpireId, u16), u32> = BTreeMap::new();
    for x in s.fleets.ships.iter().filter(|x| !x.gone) {
        *built.entry((x.owner, x.design)).or_default() += 1;
    }
    type Is = fn(&Design) -> bool;
    let sorts: [(&str, Is); 4] = [
        ("guns", |d| {
            !d.combat.mounts.is_empty() && d.combat.racks.is_empty() && d.combat.bays.is_empty()
        }),
        ("long guns", |d| {
            let far = |m: &moo3_sim::combat::Weapon| m.accuracy_end > Fixed::from_int(12_000);
            d.combat.mounts.iter().any(far) && d.combat.racks.is_empty() && d.combat.bays.is_empty()
        }),
        ("missiles", |d| {
            !d.combat.racks.is_empty() && d.combat.bays.is_empty()
        }),
        ("fighters", |d| {
            !d.combat.bays.is_empty() && d.combat.racks.is_empty()
        }),
    ];
    let plain =
        |d: &Design| d.kind == HullKind::Star && d.range_parts() == (Fixed::ONE, Fixed::ONE);
    let mut out = Vec::new();
    for (name, is) in sorts {
        let all = built
            .iter()
            .filter_map(|(k, &n)| Some((n, s.design(k.0, k.1)?)));
        let most = all
            .filter(|(_, d)| plain(d) && is(d) && d.data.is_some())
            .max_by_key(|x| x.0);
        let Some((n, d)) = most else {
            println!("no design with {name}");
            continue;
        };
        let reach = d.combat.mounts.iter().map(|m| m.accuracy_end.round()).max();
        println!(
            "{name}: {} ({n} built), {} guns reaching {reach:?}, {} racks, {} bays, hull {}, speed {}",
            d.name, d.combat.mounts.len(), d.combat.racks.len(), d.combat.bays.len(),
            d.combat.defenses.hull.round(), d.combat.speed.round(),
        );
        out.push((name, d.clone()));
    }
    out
}

/// Even battles between fleets of one design, one of them with a sensor, an ECM or a cloak
/// besides, which here takes no room. Each side has the parts in half of the battles.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn part_by_part() {
    let saves = common::saves();
    let Some(last) = saves.last() else { return };
    let config = common::config();
    let begun = in_v13(&common::load(last, &config), 0);
    let person = begun
        .empires
        .iter()
        .find(|e| e.controller == Controller::Human);
    let me = person.unwrap().id;
    let mut others = begun.empires.iter().filter(|e| e.alive && e.id != me);
    let foe = others
        .find(|e| begun.diplomacy.hostile(me, e.id))
        .unwrap()
        .id;
    let tree = config.fleet.as_ref().unwrap().design.as_ref().unwrap();
    let all = Catalog::new(&tree.tech, &tree.combat, |_| true).specials;
    let having = |tag: &str| -> Vec<(String, Component)> {
        let parts = all.iter().filter_map(|c| match &c.item {
            Item::Empty(s) | Item::Standard(s) => Some((c, s)),
            _ => None,
        });
        let its = parts.filter(|(_, s)| s.modifiers.iter().any(|m| m.target == Tag::new(tag)));
        its.map(|(c, s)| {
            let by = s.modifiers[0].value.0 as f64 / 65536.0;
            println!(
                "{} x{by:.3} takes {:.1} room",
                s.base.code,
                s.amount.0 as f64 / 65536.0
            );
            (format!("{} x{by:.3}", s.base.code), c.clone())
        })
        .collect()
    };
    let named = |all: &[(String, Component)], name: &str| -> (String, Component) {
        let found = all.iter().find(|x| x.0.starts_with(name));
        found.unwrap_or_else(|| panic!("no {name}")).clone()
    };
    let (looks, hides) = (having("OffTgtRg"), having("DefTgtRg"));
    let set = |x: &[(String, Component)]| -> Parts { x.iter().map(|p| p.1.clone()).collect() };
    let mut duels: Vec<(String, Parts, Parts)> = vec![
        ("nothing".into(), vec![], vec![]),
        // Other dice, by its place among these ([`part_by_part`]'s `n`).
        ("nothing, other dice".into(), vec![], vec![]),
    ];
    // Each ECM and cloak, and the sensor that is known at about the same time.
    let pairs = [
        ("ECM_1", 1),
        ("ECM_2", 2),
        ("ECM_3", 3),
        ("ECM_4", 4),
        ("ECM_5", 5),
        ("FakeClo1", 3),
        ("FakeClo2", 4),
        ("FakeClo3", 4),
        ("FakeClo4", 5),
    ];
    let mut against_all = |name: &str, parts: Parts, same: u8| {
        duels.push((name.into(), parts.clone(), vec![]));
        for (what, n) in [("mid", 3), ("its time's", same)] {
            let eye = named(&looks, &format!("Sensor_{n}"));
            let name = format!("{} / {what}, Sensor {n}", name.split(' ').next().unwrap());
            duels.push((name, parts.clone(), vec![eye.1]));
        }
    };
    for (name, same) in pairs {
        let x = named(&hides, name);
        against_all(&x.0, vec![x.1.clone()], same);
    }
    let cloaks: Vec<_> = { hides.iter() }
        .filter(|x| x.0.starts_with("Fake"))
        .cloned()
        .collect();
    against_all("the 4 cloaks", set(&cloaks), 5);
    against_all("all 9 ECM and cloaks", set(&hides), 5);
    for n in 1..=5 {
        let x = named(&looks, &format!("Sensor_{n}"));
        duels.push((x.0, vec![x.1], vec![]));
    }
    duels.push(("all 10 sensors and ECCM".into(), set(&looks), vec![]));
    let best = [named(&looks, "Sensor_5").1, named(&hides, "FakeClo4").1];
    duels.push(("Sensor V and Ghost Device".into(), best.to_vec(), vec![]));
    let dice: u64 = number("MOO3_BATTLE_DICE", 100);
    let threads: usize = number("MOO3_THREADS", 6);
    for (sort, design) in plain_designs(&begun) {
        for watched in [false, true] {
            println!(
                "{sort}, {}:",
                if watched { "watched" } else { "nobody watches" }
            );
            let next = AtomicUsize::new(0);
            let done = Mutex::new(vec![Duel::default(); duels.len()]);
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| loop {
                        let job = next.fetch_add(1, Ordering::Relaxed);
                        let Some((_, a, b)) = duels.get(job / 2) else {
                            break;
                        };
                        let sides = if job % 2 == 0 { [me, foe] } else { [foe, me] };
                        let (made, c) = even_battle(&begun, &design, sides, [a, b], watched);
                        let mut its = Duel::default();
                        for n in 0..dice / 2 {
                            let mut s = made.clone();
                            let other = if job / 2 == 1 { 1_000_003 } else { 0 };
                            s.seed = s.seed.wrapping_add(n * 7919 + other);
                            let all = fight_battles(&mut s, std::slice::from_ref(&c));
                            let fought = all.first().filter(|b| b.fought.limit > 0);
                            its.add(fought.expect("a battle fought"), sides[0]);
                        }
                        done.lock().unwrap()[job / 2].join(&its);
                    });
                }
            });
            for (d, its) in duels.iter().zip(done.into_inner().unwrap()) {
                its.print(&d.0);
            }
        }
    }
}
