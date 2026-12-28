//! Do the computers' treasuries grow as the original's do over many turns?
//! (plan row 7.4, `docs/plans/late-game-treasuries.md`)
//!
//! Measuring tool, ignored by default. It prints a tab separated line for
//! every empire of every save (`orig`), then plays the saves whose turns are
//! in `MOO3_FROM` (split by `,`) on for `MOO3_TURNS` turns with `MOO3_DICE`
//! dice and prints the same lines for the port (`port`), every
//! `MOO3_EVERY`th turn.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... MOO3_FROM=30 MOO3_TURNS=70 \
//!   cargo test -p moo3-sim --release --test treasury_growth -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_sim::{Controller, GameState};

/// Kind, turn played from, die, turn, empire, whose it is, treasury,
/// planets, gross product, taxes, the ten budget items' four grants,
/// tribute, maintenance.
fn lines(kind: &str, from: u32, die: u64, state: &GameState) -> String {
    let mut out = String::new();
    for e in state.empires.iter().filter(|e| e.alive) {
        let planets = || {
            let all = state.galaxy.systems.iter().flatten();
            all.flat_map(|s| &s.planets)
                .filter(|p| p.owner == Some(e.id))
        };
        let who = match (e.id.0, e.controller == Controller::Human) {
            (0, _) => "orions",
            (_, true) => "human",
            _ => "computer",
        };
        let gross: i64 = planets().map(|p| p.economy.gross_product).sum();
        let i = e.budget_items;
        let _ = writeln!(
            out,
            "{kind}\t{from}\t{die}\t{}\t{}\t{who}\t{}\t{}\t{gross}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            state.turn + 1,
            e.name.trim(),
            e.treasury,
            planets().count(),
            e.ledger.taxes,
            i[0],
            i[1],
            i[2],
            i[3],
            e.tribute_item,
            e.maintenance,
        );
    }
    out
}

fn number<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).map_or(or, |v| v.parse().ok().unwrap())
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn treasury_growth() {
    let config = common::config();
    let from = std::env::var("MOO3_FROM").unwrap_or_default();
    let from: Vec<u32> = from.split(',').filter_map(|t| t.parse().ok()).collect();
    let turns: u32 = number("MOO3_TURNS", 10);
    let every: u32 = number("MOO3_EVERY", 1);
    let dice: u64 = number("MOO3_DICE", 4);
    let first: u64 = number("MOO3_DICE_FROM", 0);
    let mut starts = Vec::new();
    for path in common::saves() {
        let state = common::load(&path, &config);
        print!("{}", lines("orig", 0, 0, &state));
        if from.contains(&(state.turn + 1)) {
            starts.push(state);
        }
    }
    let jobs: Vec<(&GameState, u64)> = starts
        .iter()
        .flat_map(|s| (first..first + dice).map(move |d| (s, d)))
        .collect();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()) {
            scope.spawn(|| {
                while let Some((start, die)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut state = (*start).clone();
                    let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    state.seed = state.seed.wrapping_add(step);
                    for n in 1..=turns {
                        state.advance(&[]);
                        if n % every == 0 || n == turns {
                            print!("{}", lines("port", start.turn + 1, *die, &state));
                        }
                    }
                }
            });
        }
    });
}
