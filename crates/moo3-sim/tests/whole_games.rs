//! How do whole games go with the computer playing the player's empire
//! (auto-run)? (plan rows 7.8 and 7.4, `docs/plans/whole-games-auto-run.md`)
//!
//! Measuring tools, ignored by default. `whole_games` plays new games as
//! START NEW GAME sets them up, with `MOO3_GAMES` seeds from
//! `MOO3_SEED_FROM` on, to the end or turn `MOO3_TURNS`, and prints a tab
//! separated line for every empire at every `MOO3_EVERY`th turn and at the
//! end. `original_games` prints the same lines for the original's saves
//! under `MOO3_COMPARE_DIR`, a folder a game. `played_on` plays its saves of
//! turn `MOO3_FROM` on in the port with `MOO3_DICE` other dice each.
//! `galaxies` prints what new galaxies are made of, at turn `MOO3_AT`, and the
//! same of the first save of each of the original's games. `debts_played_on`
//! plays saves in debt on until the player's empire falls
//! (`docs/plans/bankruptcies.md`).
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_GAMES=40 \
//!   cargo test -p moo3-sim --release --test whole_games -- --ignored --nocapture whole_games
//! ```

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/new_game.rs"]
mod new_game;

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};
use new_game::{number, set_up};

/// What a line holds, in order.
const COLUMNS: &str = "kind\tgame\tturn\tempire\trace\ttreasury\tproduction\tpopulation\tplanets\
    \tgross\ttech\tseat\twarships\tships\tend";

fn lines(kind: &str, game: &str, state: &GameState) -> String {
    let mut out = String::new();
    let end = state.victory.outcome.map_or(String::from("-"), |o| {
        format!("{}:{}", o.kind, o.winner.map_or(-1, |w| i64::from(w.0)))
    });
    for e in state.empires.iter().filter(|e| e.alive) {
        let planets = || {
            let all = state.galaxy.systems.iter().flatten();
            all.flat_map(|s| &s.planets)
                .filter(|p| p.owner == Some(e.id))
        };
        let people = planets()
            .flat_map(|p| &p.body.regions)
            .fold(moo3_core::Fixed::ZERO, |a, r| a + r.population);
        let gross: i64 = planets().map(|p| p.economy.gross_product).sum();
        let levels: i64 = e.tech.fields.iter().map(|f| i64::from(f.level)).sum();
        let ships = state.fleets.ships.iter();
        let ships = ships.filter(|s| s.owner == e.id && !s.gone);
        let seat = state.senate.seats.get(e.id.0 as usize).copied();
        let _ = writeln!(
            out,
            "{kind}\t{game}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{gross}\t{levels}\t{}\t{}\t{}\t{end}",
            state.turn + 1,
            e.id.0,
            e.race,
            e.treasury,
            moo3_sim::spending::production_points(state, e.id),
            people.trunc(),
            planets().count(),
            seat.unwrap_or_default(),
            ships.clone().filter(|s| s.task_force.is_some()).count(),
            ships.count(),
        );
    }
    out
}

/// Every empire's treasury, gross product and planets.
fn money(state: &GameState) -> Vec<(i64, i64, usize)> {
    let of = |e: &moo3_sim::Empire| {
        let all = state.galaxy.systems.iter().flatten();
        let planets = all.flat_map(|s| &s.planets);
        let planets = planets.filter(|p| p.owner == Some(e.id)).count();
        (e.treasury, e.ledger.gross_product, planets)
    };
    state.empires.iter().map(of).collect()
}

/// A `fell` line for every empire that died this turn: why
/// ([`moo3_sim::victory::reason`]), and its treasury, gross product and planets
/// (`before`, as the turn began).
fn fallen(game: &str, before: &[(i64, i64, usize)], state: &GameState) -> String {
    let mut out = String::new();
    let deaths = &state.victory.deaths;
    for d in deaths
        .iter()
        .filter(|d| d.turn + 1 == state.turn || d.turn == state.turn)
    {
        let known = before.get(d.empire.0 as usize);
        let (treasury, gross, planets) = known.copied().unwrap_or_default();
        let _ = writeln!(
            out,
            "fell\t{game}\t{}\t{}\t{}\t{treasury}\t{gross}\t{planets}",
            state.turn + 1,
            d.empire.0,
            d.reason,
        );
    }
    out
}

/// The `n`-th game, with the computer playing the player's empire (Human)
/// against `MOO3_COMPUTERS` others; with `MOO3_IDLE=1` a person who gives no
/// orders has it instead.
fn begun(config: &GalaxyConfig, playable: &[u8], n: u64) -> GameState {
    let races = config.races.as_ref().unwrap();
    let human: u8 = number("MOO3_RACE", 0);
    // Far apart, as the clock's seeds are.
    let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let rival =
        moo3_sim::start::computer_races(seed, &[human], number("MOO3_COMPUTERS", 1), playable);
    let mut empires: Vec<_> = std::iter::once(human)
        .chain(rival)
        .map(|race| EmpireSetup {
            name: String::new(),
            controller: Controller::Ai,
            start: Default::default(),
            race,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let idle = number("MOO3_IDLE", 0) == 1;
    if idle {
        empires[0].controller = Controller::Human;
    }
    moo3_sim::start::by_race(&mut empires, |race| races.start(race));
    let mut state = GameState::with_empires(seed, config, &empires);
    state.empires[1].auto_run = !idle;
    state
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn whole_games() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (config, playable) = set_up(&key);
    let games: usize = number("MOO3_GAMES", 10);
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let turns: u32 = number("MOO3_TURNS", 300);
    let every: u32 = number("MOO3_EVERY", 50);
    let threads: usize = number("MOO3_THREADS", 8);
    println!("{COLUMNS}");
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(games) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                if n >= games {
                    break;
                }
                let mut state = begun(&config, &playable, first + n as u64);
                let game = (first + n as u64).to_string();
                while state.turn + 1 < turns && !state.victory.over() {
                    let before = money(&state);
                    state.advance(&[]);
                    print!("{}", fallen(&game, &before, &state));
                    let over = state.victory.over() || state.turn + 1 == turns;
                    if (state.turn + 1) % every == 0 || over {
                        print!(
                            "{}",
                            lines(if over { "end" } else { "port" }, &game, &state)
                        );
                    }
                }
            });
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn original_games() {
    let config = common::config();
    println!("{COLUMNS}");
    let every: usize = number("MOO3_EVERY", 1);
    let threads: usize = number("MOO3_THREADS", 8);
    let saves = common::saves();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(path) = saves.get(next.fetch_add(every, Ordering::Relaxed)) {
                    let game = path.parent().and_then(|p| p.file_name()).unwrap();
                    let game = game.to_string_lossy().into_owned();
                    let state = common::load(path, &config);
                    print!("{}", lines("orig", &game, &state));
                }
            });
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn played_on() {
    let config = common::config();
    let from: u32 = number("MOO3_FROM", 50);
    let turns: u32 = number("MOO3_TURNS", 200);
    let every: u32 = number("MOO3_EVERY", 25);
    let dice: u64 = number("MOO3_DICE", 4);
    let threads: usize = number("MOO3_THREADS", 8);
    println!("{COLUMNS}");
    let mut starts = Vec::new();
    for path in common::saves() {
        let game = path.parent().and_then(|p| p.file_name()).unwrap();
        let state = common::load(&path, &config);
        if state.turn + 1 == from {
            starts.push((game.to_string_lossy().into_owned(), state));
        }
    }
    let jobs: Vec<_> = starts
        .iter()
        .flat_map(|s| (0..dice).map(move |d| (s, d)))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()) {
            scope.spawn(|| {
                while let Some(((game, start), die)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let mut state = start.clone();
                    // The player's empire stays the computer's.
                    for e in state.empires.iter_mut().filter(|e| e.id.0 != 0) {
                        e.auto_run = e.controller == Controller::Human;
                        e.controller = Controller::Ai;
                    }
                    let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    state.seed = state.seed.wrapping_add(step);
                    let game = format!("{game}#{die}");
                    while state.turn + 1 < turns && !state.victory.over() {
                        state.advance(&[]);
                        let over = state.victory.over() || state.turn + 1 == turns;
                        if (state.turn + 1) % every == 0 || over {
                            print!("{}", lines(if over { "end" } else { "on" }, &game, &state));
                        }
                    }
                }
            });
        }
    });
}

/// What a galaxy is made of, as `name value` pairs.
fn galaxy(kind: &str, game: &str, state: &GameState) {
    let g = &state.galaxy;
    let systems: Vec<_> = g.systems.iter().flatten().collect();
    let planets: Vec<_> = systems.iter().flat_map(|s| &s.planets).collect();
    let bodies: Vec<_> = planets.iter().map(|p| &p.body).collect();
    let mean = |f: &dyn Fn(&moo3_sim::system::Body) -> f64| {
        bodies.iter().map(|b| f(b)).sum::<f64>() / bodies.len() as f64
    };
    let regions = || bodies.iter().flat_map(|b| &b.regions);
    let natives = planets
        .iter()
        .filter(|p| p.owner.is_none() && p.body.regions.iter().any(|r| r.population.trunc() > 0));
    let line = [
        ("stars", g.stars.len() as f64),
        ("systems", systems.len() as f64),
        ("planets", planets.len() as f64),
        (
            "moons",
            planets.iter().map(|p| p.moons.len()).sum::<usize>() as f64,
        ),
        ("size", mean(&|b| b.size.into())),
        ("big", mean(&|b| f64::from(u8::from(b.size >= 6)))),
        ("minerals", mean(&|b| b.minerals.into())),
        ("life", mean(&|b| b.biodiversity.into())),
        ("gravity", mean(&|b| b.gravity.into())),
        ("air", mean(&|b| b.atmosphere.into())),
        ("heat", mean(&|b| b.temperature_index.into())),
        (
            "terrain0",
            regions().filter(|r| r.terrain == 0).count() as f64 / regions().count() as f64,
        ),
        (
            "terrain1",
            regions().filter(|r| r.terrain == 1).count() as f64 / regions().count() as f64,
        ),
        (
            "eco",
            regions()
                .map(|r| f64::from(r.ecosystem - r.eco_raised))
                .sum::<f64>()
                / regions().count() as f64,
        ),
        (
            "specials",
            planets.iter().map(|p| p.specials.len()).sum::<usize>() as f64,
        ),
        ("natives", natives.count() as f64),
        (
            "outposts",
            planets.iter().filter(|p| p.outpost.is_some()).count() as f64,
        ),
        ("lanes", g.lanes.len() as f64),
        ("offroad", g.offroad.len() as f64),
        ("wormholes", g.wormholes.len() as f64),
        ("nebulae", g.nebulae.len() as f64),
    ];
    for (name, value) in line {
        println!("{kind}\t{game}\t{}\t{name}\t{value:.4}", state.turn + 1);
    }
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn galaxies() {
    let (config, playable) = set_up(&std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into()));
    for n in 1..=number("MOO3_GAMES", 60u64) {
        let mut state = begun(&config, &playable, n);
        for _ in 1..number("MOO3_AT", 1u32) {
            state.advance(&[]);
        }
        galaxy("port", &n.to_string(), &state);
    }
    if std::env::var("MOO3_COMPARE_DIR").is_ok() {
        let config = common::config();
        let mut seen = std::collections::BTreeSet::new();
        for path in common::saves() {
            let game = path.parent().and_then(|p| p.file_name()).unwrap();
            let game = game.to_string_lossy().into_owned();
            if seen.insert(game.clone()) {
                galaxy("orig", &game, &common::load(&path, &config));
            }
        }
    }
}

/// What each empire's production is made of, as `name value` lines.
fn parts(kind: &str, game: &str, state: &GameState) {
    use moo3_sim::shipyard::points_left;
    use moo3_sim::spending::{planet_spending, CATEGORIES};
    for e in state.empires.iter().filter(|e| e.alive && e.id.0 > 0) {
        let all = state.galaxy.systems.iter().flatten();
        let planets: Vec<_> = all
            .flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(e.id))
            .collect();
        let sum = |f: &dyn Fn(&moo3_sim::system::Planet) -> i64| -> f64 {
            planets.iter().map(|p| f(p)).sum::<i64>() as f64
        };
        let gross = sum(&|p| p.economy.gross_product).max(1.0);
        let mut out = vec![
            ("planets".to_owned(), planets.len() as f64),
            ("gross".to_owned(), gross),
            ("industry".to_owned(), sum(&|p| p.economy.industry.trunc())),
            ("research".to_owned(), sum(&|p| p.economy.research.trunc())),
            ("points".to_owned(), sum(&|p| planet_spending(state, p).1)),
            (
                "left_ships".to_owned(),
                sum(&|p| points_left(&p.ship_queue)),
            ),
            (
                "left_planet".to_owned(),
                sum(&|p| points_left(&p.planet_queue)),
            ),
            (
                "left_improve".to_owned(),
                sum(&|p| points_left(&p.improvement_queue)),
            ),
            ("balance".to_owned(), sum(&|p| p.budget.balance)),
        ];
        for k in 0..CATEGORIES {
            let share = sum(&|p| p.economy.gross_product * i64::from(p.budget.shares[k]));
            out.push((format!("share{k}"), share / gross));
        }
        let regions = || planets.iter().flat_map(|p| &p.body.regions);
        for kind in 0..8 {
            let name = moo3_sim::economy::AreaKind::from_code(kind);
            let n = regions()
                .flat_map(|r| r.areas.0)
                .filter(|a| a.is_some() && *a == name)
                .count();
            if let Some(name) = name {
                out.push((format!("{name:?}"), n as f64));
            }
        }
        for (name, value) in out {
            let turn = state.turn + 1;
            println!("{kind}\t{game}\t{turn}\t{}\t{name}\t{value:.2}", e.id.0);
        }
    }
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn production_parts() {
    let turns = [2, 5, 10, 15, 20, 25, 30, 40, 50, 75, 100];
    let last: u32 = number("MOO3_TURNS", 100);
    if std::env::var("MOO3_COMPARE_DIR").is_ok() {
        let config = common::config();
        for path in common::saves() {
            let game = path.parent().and_then(|p| p.file_name()).unwrap();
            let mut state = common::load(&path, &config);
            if turns.contains(&(state.turn + 1)) {
                parts("orig", &game.to_string_lossy(), &state);
                state.empires[1].controller = Controller::Ai;
                parts("orig_ai", &game.to_string_lossy(), &state);
            }
        }
    }
    let (config, playable) = set_up("D");
    let (games, next) = (number("MOO3_GAMES", 60u64), AtomicUsize::new(1));
    std::thread::scope(|scope| {
        for _ in 0..number("MOO3_THREADS", 7) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed) as u64;
                if n > games {
                    break;
                }
                let mut state = begun(&config, &playable, n);
                while state.turn + 1 < last && !state.victory.over() {
                    state.advance(&[]);
                    if turns.contains(&(state.turn + 1)) {
                        // The original's autosave has the player's empire as
                        // its advisers leave it, before the computer orders.
                        let me = state.empires[1].id;
                        parts("port", &n.to_string(), &state.opened_for(me));
                    }
                }
            });
        }
    });
}

/// Do empires in debt fall on the turn the original's do? Each save where
/// the player's empire owes money is played on in the port, for `MOO3_DICE`
/// other dice, until the empire is dead, for at most 12 turns.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn debts_played_on() {
    let config = common::config();
    let dice: u64 = number("MOO3_DICE", 4);
    let me = moo3_core::EmpireId(1);
    let owes = |s: &GameState| {
        let e = s.empire(me).unwrap();
        println!(
            "\tturn {} treasury {} gross {} taxes {} flag {} alive {} planets {:?} flow {:?}",
            s.turn + 1,
            e.treasury,
            s.gross_product(me).0,
            e.ledger.taxes,
            e.bankrupt,
            e.alive,
            money(s)[1].2,
            s.cash_flow(me),
        );
    };
    for path in common::saves() {
        let start = common::load(&path, &config);
        println!("{}", path.display());
        owes(&start);
        if start.empire(me).is_none_or(|e| e.treasury >= 0) {
            continue;
        }
        for die in 0..dice {
            let mut state = start.clone();
            let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            state.seed = state.seed.wrapping_add(step);
            println!("  dice {die}");
            for _ in 0..12 {
                state.advance(&[]);
                owes(&state);
                if let Some(d) = state.victory.deaths.iter().find(|d| d.empire == me) {
                    println!("\tdied on turn {}, reason {}", d.turn + 1, d.reason);
                    break;
                }
            }
        }
    }
}
