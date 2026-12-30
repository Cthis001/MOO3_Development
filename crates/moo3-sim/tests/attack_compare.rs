//! Do computer empires attack as often as in the original?
//! (plan rows 7.4 and 7.8, `docs/plans/computer-attacks.md`)
//!
//! Measuring tools, ignored by default. `original_attacks` prints a tab
//! separated line for every empire of every save under `MOO3_COMPARE_DIR`,
//! a folder a game: its warships in reserve and in task forces, its task
//! forces away from its systems, those that attack, those new this turn, and
//! the planets that changed hands since the save before, the last column those
//! got from an empire it is not at war with. `played_on` plays
//! the saves of the turns `MOO3_FROM` (split by `,`) on for `MOO3_TURNS` turns
//! with `MOO3_DICE` dice and prints the same lines for the port.
//! `new_games` does so for `MOO3_GAMES` new games of a player's empire under
//! auto-run (or one that gives no orders, with `MOO3_IDLE=1`) and
//! `MOO3_COMPUTERS` computers, each made by today's rules ("new") and with
//! homes left unmarked and no planets traded, as until network protocol 114
//! ("old").
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=.../longrun MOO3_FROM=30 MOO3_TURNS=70 \
//!   cargo test -p moo3-sim --release --test attack_compare -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_core::EmpireId;
use moo3_sim::diplomacy::Stance;
use moo3_sim::fleet::{duty, HullKind};
use moo3_sim::{Controller, EmpireSetup, GameState, PastRules};
use new_game::{number, set_up};

const COLUMNS: &str = "kind\tgame\tdie\tturn\tempire\twho\tplanets\treserve\tdeployed\tforces\
    \taway\tattacking\tlaunched\ttargets\ttransports\twars\ttaken\tlost\tgone\talive\tpeaceful";

/// Who owns which planet, by star and orbit. By name where empires have one:
/// in the original's long game a new empire moves the others' numbers.
type Owners = BTreeMap<(usize, usize), String>;

fn called(state: &GameState, id: EmpireId) -> String {
    let name = state.empire(id).map_or("", |e| e.name.trim());
    if name.is_empty() {
        id.0.to_string()
    } else {
        name.to_owned()
    }
}

fn owners(state: &GameState) -> Owners {
    let mut out = Owners::new();
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        for (orbit, p) in system.iter().flat_map(|s| &s.planets).enumerate() {
            if let Some(o) = p.owner {
                out.insert((star, orbit), called(state, o));
            }
        }
    }
    out
}

/// A line for every empire: `before` is who owned what at the line before.
fn lines(kind: &str, game: &str, die: u64, state: &GameState, before: Option<&Owners>) -> String {
    let now = owners(state);
    let mut out = String::new();
    let alive = state.empires.iter().filter(|e| e.alive && e.id.0 > 0);
    let alive = alive.count();
    for e in state.empires.iter().filter(|e| e.alive) {
        let me = e.id;
        let name = called(state, me);
        let who = match (me.0, e.controller == Controller::Human) {
            (0, _) => "orions",
            (_, true) => "human",
            _ => "computer",
        };
        let mine: BTreeSet<usize> = now
            .iter()
            .filter(|(_, o)| **o == name)
            .map(|((star, _), _)| *star)
            .collect();
        let ships = state.fleets.ships.iter().filter(|s| {
            let design = e.designs.get(usize::from(s.design));
            s.owner == me
                && !s.gone
                && design.is_some_and(|d| d.mission < 7 && d.kind == HullKind::Star)
        });
        let (out_there, home): (Vec<_>, Vec<_>) = ships.partition(|s| s.task_force.is_some());
        let forces: Vec<_> = state
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me && t.active() && t.mission < 5)
            .collect();
        let away = forces
            .iter()
            .filter(|t| t.travel.is_some() || !mine.contains(&(t.star.0 as usize)));
        let attacking: Vec<_> = forces
            .iter()
            .filter(|t| t.duty.is_some_and(|d| d.kind == duty::ATTACK))
            .collect();
        let targets: BTreeSet<u32> = attacking
            .iter()
            .filter_map(|t| t.duty.map(|d| d.target.0))
            .collect();
        let transports = state.fleets.task_forces.iter();
        let transports = transports.filter(|t| t.owner == me && t.active() && t.mission == 5);
        let wars = state.empires.iter().filter(|o| {
            let r = state.diplomacy.relation(me, o.id);
            o.alive && r.is_some_and(|r| r.stance == Stance::War)
        });
        let changed = |f: &dyn Fn(&str, Option<&str>) -> bool| {
            before.map_or(0, |b| {
                b.iter()
                    .filter(|(at, was)| f(was, now.get(*at).map(String::as_str)))
                    .count()
            })
        };
        // Got from an empire it is not at war with: a trade, a gift or a planet in
        // revolt that joined it.
        let foes: Vec<String> = wars.clone().map(|o| called(state, o.id)).collect();
        let peaceful = before.map_or(0, |b| {
            let got = b.iter().filter(|(at, _)| now.get(*at) == Some(&name));
            got.filter(|(_, was)| **was != name && !foes.contains(was))
                .count()
        });
        let _ = writeln!(
            out,
            "{kind}\t{game}\t{die}\t{}\t{}\t{who}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{alive}\t{peaceful}",
            state.turn + 1,
            me.0,
            now.values().filter(|o| **o == name).count(),
            home.len(),
            out_there.len(),
            forces.len(),
            away.count(),
            attacking.len(),
            attacking.iter().filter(|t| t.fresh).count(),
            targets.len(),
            transports.count(),
            wars.count(),
            changed(&|was, is| was != name && is == Some(&name)),
            changed(&|was, is| was == name && is.is_some_and(|o| o != name)),
            changed(&|was, is| was == name && is.is_none()),
        );
    }
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn original_attacks() {
    let config = common::config();
    println!("{COLUMNS}");
    let mut before: Option<(String, Owners)> = None;
    for path in common::saves() {
        let game = path.parent().and_then(|p| p.file_name()).unwrap();
        let game = game.to_string_lossy().into_owned();
        let state = common::load(&path, &config);
        let last = before.as_ref().filter(|b| b.0 == game).map(|b| &b.1);
        print!("{}", lines("orig", &game, 0, &state, last));
        before = Some((game, owners(&state)));
    }
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn played_on() {
    let config = common::config();
    let from = std::env::var("MOO3_FROM").unwrap_or_else(|_| "30".into());
    let from: Vec<u32> = from.split(',').map(|v| v.parse().unwrap()).collect();
    let turns = number::<u32>("MOO3_TURNS", 70);
    println!("{COLUMNS}");
    let mut starts = Vec::new();
    for path in common::saves() {
        let game = path.parent().and_then(|p| p.file_name()).unwrap();
        let state = common::load(&path, &config);
        if from.contains(&(state.turn + 1)) {
            starts.push((game.to_string_lossy().into_owned(), state));
        }
    }
    let dice: u64 = number("MOO3_DICE", 6);
    let jobs: Vec<_> = starts
        .iter()
        .flat_map(|s| (0..dice).map(move |d| (s, d)))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<u32>("MOO3_THREADS", 6) {
            scope.spawn(|| {
                while let Some(((game, start), die)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let mut state = start.clone();
                    let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    state.seed = state.seed.wrapping_add(step);
                    let first = state.turn + 1;
                    for _ in 0..turns {
                        let before = owners(&state);
                        state.advance(&[]);
                        let game = format!("{game}@{first}");
                        print!("{}", lines("port", &game, *die, &state, Some(&before)));
                    }
                }
            });
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn new_games() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (config, races) = set_up(&key);
    let turns: u32 = number("MOO3_TURNS", 140);
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let games: u64 = number("MOO3_GAMES", 6);
    let computers: usize = number("MOO3_COMPUTERS", 8);
    let people: usize = number("MOO3_PEOPLE", 1);
    let idle = number("MOO3_IDLE", 0) == 1;
    let old = PastRules {
        homes_unmarked: true,
        technologies_only_traded: true,
        ..PastRules::default()
    };
    let jobs: Vec<_> = (first..first + games)
        .flat_map(|n| [("new", PastRules::default()), ("old", old)].map(|(k, p)| (n, k, p)))
        .collect();
    println!("{COLUMNS}");
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<u32>("MOO3_THREADS", 6) {
            scope.spawn(|| {
                while let Some(&(n, kind, past)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Far apart, as the clock's seeds are.
                    let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    let persons = vec![0; people];
                    let others = moo3_sim::start::computer_races(seed, &persons, computers, &races);
                    let mut empires: Vec<_> = persons
                        .iter()
                        .copied()
                        .chain(others)
                        .enumerate()
                        .map(|(i, race)| EmpireSetup {
                            name: String::new(),
                            controller: if i < people && idle {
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
                    let mut state = GameState::with_empires_by(seed, &config, &empires, past);
                    for e in state.empires.iter_mut().skip(1).take(people) {
                        e.auto_run = !idle;
                    }
                    while state.turn < turns && !state.victory.over() {
                        let before = owners(&state);
                        state.advance(&[]);
                        print!("{}", lines(kind, &n.to_string(), 0, &state, Some(&before)));
                    }
                }
            });
        }
    });
}
