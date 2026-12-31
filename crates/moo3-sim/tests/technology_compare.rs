//! Do the fields of study climb as in the original in games carried on from
//! its late saves? (plan row 7.4, `docs/plans/late-technology.md`)
//!
//! Measuring tools, ignored by default. `original` prints a tab separated
//! line for every empire in the original's saves under `MOO3_COMPARE_DIR`, a
//! folder a game. `on` plays its saves of turn `MOO3_FROM` on in the port to
//! turn `MOO3_TURNS` with `MOO3_DICE` dice each, changed in the save before it
//! loads, and prints the same every `MOO3_EVERY` turns. `one_turn` plays one
//! turn from every save whose next turn is there too, from turn `MOO3_FROM`.
//! All on `MOO3_THREADS` threads.
//!
//! `MOO3_IDLE=1` is for games the original played on from a loaded save with
//! auto-run switched on by hand: that ends with the turn, so a person who gives
//! no orders has the player's empire (`docs/plans/bombed-only-in-the-port.md`).
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... MOO3_FROM=150 MOO3_TURNS=200 \
//!   cargo test -p moo3-sim --release --test technology_compare -- --ignored --nocapture on
//! ```

#![allow(clippy::unwrap_used)]

mod common;
#[allow(dead_code)]
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_sim::{GalaxyConfig, GameState};
use new_game::number;

/// What a line holds, in order; then for each field its level, its points so
/// far, its slider and its points a turn.
const COLUMNS: &str = "kind\tgame\tdie\tturn\tempire\trace\tgross\tresearch\tlevels\tpoints\
    \tknown\toverrun\toverruns\tcost\trate\tdone\tfields";

/// `f(i)` for every job, on `MOO3_THREADS` threads.
fn share(jobs: usize, f: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<usize>("MOO3_THREADS", 6).min(jobs) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= jobs {
                    break;
                }
                f(i);
            });
        }
    });
}

fn game(path: &std::path::Path) -> String {
    let dir = path.parent().and_then(|p| p.file_name()).unwrap();
    dir.to_string_lossy().into_owned()
}

fn lines(kind: &str, game: &str, die: u64, state: &GameState) -> String {
    let mut out = String::new();
    for e in state.empires.iter().filter(|e| e.alive) {
        let planets = state.galaxy.systems.iter().flatten();
        let planets = planets.flat_map(|s| &s.planets);
        let gross: i64 = planets
            .filter(|p| p.owner == Some(e.id))
            .map(|p| p.economy.gross_product)
            .sum();
        let f = &e.tech.fields;
        let projects = || e.tech.apps.iter().filter_map(|a| a.project);
        let known = || projects().filter(|p| p.state == moo3_sim::projects::state::COMPLETE);
        let open = || projects().filter(|p| p.rate > 0);
        let _ = write!(
            out,
            "{kind}\t{game}\t{die}\t{}\t{}\t{}\t{gross}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t",
            state.turn + 1,
            e.id.0,
            e.race,
            e.research,
            f.iter().map(|f| i64::from(f.level)).sum::<i64>(),
            f.iter().map(|f| f.points).sum::<i64>(),
            known().count(),
            known().map(|p| p.overrun_total).sum::<i64>(),
            projects().map(|p| i64::from(p.overruns)).sum::<i64>(),
            open().map(|p| p.cost).sum::<i64>(),
            open().map(|p| p.rate).sum::<i64>(),
            open().map(|p| p.points).sum::<i64>(),
        );
        for f in f {
            let _ = write!(
                out,
                "{}:{}:{}:{} ",
                f.level, f.points, f.slider, f.allocation
            );
        }
        out.push('\n');
    }
    out
}

fn turn_in_name(path: &std::path::Path) -> u32 {
    let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
    let digits: String = stem
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect();
    digits
        .chars()
        .rev()
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// The saves, less those of the wrong turn by their name.
fn wanted(keep: impl Fn(u32) -> bool) -> (GalaxyConfig, Vec<PathBuf>) {
    let mut saves = common::saves();
    saves.retain(|p| keep(turn_in_name(p)));
    println!("{COLUMNS}");
    (common::config(), saves)
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn original() {
    let (config, saves) = wanted(|t| t >= number("MOO3_FROM", 1));
    share(saves.len(), |i| {
        let state = common::load_auto_run(&saves[i], &config);
        print!("{}", lines("orig", &game(&saves[i]), 0, &state));
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn on() {
    let from: u32 = number("MOO3_FROM", 150);
    let (turns, every): (u32, u32) = (number("MOO3_TURNS", from + 50), number("MOO3_EVERY", 25));
    let idle = number("MOO3_IDLE", 0) == 1;
    let dice: usize = number("MOO3_DICE", 4);
    let (config, saves) = wanted(|t| t == from);
    share(saves.len() * dice, |n| {
        let (path, die) = (&saves[n / dice], (n % dice) as u64);
        let mut state = common::load_with_dice(path, &config, die, idle);
        while state.turn + 1 < turns && !state.victory.over() {
            state.advance(&[]);
            if (state.turn + 1) % every == 0 || state.turn + 1 == turns {
                print!("{}", lines("on", &game(path), die, &state));
            }
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn one_turn() {
    let idle = number("MOO3_IDLE", 0) == 1;
    let dice: usize = number("MOO3_DICE", 3);
    let (from, every) = (number("MOO3_FROM", 1), number("MOO3_EVERY", 1));
    let (config, saves) = wanted(|t| t >= from);
    let there: BTreeSet<(PathBuf, u32)> = saves
        .iter()
        .map(|p| (p.parent().unwrap().to_path_buf(), turn_in_name(p)))
        .collect();
    let has = |p: &PathBuf, t: u32| there.contains(&(p.parent().unwrap().to_path_buf(), t));
    let (mut starts, mut all) = (Vec::new(), BTreeSet::new());
    for p in &saves {
        let t = turn_in_name(p);
        if t % every == 0 && has(p, t + 1) {
            starts.push(p);
            all.extend([(p.parent().unwrap(), t), (p.parent().unwrap(), t + 1)]);
        }
    }
    let read: Vec<_> = saves
        .iter()
        .filter(|p| all.contains(&(p.parent().unwrap(), turn_in_name(p))))
        .collect();
    share(read.len(), |i| {
        let state = common::load_with_dice(read[i], &config, 0, idle);
        print!("{}", lines("orig", &game(read[i]), 0, &state));
    });
    share(starts.len() * dice, |n| {
        let (path, die) = (starts[n / dice], (n % dice) as u64);
        let mut state = common::load_with_dice(path, &config, die, idle);
        state.advance(&[]);
        print!("{}", lines("port", &game(path), die, &state));
    });
}
