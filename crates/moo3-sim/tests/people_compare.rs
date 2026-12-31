//! Do an empire's people grow, move, settle and die as in the original, turn
//! by turn? (plan row 7.4, `docs/plans/auto-run-people.md`)
//!
//! A measuring tool, ignored by default. `one_turn` plays each of the
//! original's saves under `MOO3_COMPARE_DIR` on by one turn, `MOO3_DICE`
//! times, and prints a tab separated line for every empire: its people by
//! what changed them, in the original's next save and in the port. The
//! player's empire is played by the computer (auto-run). `MOO3_EVERY=4` takes every fourth turn.

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use moo3_core::EmpireId;
use moo3_sim::{Controller, GameState};

const COLUMNS: &str = "kind\tgame\tdie\tturn\tempire\tauto\tpeople\tplanets\tgrown\tarrived\tleft\
    \tother\tsettled\ttaken\tlost\tregions\tproduct";

/// Whose each planet is, and its people.
type Held = BTreeMap<(usize, usize), (Option<EmpireId>, f64)>;

fn held(state: &GameState) -> Held {
    let mut out = Held::new();
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        for (at, p) in system.iter().flat_map(|s| &s.planets).enumerate() {
            let people = p.body.regions.iter().map(|r| r.population.to_f64()).sum();
            out.insert((star, at), (p.owner, people));
        }
    }
    out
}

fn lines(kind: &str, game: &str, die: u64, state: &GameState, was: &Held) -> String {
    let mut out = String::new();
    let now = held(state);
    for e in state.empires.iter().filter(|e| e.alive && e.id.0 > 0) {
        let me = Some(e.id);
        // Grown, arrived, left and the rest on planets kept; then planets
        // settled, taken from others and lost.
        let mut sums = [0.0; 7];
        let (mut people, mut planets, mut regions, mut product) = (0.0, 0, 0, 0);
        for (star, system) in state.galaxy.systems.iter().enumerate() {
            for (at, p) in system.iter().flat_map(|s| &s.planets).enumerate() {
                let (owner, before) = was[&(star, at)];
                let after = now[&(star, at)].1;
                if p.owner == me {
                    people += after;
                    planets += 1;
                    product += p.economy.gross_product;
                    regions += p
                        .body
                        .regions
                        .iter()
                        .filter(|r| r.population.to_f64() > 0.0)
                        .count();
                }
                match (owner == me, p.owner == me) {
                    (true, true) => {
                        let m = &p.moves;
                        let (g, a, l) = (m.growth.to_f64(), m.arrived.to_f64(), m.left.to_f64());
                        sums[0] += g;
                        sums[1] += a;
                        sums[2] += l;
                        sums[3] += after - before - g - a + l;
                    }
                    (false, true) => sums[if owner.is_none() { 4 } else { 5 }] += after,
                    (true, false) => sums[6] += before,
                    _ => {}
                }
            }
        }
        let auto = u8::from(e.auto_run || e.controller == Controller::Human);
        let _ = write!(
            out,
            "{kind}\t{game}\t{die}\t{}\t{}\t{auto}\t{people:.4}\t{planets}",
            state.turn + 1,
            e.id.0,
        );
        for s in sums {
            let _ = write!(out, "\t{s:.4}");
        }
        let _ = writeln!(out, "\t{regions}\t{product}");
    }
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn one_turn() {
    let config = common::config();
    let number = |name: &str, or: u64| std::env::var(name).map_or(or, |v| v.parse().unwrap());
    let (dice, every) = (number("MOO3_DICE", 1), number("MOO3_EVERY", 1));
    println!("{COLUMNS}");
    common::each_turn(&common::saves(), &config, |t| {
        if u64::from(t.a.turn) % every != 0 {
            return;
        }
        let game = std::path::Path::new(&t.file).parent().unwrap();
        let game = game.file_name().unwrap().to_string_lossy().into_owned();
        let was = held(&t.a);
        let mut out = lines("orig", &game, 0, &t.b, &was);
        let start = common::load_auto_run(std::path::Path::new(&t.file), &config);
        for die in 0..dice {
            let mut state = start.clone();
            state.seed = state
                .seed
                .wrapping_add(die.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            state.advance(&[]);
            out += &lines("port", &game, die, &state, &was);
        }
        print!("{out}");
    });
}
