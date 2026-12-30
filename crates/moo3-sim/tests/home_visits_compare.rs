//! How long do other empires' fleets stay at a home star, and do they fight there?
//! (plan rows 7.4 and 7.8, `docs/plans/idle-fleets-at-home.md`)
//!
//! Measuring tools, ignored by default. Each prints a tab separated line for
//! every task force with warships that stands at another empire's home star, a
//! turn: whose home, whose fleet, how the two stand to each other, its duty and
//! for how many turns in a row it has been there. A line with `-` for the fleet
//! says that a home had no visitor, so that turns can be counted. `saved` reads
//! the original's saves under `MOO3_COMPARE_DIR`, a folder a game, with the
//! battle lines of the player's report. `played_on` plays the saves of the turns
//! `MOO3_FROM` on for `MOO3_TURNS` turns with `MOO3_DICE` dice. `new_games` plays
//! `MOO3_GAMES` new games, under auto-run or, with `MOO3_IDLE=1`, with a player
//! who gives no orders (a `bomb` line for each report that a planet of the player's
//! was bombarded: the turn and the star); `MOO3_PAST=N` plays by the Nth of `PastRules::ALL`, the
//! newest first. `attackers_stay` takes every attacking task force in the
//! original's saves and says where it is a turn later there and in the port.
//! `battle_reports` sets the player's lines about battles beside the port's, a
//! turn on from each save; with `MOO3_AI=1` the port has the player's empire
//! under auto-run.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_core::EmpireId;
use moo3_data::gam::Save;
use moo3_sim::fleet::HullKind;
use moo3_sim::reports::Value;
use moo3_sim::{Controller, EmpireSetup, GameState, PastRules, TurnReport};
use new_game::{number, set_up};

const COLUMNS: &str = "kind\tgame\tdie\tturn\thome\towner\tvisitor\tforce\tships\tmission\tduty\
    \there\tstance\ttreaty\thostile\tpolicy\tback\tstay\tarmed\tcame";

/// How many turns in a row each task force has stood where it is, by owner and name.
type Stays = BTreeMap<(u32, String), (u32, u32)>;

fn who(state: &GameState, id: EmpireId) -> String {
    let person = id.0 == 1;
    let name = state.empire(id).map_or("", |e| e.name.trim());
    format!("{}{}:{name}", if person { "P" } else { "C" }, id.0)
}

/// What the battles at a home came to: the port's own record of the turn.
fn battles(report: &TurnReport, star: u32, a: EmpireId, b: EmpireId) -> String {
    let mut out = String::new();
    for r in report.battles.iter().filter(|r| r.star.0 == star) {
        let (Some(x), Some(y)) = (r.side_of(a), r.side_of(b)) else {
            continue;
        };
        if x == y {
            continue;
        }
        let word = match r.winner {
            _ if r.called_off => "off",
            Some(w) if r.side_of(w) == Some(x) => "home",
            Some(_) => "visitor",
            None => "draw",
        };
        let _ = write!(out, "{word};");
    }
    if out.is_empty() {
        out.push('-');
    }
    out
}

fn lines(
    head: &str,
    state: &GameState,
    stays: &mut Stays,
    came: &dyn Fn(u32, EmpireId, EmpireId) -> String,
) -> String {
    let mut out = String::new();
    let mut now = Stays::new();
    for t in state.fleets.task_forces.iter().filter(|t| t.active()) {
        if t.travel.is_none() {
            let key = (t.owner.0, t.name.clone());
            let was = stays.get(&key).filter(|w| w.0 == t.star.0);
            now.insert(key, (t.star.0, was.map_or(1, |w| w.1 + 1)));
        }
    }
    *stays = now;
    for e in state.empires.iter().filter(|e| e.alive && e.id.0 > 0) {
        let Some(home) = e.home else { continue };
        let system = state.galaxy.systems[home.0 as usize].as_ref();
        if !system.is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(e.id))) {
            continue;
        }
        let mut any = false;
        let turn = state.turn + 1;
        for t in state.fleets.task_forces.iter().filter(|t| t.active()) {
            if t.owner == e.id || t.star != home || t.travel.is_some() {
                continue;
            }
            let Some(v) = state.empire(t.owner) else {
                continue;
            };
            let all = t.rings.core.iter().chain(&t.rings.escorts);
            let armed = all
                .chain(&t.rings.pickets)
                .filter_map(|s| state.fleets.ships.get(s.0 as usize))
                .filter(|s| !s.gone)
                .filter_map(|s| v.designs.get(usize::from(s.design)))
                .filter(|d| d.mission < 7 && d.kind == HullKind::Star)
                .count();
            let ships = t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len();
            any = true;
            let r = state.diplomacy.relation(e.id, t.owner);
            let policy = |a| r.and_then(|r| r.side(a)).map_or(9, |s| s.border_policy);
            let stay = stays.get(&(t.owner.0, t.name.clone()));
            let _ = writeln!(
                out,
                "{head}\t{turn}\t{}\t{}\t{}\t{}\t{ships}\t{}\t{}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{}\t{armed}\t{}",
                home.0,
                who(state, e.id),
                who(state, t.owner),
                t.name,
                t.mission,
                t.duty.map_or("-".into(), |d| d.kind.to_string()),
                t.duty.is_some_and(|d| d.target == home),
                r.map(|r| r.stance),
                r.and_then(|r| r.treaty.as_ref().map(|t| t.kind)),
                state.diplomacy.hostile(e.id, t.owner),
                policy(t.owner),
                policy(e.id),
                stay.map_or(0, |s| s.1),
                came(home.0, e.id, t.owner),
            );
        }
        if !any {
            let _ = writeln!(
                out,
                "{head}\t{turn}\t{}\t{}\t-{}",
                home.0,
                who(state, e.id),
                "\t-".repeat(13)
            );
        }
    }
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn saved() {
    let config = common::config();
    println!("{COLUMNS}");
    let mut last = (String::new(), Stays::new());
    for path in common::saves() {
        let game = path.parent().and_then(|p| p.file_name()).unwrap();
        let game = game.to_string_lossy().into_owned();
        if last.0 != game {
            last = (game.clone(), Stays::new());
        }
        let data = std::fs::read(&path).unwrap();
        let name = path.display().to_string();
        let state = GameState::from_original(&data, &name, &config).unwrap();
        let save = Save::parse(&name, &data).unwrap();
        for i in save.small_sections(&name).unwrap().sit_rep.items {
            if i.kind == "TheyBombarded" {
                let star = place(&i.texts).map_or("?".into(), |p| p.to_string());
                println!("bomb\t{game}\t{}\t{star}\t{:?}", state.turn + 1, i.texts);
            }
            if i.kind.starts_with("SB") || i.kind.contains("Defenseless") {
                println!(
                    "#\t{game}\t{}\t{}\t{:x}\t{:x}\t{:?}",
                    state.turn + 1,
                    i.kind,
                    i.field_08,
                    i.field_10,
                    i.texts
                );
            }
        }
        let head = format!("orig\t{game}\t0");
        print!(
            "{}",
            lines(&head, &state, &mut last.1, &|_, _, _| "?".into())
        );
    }
}

/// The star a line of the original's report is about.
fn place(texts: &[String]) -> Option<u32> {
    let number = |t: &str, tag: &str| -> Option<u32> {
        let rest = &t[t.find(tag)? + tag.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    texts
        .iter()
        .find_map(|t| number(t, "<System>").or_else(|| number(t, "<Planet>").map(|p| p >> 16)))
}

fn play(kind: &str, game: &str, die: u64, state: &mut GameState, turns: u32) {
    let mut stays = Stays::new();
    let past = match number("MOO3_PAST", 0) {
        0 => PastRules::default(),
        n => PastRules::ALL[n - 1],
    };
    let head = format!("{kind}\t{game}\t{die}");
    lines(&head, state, &mut stays, &|_, _, _| String::new());
    for _ in 0..turns {
        if state.victory.over() {
            break;
        }
        let report = state.advance_by(&[], past);
        let came = |star, a, b| battles(&report, star, a, b);
        let mut text = lines(&head, state, &mut stays, &came);
        for r in report.reports.iter().filter(|r| r.empire.0 == 1) {
            let kind = r.kind.to_string();
            if let ("TheyBombarded", Some(Value::Planet { star, .. })) = (&*kind, &r.value2) {
                let _ = writeln!(text, "bomb\t{game}\t{}\t{}", state.turn + 1, star.0);
            }
            if kind.starts_with("SB") || kind.contains("Defenseless") {
                let _ = writeln!(
                    text,
                    "#\t{game}@{die}\t{}\t{kind}\t{:?}",
                    state.turn + 1,
                    r.value1
                );
            }
        }
        print!("{text}");
    }
}

fn each<T: Sync>(jobs: &[T], f: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<u32>("MOO3_THREADS", 6) {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    f(job);
                }
            });
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn played_on() {
    let config = common::config();
    let from: u32 = number("MOO3_FROM", 1);
    let turns: u32 = number("MOO3_TURNS", 80);
    let dice: u64 = number("MOO3_DICE", 4);
    println!("{COLUMNS}");
    let mut jobs = Vec::new();
    for path in common::saves() {
        let game = path.parent().and_then(|p| p.file_name()).unwrap();
        let game = game.to_string_lossy().into_owned();
        let state = common::load(&path, &config);
        if state.turn + 1 == from {
            jobs.extend((0..dice).map(|d| (game.clone(), state.clone(), d)));
        }
    }
    each(&jobs, |(game, start, die)| {
        let mut state = start.clone();
        state.seed = state
            .seed
            .wrapping_add(die.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        play("port", game, *die, &mut state, turns);
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn new_games() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (config, races) = set_up(&key);
    let turns: u32 = number("MOO3_TURNS", 80);
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let games: u64 = number("MOO3_GAMES", 24);
    let computers: usize = number("MOO3_COMPUTERS", 8);
    let idle = number("MOO3_IDLE", 0) == 1;
    println!("{COLUMNS}");
    let jobs: Vec<u64> = (first..first + games).collect();
    each(&jobs, |&n| {
        // Far apart, as the clock's seeds are.
        let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let others = moo3_sim::start::computer_races(seed, &[0], computers, &races);
        let mut empires: Vec<_> = std::iter::once(0)
            .chain(others)
            .enumerate()
            .map(|(i, race)| EmpireSetup {
                name: String::new(),
                controller: if i == 0 && idle {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                start: Default::default(),
                race,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let rules = config.races.as_ref().unwrap();
        moo3_sim::start::by_race(&mut empires, |race| rules.start(race));
        let mut state = GameState::with_empires(seed, &config, &empires);
        if let Some(e) = state.empires.get_mut(1) {
            e.auto_run = !idle;
        }
        let kind = if idle { "idle" } else { "new" };
        play(kind, &n.to_string(), 0, &mut state, turns);
    });
}

/// What became of a task force a turn later: still there, on its way, with
/// another duty, or gone.
fn fate(after: &GameState, owner: &str, name: &str, mission: u8, star: u32) -> String {
    let found = after.fleets.task_forces.iter().find(|t| {
        t.active() && t.name == name && t.mission == mission && who(after, t.owner) == owner
    });
    match found {
        None => "gone".into(),
        Some(t) if t.travel.is_some() || t.star.0 != star => "left".into(),
        Some(t) => format!("stays{}", t.duty.map_or("-".into(), |d| d.kind.to_string())),
    }
}

/// Every task force of a save that stands at the star it was sent to attack: is
/// it there a turn later, in the original's next save and with each dice of the
/// port's?
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn attackers_stay() {
    let config = common::config();
    let dice: u64 = number("MOO3_DICE", 8);
    println!(
        "kind\tgame\tturn\tstar\towner\tforce\tships\tagainst\tholds\thostile\torig\tport\tcame"
    );
    let saves = common::saves();
    let out = common::each_turn(&saves, &config, |turn| {
        let here: Vec<_> = turn
            .a
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.active() && t.travel.is_none())
            .filter(|t| t.duty.is_some_and(|d| d.kind == 5 && d.target == t.star))
            .collect();
        if here.is_empty() {
            return String::new();
        }
        let ends: Vec<_> = (0..dice)
            .map(|die| {
                let mut s = turn.a.clone();
                s.seed = s.seed.wrapping_add(die.wrapping_mul(0x9e37_79b9_7f4a_7c15));
                let report = s.advance(&[]);
                (s, report)
            })
            .collect();
        let game = std::path::Path::new(&turn.file).parent().unwrap();
        let game = game.file_name().unwrap().to_string_lossy().into_owned();
        let mut out = String::new();
        for t in here {
            let owner = who(&turn.a, t.owner);
            let against = t.duty.and_then(|d| d.against);
            let system = turn.a.galaxy.systems[t.star.0 as usize].as_ref();
            let planets = system.map_or(0, |s| {
                s.planets
                    .iter()
                    .filter(|p| against.is_some() && p.owner == against)
                    .count()
            });
            let ends: Vec<_> = ends
                .iter()
                .map(|(s, r)| {
                    let f = fate(s, &owner, &t.name, t.mission, t.star.0);
                    let b = against.map_or("-".into(), |a| battles(r, t.star.0, a, t.owner));
                    (f, b)
                })
                .collect();
            let _ = writeln!(
                out,
                "stay\t{game}\t{}\t{}\t{owner}\t{}\t{}\t{}\t{planets}\t{}\t{}\t{}\t{}",
                turn.number(),
                t.star.0,
                t.name,
                t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len(),
                against.map_or("-".into(), |a| who(&turn.a, a)),
                against.is_some_and(|a| turn.a.diplomacy.hostile(t.owner, a)),
                fate(&turn.b, &owner, &t.name, t.mission, t.star.0),
                ends.iter()
                    .map(|e| e.0.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                ends.iter()
                    .map(|e| e.1.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
        out
    });
    for o in out {
        print!("{o}");
    }
}

/// The battle lines of the player's report a turn after each save: the
/// original's in its next save, and the port's with each dice, as `kind@star`.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn battle_reports() {
    let config = common::config();
    let dice: u64 = number("MOO3_DICE", 4);
    // With `MOO3_AI=1` the player's empire is a computer's, as the port has it under auto-run.
    let computer = number("MOO3_AI", 0) == 1;
    let of_battle = |kind: &str| kind.starts_with("SB") || kind.contains("Defenseless");
    let saves = common::saves();
    let out = common::each_turn(&saves, &config, |turn| {
        let data = std::fs::read(&turn.next_file).unwrap();
        let save = Save::parse(&turn.next_file, &data).unwrap();
        let items = save.small_sections(&turn.next_file).unwrap().sit_rep.items;
        let mut theirs: Vec<String> = items
            .iter()
            .filter(|i| of_battle(&i.kind))
            .map(|i| {
                let place = place(&i.texts);
                format!("{}@{}", i.kind, place.map_or("?".into(), |p| p.to_string()))
            })
            .collect();
        theirs.sort();
        let person = turn.a.empires.iter().find(|e| e.id.0 == 1).unwrap();
        let home = person.home.map_or(0, |h| h.0);
        let mut text = String::new();
        for die in 0..dice {
            let mut s = turn.a.clone();
            s.seed = s.seed.wrapping_add(die.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            if computer {
                let e = s.empires.iter_mut().find(|e| e.id.0 == 1).unwrap();
                e.controller = Controller::Ai;
                e.auto_run = true;
            }
            let report = s.advance(&[]);
            let mut ours: Vec<String> = report
                .reports
                .iter()
                .filter(|r| r.empire.0 == 1 && of_battle(r.kind.as_ref()))
                .map(|r| {
                    let star = match &r.value1 {
                        Some(Value::Star(s)) => s.0.to_string(),
                        Some(Value::Planet { star, .. }) => star.0.to_string(),
                        _ => "?".into(),
                    };
                    format!("{}@{star}", r.kind)
                })
                .collect();
            ours.sort();
            if !(ours.is_empty() && theirs.is_empty()) {
                let _ = writeln!(
                    text,
                    "rep\t{}\t{}\t{home}\t{die}\t{}\t{}",
                    turn.file,
                    turn.number(),
                    theirs.join(","),
                    ours.join(",")
                );
            }
        }
        text
    });
    for o in out {
        print!("{o}");
    }
}
