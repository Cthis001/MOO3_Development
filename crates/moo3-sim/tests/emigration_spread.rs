//! How many people leave each planet for others in one turn, over many rolls
//! of the port's dice, beside the original's own next save
//! (`docs/plans/emigration-spread.md`): a measuring tool.
//!
//! `MOO3_INSTALL_DIR=... EMIGRATION_DIRS="game1;game2" SEEDS=40 OUT=out.tsv
//! cargo test --release -p moo3-sim --test emigration_spread -- --ignored
//! --nocapture`
//!
//! Each folder holds saves of one game; two a turn apart are a pair.

#![allow(clippy::unwrap_used)]

mod common;

use moo3_core::Fixed;
use moo3_sim::system::Planet;
use moo3_sim::{Controller, GameState};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// `f` of every item, on half the machine's threads, in order.
fn spread<A: Sync, T: Send>(items: &[A], f: impl Fn(&A) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let (f, next) = (&f, &next);
        let work = move || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = items.get(i) else {
                    return mine;
                };
                mine.push((i, f(item)));
            }
        };
        let hands: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

fn planets(s: &GameState) -> impl Iterator<Item = (usize, &Planet)> {
    let systems = s.galaxy.systems.iter().enumerate();
    systems.flat_map(|(i, sys)| {
        sys.iter()
            .flat_map(move |y| y.planets.iter().map(move |p| (i, p)))
    })
}

fn people(p: &Planet) -> f64 {
    p.body.regions.iter().map(|r| r.population.to_f64()).sum()
}

fn saves(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path());
    let mut out: Vec<_> = entries
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gam")))
        .collect();
    out.sort();
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and EMIGRATION_DIRS"]
fn who_leaves_beside_the_original() {
    let Ok(dirs) = std::env::var("EMIGRATION_DIRS") else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and EMIGRATION_DIRS");
        return;
    };
    let seeds: u64 = std::env::var("SEEDS").map_or(40, |s| s.parse().unwrap());
    let config = common::config();
    let mut pairs = Vec::new();
    for dir in dirs.split(';') {
        let states = spread(&saves(Path::new(dir)), |p| common::load(p, &config));
        for a in &states {
            if let Some(b) = states.iter().find(|b| b.turn == a.turn + 1) {
                pairs.push((dir.to_owned(), a.clone(), b.clone()));
            }
        }
    }
    let jobs: Vec<(usize, u64)> = (0..pairs.len())
        .flat_map(|p| (0..seeds).map(move |s| (p, s)))
        .collect();
    let runs = spread(&jobs, |&(p, seed)| {
        let mut s = pairs[p].1.clone();
        s.seed = s
            .seed
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        s.advance(&[]);
        let one =
            planets(&s).map(|(_, p)| (p.owner, p.moves.left, p.moves.growth, p.moves.arrived));
        one.collect::<Vec<_>>()
    });
    let mut out = String::from(
        "set\tturn\tplanet\tempire\tperson\tpeople\tregions\tunrest\tmark\tgrowth\tport_growth\tarrived\tport_arrived\toriginal\tport\n",
    );
    for (n, (dir, a, b)) in pairs.iter().enumerate() {
        let after: Vec<_> = planets(b).collect();
        for (i, (star, was)) in planets(a).enumerate() {
            let q = after[i].1;
            let Some(owner) = was.owner.filter(|&o| q.owner == Some(o)) else {
                continue;
            };
            let Some(e) = a.empire(owner) else {
                continue;
            };
            let mine = &runs[n * seeds as usize..(n + 1) * seeds as usize];
            let kept: Vec<(Fixed, Fixed, Fixed)> = mine
                .iter()
                .filter(|r| r[i].0 == Some(owner))
                .map(|r| (r[i].1, r[i].2, r[i].3))
                .collect();
            if kept.is_empty() {
                continue;
            }
            let mean = |f: fn(&(Fixed, Fixed, Fixed)) -> Fixed| {
                kept.iter().map(|k| f(k).to_f64()).sum::<f64>() / kept.len() as f64
            };
            let (grew, came) = (mean(|k| k.1), mean(|k| k.2));
            let port: Vec<_> = kept
                .iter()
                .map(|k| format!("{:.4}", k.0.to_f64()))
                .collect();
            writeln!(
                out,
                "{dir}\t{}\t{} {}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.4}\t{grew:.4}\t{:.4}\t{came:.4}\t{:.4}\t{}",
                a.turn + 1,
                a.galaxy.names[star],
                was.orbit,
                e.name,
                e.controller == Controller::Human,
                people(was),
                was.body
                    .regions
                    .iter()
                    .filter(|r| r.population > Fixed::ZERO)
                    .count(),
                was.worst_unrest(),
                was.migration_targets >> owner.0 & 1,
                q.moves.growth.to_f64(),
                q.moves.arrived.to_f64(),
                q.moves.left.to_f64(),
                port.join(" "),
            )
            .unwrap();
        }
    }
    let path = std::env::var("OUT").unwrap_or_else(|_| "emigration.tsv".into());
    std::fs::write(&path, out).unwrap();
    println!("{} pairs, {seeds} dice each: {path}", pairs.len());
}
