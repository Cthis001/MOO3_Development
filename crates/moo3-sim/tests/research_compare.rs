//! Where do an empire's research points come from, and do they come as in the
//! original? (plan row 7.4, `docs/plans/late-research-points.md`)
//!
//! Measuring tool, ignored by default. `one_turn` plays one turn from every save
//! under `MOO3_COMPARE_DIR` (a folder a game) whose next turn is there too, from
//! turn `MOO3_FROM` on, with `MOO3_DICE` dice changed in the save before it loads.
//! It prints a tab separated line for every empire (`E`) and, with
//! `MOO3_PLANETS=1`, for every planet that has research (`P`), of the original's
//! next save and of the port's turn. `MOO3_ONLY` keeps the saves whose path holds
//! one of its parts, split by `;`.
//!
//! `MOO3_IDLE=1` is for games the original played on from a loaded save with
//! auto-run switched on by hand: that ends with the turn, so a person who gives
//! no orders has the player's empire (`docs/plans/bombed-only-in-the-port.md`).
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... MOO3_FROM=200 \
//!   cargo test -p moo3-sim --release --test research_compare -- --ignored --nocapture one_turn
//! ```

#![allow(clippy::unwrap_used)]

mod common;
#[allow(dead_code)]
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_core::Fixed;
use moo3_sim::economy::AreaKind;
use moo3_sim::empire::ADDITIONAL_RESEARCH;
use moo3_sim::modifiers::Tag;
use moo3_sim::GameState;
use new_game::number;

/// `research` is `bought` + `extra` + `ruins` + `brought`. `gross` to `money` are sums over the
/// empire's planets; `areas` counts research areas, `built` buildings in them, and `leaders`
/// what leaders add to research.
const EMPIRES: &str = "E\tkind\tgame\tdie\tturn\tempire\trace\tresearch\tbought\textra\truins\
    \tbrought\tplanets\tgross\tpeople\tcapacity\tareas\tbuilt\tbalance\tincome\tgranted\tshare\
    \tlevel\titem\ttreasury\tlevels\tleaders\tcrew";
const PLANETS: &str = "P\tkind\tgame\tdie\tturn\tempire\tstar\torbit\tbought\tcapacity\tgross\
    \tpeople\tbalance\tincome\tgranted\tshares\tupkeep\tgift\tunrest\tinfra\tareas\tbuilt\tmade";

fn lines(kind: &str, game: &str, die: u64, state: &GameState, planets: bool) -> String {
    let mut out = String::new();
    let turn = state.turn + 1;
    for e in state.empires.iter().filter(|e| e.alive) {
        let mods = state.empire_modifiers(e.id);
        let add = |tag: &str| mods.add(Tag::new(tag));
        let ruins = add("AddReseE").trunc();
        let mut sum = [0_i64; 12];
        let systems = state.galaxy.systems.iter().enumerate();
        let mine = systems.flat_map(|(s, y)| {
            y.iter()
                .flat_map(move |y| y.planets.iter().map(move |p| (s, p)))
        });
        for (star, p) in mine.filter(|(_, p)| p.owner == Some(e.id)) {
            let (b, l) = (&p.budget, &p.economy);
            let mut areas = 0;
            let (mut built, mut made) = (String::new(), 0.0);
            let mut count = 0;
            for r in &p.body.regions {
                for (slot, _) in r
                    .areas
                    .0
                    .iter()
                    .enumerate()
                    .filter(|(_, k)| **k == Some(AreaKind::Research))
                {
                    areas += 1;
                    made += r.kept[slot].made.raw() as f64 / f64::from(1 << 16);
                    for t in &r.area_buildings[slot] {
                        count += 1;
                        let _ = write!(built, "{t:?},");
                    }
                }
            }
            let people: i64 = p.body.regions.iter().map(|r| r.population.raw()).sum();
            for (s, v) in sum.iter_mut().zip([
                b.research_points,
                1,
                l.gross_product,
                people,
                l.research.trunc(),
                areas,
                count,
                b.balance,
                b.income,
                b.granted,
                i64::from(b.shares[moo3_sim::spending::RESEARCH]),
                0,
            ]) {
                *s += v;
            }
            if planets && (b.research_points > 0 || l.research.raw() > 0) {
                let each = |f: &dyn Fn(&moo3_sim::system::Region) -> i64| {
                    let v: Vec<_> = p.body.regions.iter().map(|r| f(r).to_string()).collect();
                    v.join(",")
                };
                let _ = writeln!(
                    out,
                    "P\t{kind}\t{game}\t{die}\t{turn}\t{}\t{star}\t{}\t{}\t{}\t{}\t{people}\t{}\t{}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{areas}\t{built}\t{made:.2}",
                    e.id.0,
                    p.orbit,
                    b.research_points,
                    l.research.raw(),
                    l.gross_product,
                    b.balance,
                    b.income,
                    b.granted,
                    b.shares,
                    b.upkeep,
                    b.gift,
                    each(&|r| i64::from(r.unrest_state)),
                    each(&|r| r.infrastructure.raw()),
                );
            }
        }
        let [bought, n, gross, people, capacity, areas, built, balance, income, granted, share, _] =
            sum;
        let _ = writeln!(
            out,
            "E\t{kind}\t{game}\t{die}\t{turn}\t{}\t{}\t{}\t{bought}\t{}\t{ruins}\t{}\t{n}\t{gross}\t{people}\t{capacity}\t{areas}\t{built}\t{balance}\t{income}\t{granted}\t{share}\t{}\t{}\t{}\t{}\t{}\t{:?}",
            e.id.0,
            e.race,
            e.research,
            e.research - bought - ruins - e.research_brought,
            e.research_brought,
            add("OverRsch").raw(),
            e.budget_items[ADDITIONAL_RESEARCH],
            e.treasury,
            e.tech.fields.iter().map(|f| i64::from(f.level)).sum::<i64>(),
            add("ReseaEff").raw(),
            e.leader_effects.len(),
        );
    }
    out
}

fn turn_in_name(path: &Path) -> u32 {
    let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
    let digits = stem.trim_start_matches(|c: char| !c.is_ascii_digit());
    digits.parse().unwrap_or(0)
}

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

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn one_turn() {
    let idle = number("MOO3_IDLE", 0) == 1;
    let dice: usize = number("MOO3_DICE", 3);
    let (from, to) = (number("MOO3_FROM", 1), number("MOO3_TO", u32::MAX));
    let (every, planets) = (number("MOO3_EVERY", 1), number("MOO3_PLANETS", 0) != 0);
    let only = std::env::var("MOO3_ONLY").unwrap_or_default();
    let config = common::config();
    let mut saves = common::saves();
    saves.retain(|p| {
        let path = p.to_string_lossy().replace('\\', "/");
        (from..=to).contains(&turn_in_name(p)) && only.split(';').any(|o| path.contains(o))
    });
    let there: BTreeSet<PathBuf> = saves.iter().cloned().collect();
    let next = |p: &Path| {
        let (stem, t) = (p.file_stem().unwrap().to_string_lossy(), turn_in_name(p));
        let head = stem
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .to_owned();
        let next = p.with_file_name(format!("{head}{:05}.gam", t + 1));
        (t % every == 0 && there.contains(&next)).then_some(next)
    };
    let starts: Vec<_> = saves.iter().filter_map(|p| Some((p, next(p)?))).collect();
    println!("{EMPIRES}\n{PLANETS}");
    let game = |p: &Path| {
        let dir = p.parent().and_then(|p| p.file_name()).unwrap();
        dir.to_string_lossy().into_owned()
    };
    share(starts.len() * (dice + 1), |n| {
        let ((path, next), die) = (&starts[n / (dice + 1)], (n % (dice + 1)) as u64);
        if die == 0 {
            let state = common::load_with_dice(next, &config, 0, idle);
            print!("{}", lines("orig", &game(path), 0, &state, planets));
        } else {
            let mut state = common::load_with_dice(path, &config, die - 1, idle);
            state.advance(&[]);
            print!("{}", lines("port", &game(path), die - 1, &state, planets));
        }
    });
}

/// The empire's research capacity in the original's saves (`+0x118`), less
/// the sum over its planets, against what the regions its systems list
/// besides them make there: their research areas' last output and their
/// people's share, without the regions' own buildings.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn capacity() {
    let config = common::config();
    let only = std::env::var("MOO3_ONLY").unwrap_or_default();
    let (from, to) = (number("MOO3_FROM", 1), number("MOO3_TO", u32::MAX));
    let every = number::<u32>("MOO3_EVERY", 1);
    let mut saves = common::saves();
    saves.retain(|p| {
        let (path, turn) = (p.to_string_lossy().replace('\\', "/"), turn_in_name(p));
        (from..=to).contains(&turn)
            && turn % every == 0
            && only.split(';').any(|o| path.contains(o))
    });
    println!("game\tturn\tempire\tcapacity\tplanets\tmore\tlisted\tregions");
    share(saves.len(), |i| {
        let data = std::fs::read(&saves[i]).unwrap();
        let state = common::load_auto_run(&saves[i], &config);
        let rules = state.races.as_deref().unwrap();
        let file = moo3_data::gam::Save::parse("save", &data).unwrap();
        let (players, galaxy) = (file.players("save").unwrap(), file.galaxy("save").unwrap());
        let game = saves[i].parent().and_then(|p| p.file_name()).unwrap();
        let per_head = |slot: u8| {
            let whose = state.empires.iter().find(|e| e.slot == slot);
            let own = whose.map(|e| state.empire_modifiers(e.id).add(Tag::new("TTperPop")));
            rules.base_values.research_per_pop + own.unwrap_or_default()
        };
        for e in state.empires.iter().filter(|e| e.alive) {
            let Some(p) = players.iter().find(|p| p.slot == e.slot) else {
                continue;
            };
            let planets = state.galaxy.systems.iter().flatten();
            let planets = planets.flat_map(|s| &s.planets);
            let own: f64 = planets
                .filter(|p| p.owner == Some(e.id))
                .map(|p| p.economy.research.to_f64())
                .sum();
            let (mut listed, mut regions) = (0.0, 0);
            let systems = p.empire.sectors.iter().flat_map(|(_, s)| &s.systems);
            for (_, entry) in systems.flat_map(|(_, _, s)| &s.references.items) {
                // Star, orbit, moon and region, a byte each from the top.
                let [star, orbit, moon, region] = entry.to_be_bytes();
                let planets = &galaxy.stars[usize::from(star)].planets;
                let planet = planets.iter().find(|p| p.body.field_0c[1] == orbit);
                let region = planet.and_then(|p| p.regions.get(usize::from(region)));
                let Some(r) = region.filter(|_| moon == 0) else {
                    continue;
                };
                regions += 1;
                let areas = r.activities.iter().flatten().filter(|a| a.kind == 4);
                let made: i64 = areas.map(|a| a.figures[0]).sum();
                let people = per_head(r.field_08) * Fixed::from_raw(r.field_10);
                listed += (Fixed::from_raw(made) + people).to_f64();
            }
            let capacity = p.empire.field_108[4];
            println!(
                "{}\t{}\t{}\t{capacity}\t{own:.2}\t{:.2}\t{listed:.2}\t{regions}",
                game.to_string_lossy(),
                turn_in_name(&saves[i]),
                e.id.0,
                f64::from(capacity) - own,
            );
        }
    });
}
