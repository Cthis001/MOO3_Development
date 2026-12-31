//! Do an empire's figures come out as in the original after one turn, late in a
//! game? (plan row 7.4, `docs/plans/late-empire-figures.md`)
//!
//! Measuring tool, ignored by default. `one_turn` plays one turn from every save
//! under `MOO3_COMPARE_DIR` (a folder a game) whose next turn is there too, from
//! turn `MOO3_FROM` to `MOO3_TO`, every `MOO3_EVERY`th, with `MOO3_DICE` dice
//! changed in the save before it loads. It prints a tab separated line for every
//! empire (`E`) and, with `MOO3_PLANETS=1`, for every planet with an owner (`P`):
//! of the save played from (`was`), the original's next save (`orig`) and the
//! port's turn (`port`). `MOO3_ONLY` keeps the saves whose path holds one of its
//! parts, split by `;`. `MOO3_LOADED=1` is for games the original played on from a
//! loaded save: its New Orions then scrap the ships they began with too
//! (`docs/original-bugs.md`, 205), which the port does not. Without it their
//! treasury comes out 2 to 11% short. `MOO3_IDLE=1` is for them too: auto-run
//! switched on by hand after loading ends with that turn, so the original leaves
//! the player's empire to a person who gives no orders. Without it the port's
//! computer has it and sends its fleets at the others
//! (`docs/plans/bombed-only-in-the-port.md`).
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... MOO3_FROM=200 \
//!   cargo test -p moo3-sim --release --test empire_compare -- --ignored --nocapture one_turn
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
use std::sync::{Arc, Once};

use moo3_sim::system::Planet;
use moo3_sim::{Empire, GameState};
use new_game::number;

type Row = Vec<(String, f64)>;

/// What a planet has and makes; an empire's are the sums over its planets.
fn planet(p: &Planet) -> Row {
    let (l, b) = (&p.economy, &p.budget);
    let mut out: Row = Vec::new();
    let mut f = |n: &str, v: f64| out.push((n.to_owned(), v));
    let regions = || p.body.regions.iter();
    f("people", regions().map(|r| r.population.to_f64()).sum());
    let lived = regions().filter(|r| r.population.raw() > 0);
    f("lived_in", lived.count() as f64);
    f("gross", l.gross_product as f64);
    f("trade", l.trade as f64);
    f("au", l.au as f64);
    f("bio", l.bio.to_f64());
    f("minerals", l.minerals.to_f64());
    f("industry", l.industry.to_f64());
    f("research", l.research.to_f64());
    f("bio_need", l.bio_food_needed.to_f64());
    f("min_need", l.mineral_food_needed.to_f64());
    f("bio_want", l.industry_bio_wanted.to_f64());
    f("min_want", l.industry_minerals_wanted.to_f64());
    f("bio_eaten", l.bio_eaten.to_f64());
    f("min_eaten", l.minerals_eaten.to_f64());
    f("bio_used", l.bio_used.to_f64());
    f("min_used", l.minerals_used.to_f64());
    f("bio_stock", l.bio_stock.to_f64());
    f("min_stock", l.mineral_stock.to_f64());
    f("employed", l.employed.to_f64());
    f("idle", l.idle.to_f64());
    f("absorbed", l.pollution_absorbed.to_f64());
    f("mess", b.pollution.mess as f64);
    f("unpaid", b.pollution.unpaid as f64);
    f("tax_rate", p.tax_rate.to_f64());
    f("income", b.income as f64);
    f("balance", b.balance as f64);
    f("granted", b.granted as f64);
    f("upkeep", b.upkeep.iter().sum::<i64>() as f64);
    f("gift", b.gift as f64);
    f("bought_rp", b.research_points as f64);
    for (i, s) in b.shares.iter().enumerate() {
        f(&format!("share{i}"), f64::from(*s));
    }
    f("unrest", regions().map(|r| r.unrest.to_f64()).sum());
    let state = regions().map(|r| f64::from(r.unrest_state));
    f("unrest_state", state.sum());
    let infra = regions().map(|r| r.infrastructure.to_f64());
    f("infra", infra.sum());
    f("ecosystem", regions().map(|r| f64::from(r.ecosystem)).sum());
    let kinds = || regions().flat_map(|r| r.areas.0.iter().flatten());
    for (n, name) in (1..).zip([
        "farms",
        "mines",
        "factories",
        "labs",
        "govs",
        "bases",
        "parks",
        "ports",
    ]) {
        let count = kinds().filter(|k| **k as i32 == n).count();
        f(name, count as f64);
    }
    let in_areas = regions().flat_map(|r| &r.area_buildings).map(Vec::len);
    f("b_areas", in_areas.sum::<usize>() as f64);
    let in_regions = regions().map(|r| r.buildings.len());
    f("b_regions", in_regions.sum::<usize>() as f64);
    f("b_planet", p.buildings.len() as f64);
    f("specials", p.specials.len() as f64);
    let held = regions().flat_map(|r| &r.labourers).map(Vec::len);
    f("flu", (p.labourers.len() + held.sum::<usize>()) as f64);
    f("troops", p.troops.len() as f64);
    f("q_ships", p.ship_queue.len() as f64);
    f("q_planet", p.planet_queue.len() as f64);
    f("q_regions", p.improvement_queue.len() as f64);
    let queues = || {
        p.ship_queue
            .iter()
            .chain(&p.planet_queue)
            .chain(&p.improvement_queue)
    };
    f("q_done", queues().map(|i| i.progress as f64).sum());
    f("grown", p.moves.growth.to_f64());
    f("arrived", p.moves.arrived.to_f64());
    f("left", p.moves.left.to_f64());
    out
}

fn empire(state: &GameState, e: &Empire) -> Row {
    let mine = |p: &&Planet| p.owner == Some(e.id);
    let planets = || {
        let all = state.galaxy.systems.iter().flatten();
        all.flat_map(|s| &s.planets).filter(mine)
    };
    let mut out: Row = Vec::new();
    let mut f = |n: &str, v: i64| out.push((n.to_owned(), v as f64));
    f("planets", planets().count() as i64);
    f("treasury", e.treasury);
    f("start", e.ledger.start_treasury);
    f("taxes_in", e.ledger.taxes);
    f("e_gross", e.ledger.gross_product);
    f("e_trade", e.ledger.trade);
    f("gifts", e.ledger.planet_gifts);
    f("debt", e.ledger.debt_interest);
    f("senate", e.ledger.senate_trade);
    f("trade_in", e.trade_income);
    f("labour", e.labour_income);
    f("tribute", e.tribute_item);
    f("item0", e.budget_items[0]);
    f("item1", e.budget_items[1]);
    f("item2", e.budget_items[2]);
    f("item3", e.budget_items[3]);
    f("maintenance", e.maintenance);
    f("lost_transfers", e.transfers_lost);
    f("tax_empire", e.taxes.empire.raw());
    f("tax_system", e.taxes.system.raw());
    f("tax_planet", e.taxes.planet.raw());
    f("heavy_foot", e.heavy_foot.raw());
    f("oppression", e.oppression);
    f("footing", i64::from(e.war_footing));
    f("rp", e.research);
    f("leaders", e.leader_effects.len() as i64);
    let ships = || {
        let all = state.fleets.ships.iter();
        all.filter(|s| s.owner == e.id && !s.gone)
    };
    let mission = |i: u16| e.designs.get(usize::from(i)).map_or(99, |d| d.mission);
    let of = |low: u32, high: u32| {
        let some = ships().filter(|s| (low..=high).contains(&mission(s.design)));
        some.count() as i64
    };
    f("ships", ships().count() as i64);
    f("warships", of(0, 6));
    f("transports", of(7, 98));
    let forces = state.fleets.task_forces.iter();
    let forces = forces.filter(|t| t.owner == e.id && t.active());
    f("forces", forces.count() as i64);
    f("troop_pool", e.troop_pool.iter().flatten().count() as i64);
    let mut sums: Row = Vec::new();
    for p in planets() {
        let row = planet(p);
        if sums.is_empty() {
            sums = row;
        } else {
            sums.iter_mut().zip(row).for_each(|(s, r)| s.1 += r.1);
        }
    }
    if sums.is_empty() {
        // An empire between its last planet and its end.
        sums = no_planet(state);
    }
    out.extend(sums);
    out
}

/// A planet's figures, all 0: the names.
fn no_planet(state: &GameState) -> Row {
    let any = state.galaxy.systems.iter().flatten();
    let mut row = planet(any.flat_map(|s| &s.planets).next().unwrap());
    row.iter_mut().for_each(|v| v.1 = 0.0);
    row
}

static HEAD: Once = Once::new();

fn lines(kind: &str, game: &str, die: u64, turn: u32, state: &GameState, planets: bool) -> String {
    let mut out = String::new();
    let head = |key: &str, row: &Row| {
        let names: Vec<_> = row.iter().map(|v| v.0.as_str()).collect();
        format!("{key}\tkind\tgame\tdie\tturn\tempire\t{}", names.join("\t"))
    };
    let mut line = |key: &str, e: u32, row: &Row| {
        let _ = write!(out, "{key}\t{kind}\t{game}\t{die}\t{turn}\t{e}");
        for (_, v) in row {
            let _ = write!(out, "\t{}", (v * 1000.0).round() / 1000.0);
        }
        out.push('\n');
    };
    for e in state.empires.iter().filter(|e| e.alive) {
        let row = empire(state, e);
        HEAD.call_once(|| {
            println!("{}", head("E", &row));
            let names = head("P", &no_planet(state));
            println!("{}", names.replace("empire", "empire\tstar\torbit"));
        });
        line("E", e.id.0, &row);
    }
    if planets {
        for (star, system) in state.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|s| &s.planets) {
                if let Some(owner) = p.owner {
                    let mut row = vec![
                        (String::new(), star as f64),
                        (String::new(), f64::from(p.orbit)),
                    ];
                    row.extend(planet(p));
                    line("P", owner.0, &row);
                }
            }
        }
    }
    out
}

fn turn_in_name(path: &Path) -> u32 {
    let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
    let digits = stem.trim_start_matches(|c: char| !c.is_ascii_digit());
    digits.parse().unwrap_or(0)
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn one_turn() {
    let dice: usize = number("MOO3_DICE", 3);
    let (from, to) = (number("MOO3_FROM", 1), number("MOO3_TO", u32::MAX));
    let (every, planets) = (number("MOO3_EVERY", 1), number("MOO3_PLANETS", 0) != 0);
    let only = std::env::var("MOO3_ONLY").unwrap_or_default();
    let idle = number("MOO3_IDLE", 0) == 1;
    let mut config = common::config();
    if number("MOO3_LOADED", 0) != 0 {
        // No starting rows, no starting designs to spare.
        Arc::make_mut(config.fleet.as_mut().unwrap()).start.clear();
    }
    let saves = common::saves();
    let there: BTreeSet<PathBuf> = saves.iter().cloned().collect();
    let starts: Vec<(&PathBuf, PathBuf)> = saves
        .iter()
        .filter_map(|p| {
            let (path, t) = (p.to_string_lossy().replace('\\', "/"), turn_in_name(p));
            let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
            let head = stem.trim_end_matches(|c: char| c.is_ascii_digit());
            let next = p.with_file_name(format!("{head}{:05}.gam", t + 1));
            let wanted = (from..=to).contains(&t)
                && t % every == 0
                && only.split(';').any(|o| path.contains(o))
                && there.contains(&next);
            wanted.then_some((p, next))
        })
        .collect();
    let next = AtomicUsize::new(0);
    // A job is one load: the save itself, the next one, or one die played on.
    let jobs = starts.len() * (dice + 2);
    std::thread::scope(|scope| {
        for _ in 0..number::<usize>("MOO3_THREADS", 6).min(jobs) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                if n >= jobs {
                    break;
                }
                let ((path, next), job) = (&starts[n / (dice + 2)], n % (dice + 2));
                let game = path.parent().and_then(|p| p.file_name()).unwrap();
                let (game, turn) = (game.to_string_lossy(), turn_in_name(path));
                let out = match job {
                    0 => {
                        let state = common::load_with_dice(path, &config, 0, idle);
                        lines("was", &game, 0, turn, &state, planets)
                    }
                    1 => {
                        let state = common::load_with_dice(next, &config, 0, idle);
                        lines("orig", &game, 0, turn, &state, planets)
                    }
                    _ => {
                        let die = job as u64 - 2;
                        let mut state = common::load_with_dice(path, &config, die, idle);
                        state.advance(&[]);
                        lines("port", &game, die, turn, &state, planets)
                    }
                };
                print!("{out}");
            });
        }
    });
}
