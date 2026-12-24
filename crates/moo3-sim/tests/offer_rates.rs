//! How often computer empires write to the others, against the original's
//! saves (`docs/plans/computer-offer-rate.md`).
//!
//! It loads the save named by `MOO3_OFFER_SAVE`, plays it on over several
//! seeds with every empire played by the computer except the save's own
//! player, who gives no orders, and prints the messages sent per ordered
//! pair of empires in contact per turn, by kind. As in the count from the
//! original's saves, a pair counts at most once a turn, answers do not
//! count, and the New Orions and the player are receivers only.
//!
//! A measuring tool, not a test: it asserts nothing.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_OFFER_SAVE=x.gam MOO3_OFFER_TURNS=70 MOO3_OFFER_SEEDS=4 \
//!   cargo test -p moo3-sim --release --test offer_rates -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use moo3_sim::command::{Command, Issuer};
use moo3_sim::diplomacy::Stance;
use moo3_sim::empire::{Controller, NEW_ORIONS};
use moo3_sim::GameState;

const NAMES: [&str; 5] = ["pronounce", "peace", "treaty", "trade", "exchange"];

fn group(kind: u8) -> usize {
    match kind {
        16..=20 => 1,
        21..=24 => 2,
        25..=30 => 3,
        31..=33 => 4,
        _ => 0,
    }
}

/// Pair-turns, messages by group, wars begun and pair-turns not at war.
#[derive(Default, Clone, Copy)]
struct Count {
    pairs: u32,
    sent: [u32; 5],
    wars: u32,
    peaceful: u32,
}

impl Count {
    fn add(&mut self, o: &Count) {
        self.pairs += o.pairs;
        self.wars += o.wars;
        self.peaceful += o.peaceful;
        for (a, b) in self.sent.iter_mut().zip(o.sent) {
            *a += b;
        }
    }

    fn line(&self, name: &str) {
        let total: u32 = self.sent.iter().sum();
        let rate = |n: u32, of: u32| f64::from(n) / f64::from(of.max(1));
        let kinds: Vec<String> = NAMES
            .iter()
            .zip(self.sent)
            .map(|(n, v)| format!("{n} {v} ({:.4})", rate(v, self.pairs)))
            .collect();
        println!(
            "{name}: pair-turns {}, sent {total}, rate {:.4}; {}; wars {} of {} ({:.4})",
            self.pairs,
            rate(total, self.pairs),
            kinds.join(", "),
            self.wars,
            self.peaceful,
            rate(self.wars, self.peaceful),
        );
    }
}

fn play(mut state: GameState, turns: u32) -> Count {
    let mut count = Count::default();
    for _ in 0..turns {
        let computer = |s: &GameState, id| {
            id != NEW_ORIONS
                && s.empires
                    .iter()
                    .any(|e| e.id == id && e.alive && e.controller == Controller::Ai)
        };
        let mut pairs = BTreeSet::new();
        let mut peaceful = Vec::new();
        for r in state.diplomacy.relations.iter().filter(|r| r.contact != 0) {
            let (a, b) = r.empires;
            for (from, to) in [(a, b), (b, a)] {
                let there = state.empires.iter().any(|e| e.id == to && e.alive);
                if computer(&state, from) && there {
                    pairs.insert((from.0, to.0));
                }
            }
            if r.stance != Stance::War {
                peaceful.push(r.empires);
            }
        }
        let report = state.advance(&[]);
        let mut seen = BTreeSet::new();
        for (issuer, c) in &report.applied {
            let Issuer::Empire(from) = *issuer else {
                continue;
            };
            let (to, kind) = match c {
                Command::SendMessage { to, kind, .. } | Command::SendOffer { to, kind, .. } => {
                    (*to, *kind)
                }
                Command::CallAlly { to, .. } => (*to, 24),
                _ => continue,
            };
            if pairs.contains(&(from.0, to.0)) && seen.insert((from.0, to.0)) {
                count.sent[group(kind)] += 1;
            }
        }
        count.pairs += pairs.len() as u32;
        count.peaceful += peaceful.len() as u32;
        for (a, b) in peaceful {
            let r = state.diplomacy.relation(a, b);
            count.wars += u32::from(r.is_some_and(|r| r.stance == Stance::War));
        }
    }
    count
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and MOO3_OFFER_SAVE; run with --ignored --nocapture"]
fn messages_sent_by_computers() {
    let number = |name: &str, or: u32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(or)
    };
    let (Ok(path), Some(install)) = (
        std::env::var("MOO3_OFFER_SAVE"),
        moo3_data::install::Install::from_env(),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and MOO3_OFFER_SAVE");
        return;
    };
    let install = install.unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let data = std::fs::read(&path).unwrap();
    let first = GameState::from_original(&data, &path, &config).unwrap();
    let (turns, seeds) = (
        number("MOO3_OFFER_TURNS", 70),
        number("MOO3_OFFER_SEEDS", 4),
    );
    println!(
        "{path}: turn {}, {turns} turns, {seeds} seeds",
        first.turn + 1
    );
    let mut all = Count::default();
    // One thread a seed.
    let counts: Vec<Count> = std::thread::scope(|scope| {
        let games: Vec<_> = (0..seeds)
            .map(|seed| {
                let mut state = first.clone();
                // Seed 0 keeps the save's own dice.
                state.seed ^= u64::from(seed).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                scope.spawn(move || play(state, turns))
            })
            .collect();
        games.into_iter().map(|g| g.join().unwrap()).collect()
    });
    for (seed, count) in counts.iter().enumerate() {
        count.line(&format!("seed {seed}"));
        all.add(count);
    }
    all.line("all");
}
