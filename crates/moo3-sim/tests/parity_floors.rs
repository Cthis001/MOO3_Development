//! Fails when the port matches less of the original's own saves than it did
//! (plan row 7.4). For each set of saves, every save is played one turn with
//! no orders over several dice, and the figures that come out as the
//! original's next save has them are counted (`common`): empires' and
//! planets' money, taxes and unrest, trade, battles and landings. The mean
//! over the dice must not be under the floors in `tests/floors/<set>.tsv`.
//!
//! The saves are not in the repository, so without them each test says that
//! it was skipped and passes. How to run it and raise a floor:
//! `docs/parity/floors.md`.

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use common::Counts;

/// How many dice each turn is played with; the first is the save's own.
const DICE: u64 = 8;

/// How many when the floors are set: how far the dice move a count is
/// judged from these, and eight are too few for that.
const DICE_TO_SET: u64 = 32;

/// Says it past the test harness, which keeps a passing test's prints.
fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

fn mean(of: &[f64]) -> f64 {
    of.iter().sum::<f64>() / of.len() as f64
}

/// How far under the mean of these dice the mean of [`DICE`] others may fall
/// by chance: four standard errors of the difference of the two, as over a
/// hundred figures are looked at each time. None for a figure no dice move.
fn by_chance(of: &[f64]) -> f64 {
    let (n, m) = (of.len() as f64, mean(of));
    let spread = of.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0);
    4.0 * (spread * (1.0 / n + 1.0 / DICE as f64)).sqrt()
}

/// One line of a floors file.
#[derive(Clone, Copy)]
struct Floor {
    floor: f64,
    /// The mean match and the mean compared when the floor was set.
    mean: f64,
    of: f64,
}

impl Floor {
    /// Whether `now` is as far above the mean the floor was set at as the
    /// floor is under it: a gain, not luck.
    fn beaten_by(&self, now: &Floor) -> bool {
        now.mean > 2.0 * self.mean - self.floor + 0.001
    }
}

/// A floors file: the saves it was measured on, and its figures.
struct Floors {
    saves: String,
    figures: BTreeMap<String, Floor>,
}

impl Floors {
    fn read(text: &str) -> Floors {
        let mut lines = text.lines().filter(|l| !l.starts_with('#'));
        let saves = lines.next().unwrap().to_owned();
        let figures = lines
            .map(|l| {
                let part: Vec<&str> = l.split('\t').collect();
                let n = |i: usize| part[i].parse().unwrap();
                let (floor, mean, of) = (n(1), n(2), n(3));
                (part[0].to_owned(), Floor { floor, mean, of })
            })
            .collect();
        Floors { saves, figures }
    }

    fn write(&self) -> String {
        let mut out = String::from(
            "# Floors of `parity_floors`; docs/parity/floors.md says how to raise one.\n\
             # The saves measured, then: figure, floor, mean match, mean compared.\n",
        );
        let _ = writeln!(out, "{}", self.saves);
        for (name, f) in &self.figures {
            let _ = writeln!(out, "{name}\t{:.3}\t{:.3}\t{:.3}", f.floor, f.mean, f.of);
        }
        out
    }
}

/// Plays the set of saves in `folder` (under `MOO3_PARITY_DIR`) and sets it
/// against its floors, or raises them with `MOO3_PARITY_RAISE`.
fn check(set: &str, folder: &str) {
    let (Ok(root), Ok(_)) = (
        std::env::var("MOO3_PARITY_DIR"),
        std::env::var("MOO3_INSTALL_DIR"),
    ) else {
        say(&format!(
            "skipped: parity floors, {set}: MOO3_PARITY_DIR (the original's saves) and MOO3_INSTALL_DIR are not both set"
        ));
        return;
    };
    let saves = common::saves_under(vec![Path::new(&root).join(folder)]);
    let bytes: u64 = saves.iter().map(|p| p.metadata().unwrap().len()).sum();
    let have = format!("{} saves, {bytes} bytes", saves.len());
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/floors/{set}.tsv"));
    let old = std::fs::read_to_string(&file)
        .map(|t| Floors::read(&t))
        .ok();
    let raise = std::env::var("MOO3_PARITY_RAISE").is_ok();
    assert!(raise || old.is_some(), "{} is missing", file.display());
    if let Some(old) = old.as_ref().filter(|o| o.saves != have) {
        say(&format!(
            "skipped: parity floors, {set}: {root}/{folder} holds {have}; the floors are for {}",
            old.saves
        ));
        return;
    }

    // Other dice than the floors' own, to see how far chance goes.
    let from: u64 = std::env::var("MOO3_PARITY_DICE_FROM").map_or(0, |v| v.parse().unwrap());
    let dice = from..from + if raise { DICE_TO_SET } else { DICE };
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        // No dice are in the sizes, and those without the star sets only
        // show what the sets are worth.
        let mut fixed = Counts::default();
        common::figures::trade_sizes(turn, &mut fixed, &mut Vec::new());
        fixed.0.remove("trade size, no star sets");
        let play = |die: u64| {
            let (mut counts, mut told) = (fixed.clone(), Vec::new());
            let mut played = turn.a.clone();
            let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            played.seed = played.seed.wrapping_add(step);
            let report = played.advance(&[]);
            let (c, t) = (&mut counts, &mut told);
            common::figures::empires(turn, &played, c, &mut Counts::default(), t);
            common::figures::unrest(&played, &turn.b, c, t);
            common::figures::planet_money(&played, &turn.b, c);
            common::figures::star_sets(turn, &played, c, t);
            common::battles::battles(turn, &played, &report, c, t);
            common::landings::landings(turn, &played, c, t);
            counts
        };
        dice.clone().map(play).collect::<Vec<_>>()
    });
    let mut dice = vec![Counts::default(); dice.count()];
    for turn in &turns {
        for (all, counts) in dice.iter_mut().zip(turn) {
            all.join(counts);
        }
    }
    let mut names: Vec<&String> = dice.iter().flat_map(|d| d.0.keys()).collect();
    names.sort_unstable();
    names.dedup();
    let mut now: BTreeMap<String, Floor> = BTreeMap::new();
    for name in names {
        let same: Vec<f64> = dice.iter().map(|d| f64::from(d.get(name).0)).collect();
        let of: Vec<f64> = dice.iter().map(|d| f64::from(d.get(name).1)).collect();
        let (mean, of) = (mean(&same), mean(&of));
        // Under nought for a count near it, so that `beaten_by` still
        // knows how far chance goes.
        let floor = mean - by_chance(&same);
        now.insert(name.clone(), Floor { floor, mean, of });
    }

    let was = old.map(|o| o.figures).unwrap_or_default();
    let (mut table, mut dropped) = (String::new(), Vec::new());
    let mut all: Vec<&String> = was.keys().chain(now.keys()).collect();
    all.sort_unstable();
    all.dedup();
    for name in all {
        let none = Floor {
            floor: 0.0,
            mean: 0.0,
            of: 0.0,
        };
        let n = now.get(name).copied().unwrap_or(none);
        let line = match was.get(name) {
            // The file keeps three decimals.
            Some(w) if n.mean < w.floor - 0.001 => {
                let line = format!(
                    "{name}: {:.2} of {:.0}, under its floor of {:.2} ({:.2} of {:.0} when set)",
                    n.mean, n.of, w.floor, w.mean, w.of
                );
                dropped.push(format!("  {line}"));
                format!("{line}  DROPPED")
            }
            Some(w) => {
                let up = if w.beaten_by(&n) {
                    "  can be raised"
                } else {
                    ""
                };
                format!(
                    "{name}: {:.2} of {:.0}, floor {:.2}{up}",
                    n.mean, n.of, w.floor
                )
            }
            None => format!("{name}: {:.2} of {:.0}, no floor yet", n.mean, n.of),
        };
        let _ = writeln!(table, "  {line}");
    }
    println!(
        "{set}, {} turns, {} dice each:\n{table}",
        turns.len(),
        dice.len()
    );
    if raise {
        let mut figures = was;
        for (name, n) in now {
            let f = figures.entry(name).or_insert(n);
            if f.beaten_by(&n) {
                *f = n;
            }
        }
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            Floors {
                saves: have,
                figures,
            }
            .write(),
        )
        .unwrap();
    }
    assert!(
        dropped.is_empty(),
        "{set}: the port matches less of the original's saves than it did (mean of {} dice):\n{}",
        dice.len(),
        dropped.join("\n")
    );
}

/// Turns 6 to 10 of a Human game.
#[test]
fn early_turns_match_as_many() {
    check("early", "savegames_backup/AutoSaveHistory");
}

/// Turns 1 to 5 of a game over the network.
#[test]
fn a_lan_game_matches_as_many() {
    check("lan", "savegames_backup/LanGame_2026-12-17");
}

/// Turns 30 to 100 of the original's own game.
#[test]
fn a_long_game_matches_as_many() {
    check("long", "longrun");
}

/// Turns 196 to 200 of a Klackon game.
#[test]
fn late_turns_match_as_many() {
    check("late", "saves_install_2026-12-23/AutoSaveHistory");
}

#[test]
fn floors_files_read_back() {
    let text = "# told\n5 saves, 9 bytes\nempire gross\t2.500\t3.000\t4.000\n";
    let read = Floors::read(text);
    assert_eq!(read.saves, "5 saves, 9 bytes");
    let again = Floors::read(&read.write());
    let f = again.figures["empire gross"];
    assert_eq!(
        (again.saves, f.floor, f.mean, f.of),
        (read.saves, 2.5, 3.0, 4.0)
    );
}

/// Turns 241 to 251 of a game the original played under auto-run, where ports
/// trade over several jumps and through a wormhole.
#[test]
fn turns_after_200_match_as_many() {
    check("turn250", "floors_late");
}
