//! Run a game with no graphics.
//!
//! Usage: `moo3-headless [--seed N] [--turns N] [--stars N] [--galaxy NAME] [--lanes NAME] [--install DIR]`
//!
//! `--galaxy` takes a galaxy shape from the original game's rules, by key
//! letter or name (e.g. `A` or "2 Arm Galaxy, Large"); it needs the
//! original install, from `--install` or the `MOO3_INSTALL_DIR` variable.
//! `--galaxy list` prints the shapes. `--lanes` picks one of the original's
//! star-lane presets the same way (`--lanes list`); it needs `--galaxy`.
//!
//! Handy for soak testing: run thousands of turns and check that nothing
//! panics, which is exactly the failure the original game had.

use std::process::ExitCode;

use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_data::Install;
use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};

const USAGE: &str =
    "usage: moo3-headless [--seed N] [--turns N] [--stars N] [--galaxy NAME|KEY|list] [--lanes NAME|KEY|list] [--install DIR] [--verify] [--players N] [--load FILE] [--save FILE] [--time] [--no-space-combat] [--no-ground-combat] [--rules original|1.3]";

struct Args {
    seed: u64,
    turns: u32,
    stars: Option<u32>,
    galaxy: Option<String>,
    lanes: Option<String>,
    install: Option<String>,
    /// Run a second copy alongside and compare hashes every turn.
    verify: bool,
    /// Play over loopback sockets with this many machines (plan 4.10).
    players: Option<u8>,
    /// Go on from a saved game (plan 7.1), and save the game at the end.
    load: Option<String>,
    save: Option<String>,
    /// Print how long the turns took.
    time: bool,
    /// Parts of the turn to leave out, for tests (plan 9.53).
    skip: moo3_sim::Skip,
    /// The version a new game is played by (`--rules`); a loaded one has its
    /// own.
    rules: moo3_sim::Edition,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        seed: 1,
        turns: 100,
        stars: None,
        galaxy: None,
        lanes: None,
        install: None,
        verify: false,
        players: None,
        load: None,
        save: None,
        time: false,
        skip: Default::default(),
        rules: Default::default(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match flag.as_str() {
            "--seed" => {
                args.seed = value("--seed")?
                    .parse()
                    .map_err(|e| format!("--seed: {e}"))?
            }
            "--turns" => {
                args.turns = value("--turns")?
                    .parse()
                    .map_err(|e| format!("--turns: {e}"))?
            }
            "--stars" => {
                args.stars = Some(
                    value("--stars")?
                        .parse()
                        .map_err(|e| format!("--stars: {e}"))?,
                )
            }
            "--galaxy" => args.galaxy = Some(value("--galaxy")?),
            "--lanes" => args.lanes = Some(value("--lanes")?),
            "--install" => args.install = Some(value("--install")?),
            "--verify" => args.verify = true,
            "--load" => args.load = Some(value("--load")?),
            "--save" => args.save = Some(value("--save")?),
            "--time" => args.time = true,
            "--rules" => {
                let v = value("--rules")?;
                args.rules = moo3_sim::Edition::from_key(&v)
                    .ok_or_else(|| format!("--rules takes original or 1.3, not {v}"))?;
            }
            "--no-space-combat" => args.skip.space_battles = true,
            "--no-ground-combat" => args.skip.ground_battles = true,
            "--players" => {
                let n: u8 = value("--players")?
                    .parse()
                    .map_err(|e| format!("--players: {e}"))?;
                if !(1..=8).contains(&n) {
                    return Err("--players takes 1 to 8".into());
                }
                args.players = Some(n);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if args.players.is_some() && (args.load.is_some() || args.save.is_some()) {
        return Err("--players does not go with --load or --save".into());
    }
    // A save is replayed and a network game plays by one set of rules, and
    // neither carries these.
    if args.skip != Default::default()
        && (args.players.is_some() || args.load.is_some() || args.save.is_some())
    {
        return Err(
            "--no-space-combat and --no-ground-combat do not go with --players, --load or --save"
                .into(),
        );
    }
    Ok(args)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    let loaded = match &args.load {
        None => None,
        Some(path) => match std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| moo3_net::SaveGame::decode(&b).map_err(|e| e.to_string()))
        {
            Ok(save) => Some(save),
            Err(e) => {
                eprintln!("error: {path}: {e}");
                return ExitCode::FAILURE;
            }
        },
    };
    // One begun from an original save starts from that save, which only the
    // client opens: here it would go on in another galaxy.
    if loaded.as_ref().is_some_and(|s| s.original.is_some()) {
        eprintln!(
            "error: the game began from one of the original's saves: open it with moo3-client --load"
        );
        return ExitCode::FAILURE;
    }
    // A saved game brings its own galaxy, seed and empires.
    let settings = match &loaded {
        Some(save) => save.start.settings.clone(),
        None => moo3_net::Settings {
            galaxy: args.galaxy.clone().unwrap_or_default(),
            lanes: args.lanes.clone(),
            stars: args.stars,
            difficulty: 2,
            events: moo3_net::Settings::EVENTS,
            victories: moo3_net::Settings::VICTORIES,
            combat_timer: moo3_net::Settings::COMBAT_TIMER,
            specials: moo3_net::Settings::SPECIALS,
            turn_timer: moo3_net::Settings::TURN_TIMER,
            combats: moo3_net::Settings::COMBATS,
            scheduler: None,
            edition: args.rules,
        },
    };
    let mut config = if settings.galaxy.is_empty() {
        GalaxyConfig::default()
    } else {
        match original_galaxy(
            &settings.galaxy,
            settings.lanes.as_deref(),
            args.install.as_deref(),
        ) {
            Ok(Some(c)) => c,
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        }
    };
    if let Some(stars) = settings.stars {
        config.star_count = stars;
    }
    config.edition = settings.edition;
    let mut empires: Vec<_> = (1..=8)
        .map(|i| EmpireSetup {
            name: format!("AI {i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: (i - 1) as u8,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    if let Some(races) = &config.races {
        moo3_sim::start::by_race(&mut empires, |race| races.start(race));
    }
    if let Some(people) = args.players {
        let soak = moo3_net::soak::Soak {
            seed: args.seed,
            config,
            empires,
            people,
            turns: args.turns,
            tamper: None,
        };
        println!(
            "seed {} | {people} machines over loopback | running {} turns",
            args.seed, args.turns
        );
        return match soak.run() {
            Ok(hash) => {
                println!("in step: every machine ended with state {hash:016x}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let (mut state, mut record) = match loaded {
        Some(save) => {
            let s = &save.start;
            let start = |past| {
                Ok(GameState::with_empires_by(
                    s.seed, &config, &s.empires, past,
                ))
            };
            match save.replay_started(start, &|_, _| {}) {
                Ok((state, _)) => {
                    println!("loaded {} turns", save.turns.len());
                    (state, Some(save))
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        None => {
            let state = GameState::with_empires(args.seed, &config, &empires);
            let start = moo3_net::StartGame {
                game: String::new(),
                settings,
                seed: args.seed,
                empires: empires.clone(),
                people: Vec::new(),
            };
            let record = args.save.as_ref().map(|_| {
                moo3_net::SaveGame::new(
                    moo3_net::build_id(concat!("moo3-headless ", env!("CARGO_PKG_VERSION"))),
                    [0; 32],
                    start,
                )
            });
            (state, record)
        }
    };
    println!(
        "seed {} | {} stars | {} lanes | {} off-road | {} wormholes | {} nebulae | {} systems | {} empires | running {} turns",
        state.seed,
        state.galaxy.stars.len(),
        state.galaxy.lanes.len(),
        state.galaxy.offroad.len(),
        state.galaxy.wormholes.len(),
        state.galaxy.nebulae.len(),
        state.galaxy.systems.iter().flatten().count(),
        state.empires.len(),
        args.turns
    );
    state.skip = args.skip;
    // With --verify a second copy plays the same game, as a second machine
    // would, and the two are compared after every turn (plan 4.2).
    let mut twin = args.verify.then(|| state.clone());
    // How long each turn took, to find slow ones (plan 7.3).
    let mut times = Vec::new();
    // The orders a save made in the middle of a turn holds go with that turn.
    let mut orders: Vec<_> = record
        .as_ref()
        .map(moo3_net::SaveGame::waiting_buffers)
        .unwrap_or_default()
        .into_iter()
        .filter(|b| b.turn == state.turn)
        .collect();
    for _ in 0..args.turns {
        let started = std::time::Instant::now();
        let report = state.advance(&orders);
        times.push(started.elapsed());
        if let Some(r) = &mut record {
            r.record(&orders, report.hash.full);
        }
        if let Some(twin) = &mut twin {
            let other = twin.advance(&orders);
            if let Some(d) = moo3_sim::desync::compare(report.turn, &report.hash, &other.hash) {
                let r = moo3_sim::desync::DesyncReport {
                    build: env!("CARGO_PKG_VERSION").to_owned(),
                    seed: state.seed,
                    divergence: d,
                    local: report.hash,
                    remote: other.hash,
                    orders: Vec::new(),
                };
                eprint!("{}", r.render());
                return ExitCode::FAILURE;
            }
        }
        orders.clear();
    }
    if args.verify {
        println!("verified: a second copy matched every turn");
    }
    if args.time && !times.is_empty() {
        let total: std::time::Duration = times.iter().sum();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        let slowest = times.iter().max().copied().unwrap_or_default();
        let last = &times[times.len().saturating_sub(10)..];
        println!(
            "turns took {:.1} ms on average, {:.1} ms at most, {:.1} ms on average over the last {}",
            ms(total) / times.len() as f64,
            ms(slowest),
            ms(last.iter().sum()) / last.len() as f64,
            last.len()
        );
    }
    if args.time || args.verify {
        // The state as a save keeps it (`docs/decisions/save-format.md`).
        let started = std::time::Instant::now();
        let stored = state.to_snapshot();
        let made = started.elapsed();
        let started = std::time::Instant::now();
        let back = stored
            .as_ref()
            .map_err(String::clone)
            .and_then(|b| GameState::from_snapshot(b, &state));
        let read = started.elapsed();
        match (stored, back) {
            (Ok(b), Ok(back)) if back == state => println!(
                "the stored state is {} KB, made in {} ms and read in {} ms",
                b.len() / 1024,
                made.as_millis(),
                read.as_millis()
            ),
            (Err(e), _) | (_, Err(e)) => {
                eprintln!("error: storing the state: {e}");
                return ExitCode::FAILURE;
            }
            _ => {
                eprintln!("error: the state is not the same once stored and read");
                return ExitCode::FAILURE;
            }
        }
    }
    if let (Some(path), Some(r)) = (&args.save, &record) {
        if let Err(e) = std::fs::write(path, r.encode()) {
            eprintln!("error: {path}: {e}");
            return ExitCode::FAILURE;
        }
        println!("saved {} turns to {path}", r.turns.len());
    }
    // Two runs with the same arguments must print the same hash, on any
    // machine. Compare it across platforms to check determinism.
    let homes = state.empires.iter().filter(|e| e.home.is_some()).count();
    println!(
        "{homes} of {} empires placed | Antaran X at {:?}",
        state.empires.len(),
        state
            .galaxy
            .antaran_x
            .iter()
            .map(|s| s.0)
            .collect::<Vec<_>>()
    );
    let population = state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner.is_some())
        .flat_map(|p| &p.body.regions)
        .fold(moo3_core::Fixed::ZERO, |a, r| a + r.population);
    println!("total population {population}");
    for p in state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner.is_some())
    {
        let e = &p.economy;
        println!(
            "  empire {}: food needed {} + {}, bio {}, minerals {}, research {}, industry {}, gross product {}, tax rate {}, unrest {} (states {:?}), balance {}, income {}, research points {}",
            p.owner.map_or(0, |o| o.0),
            e.bio_food_needed,
            e.mineral_food_needed,
            e.bio,
            e.minerals,
            e.research,
            e.industry,
            e.gross_product,
            p.tax_rate,
            moo3_sim::government::planet_unrest(&p.body.regions),
            p.body
                .regions
                .iter()
                .map(|r| r.unrest_state)
                .collect::<Vec<_>>(),
            p.budget.balance,
            p.budget.income,
            p.budget.research_points
        );
    }
    for e in &state.empires {
        println!(
            "  empire {}: {}, taxes empire {} system {} planet {}, treasury {}, research {}",
            e.id.0,
            moo3_sim::government::NAMES
                .get(usize::from(e.government))
                .unwrap_or(&"?"),
            e.taxes.empire,
            e.taxes.system,
            e.taxes.planet,
            e.treasury,
            e.research
        );
        if !e.tech.fields.is_empty() {
            let levels: Vec<String> = e
                .tech
                .fields
                .iter()
                .map(|f| format!("{}({}/{})", f.level, f.points, f.cost))
                .collect();
            println!("    field levels (points/cost): {}", levels.join(" "));
            let apps = &e.tech.apps;
            let in_state = |st: u8| {
                apps.iter()
                    .filter(|a| a.project.is_some_and(|p| p.state == st))
                    .count()
            };
            println!(
                "    techs: {} known, {} researching, {} shown, {} of {} in its tree",
                in_state(moo3_sim::projects::state::COMPLETE),
                in_state(moo3_sim::projects::state::AVAILABLE),
                in_state(moo3_sim::projects::state::VISIBLE),
                apps.iter().filter(|a| a.in_tree).count(),
                apps.len()
            );
            let overrun: Vec<_> = apps
                .iter()
                .filter_map(|a| a.project)
                .filter(|p| p.overruns > 0)
                .collect();
            println!(
                "    overruns: {} projects, {} in all, {} points, {} discoveries",
                overrun.len(),
                overrun.iter().map(|p| p.overruns).sum::<u32>(),
                overrun.iter().map(|p| p.overrun_total).sum::<i64>(),
                overrun.iter().filter(|p| p.discovered).count()
            );
            let fx = &e.tech.effects;
            let tag = |t: &str| fx.add(moo3_sim::modifiers::Tag::new(t));
            println!(
                "    effects: {} entries; OverRsch {}, ReseaEff {}, ManuConv {}",
                fx.0.len(),
                tag("OverRsch"),
                tag("ReseaEff"),
                tag("ManuConv")
            );
            let ships: Vec<_> = state
                .fleets
                .ships
                .iter()
                .filter(|s| s.owner == e.id)
                .collect();
            let forces: Vec<_> = state
                .fleets
                .task_forces
                .iter()
                .filter(|t| t.owner == e.id)
                .map(|t| format!("{} ({})", t.name, t.rings.len()))
                .collect();
            println!(
                "    ships: {} of {} designs, {} in task forces: {}",
                ships.len(),
                e.designs.len(),
                ships.iter().filter(|s| s.task_force.is_some()).count(),
                forces.join(", ")
            );
            let explored = (0..state.galaxy.stars.len())
                .filter(|&i| state.fog.is_explored(e.id, moo3_core::StarId(i as u32)))
                .count();
            println!(
                "    explored: {explored} of {} stars",
                state.galaxy.stars.len()
            );
            if let Some(rules) = &state.races {
                let names: Vec<_> = e
                    .entourage
                    .iter()
                    .flatten()
                    .filter_map(|l| rules.leaders.entourage.get(usize::from(l.leader)))
                    .map(|r| r.name.as_str())
                    .collect();
                println!("    entourage: {}", names.join(", "));
                if let Some(r) = &e.ruler {
                    let name = |rows: &[moo3_data::rules::leader::TraitRow<49>], i: u8| {
                        rows.get(usize::from(i))
                            .map_or("?", |r| r.name.as_str())
                            .to_owned()
                    };
                    let l = &rules.leaders;
                    println!(
                        "    ruler: {} ({}), {} {}, {} priority, {} style, ability {}, luck {}",
                        r.name.full(),
                        r.name.title,
                        name(&l.kind, r.kind),
                        name(&l.nature, r.nature),
                        name(&l.priority, r.priority),
                        name(&l.style, r.style),
                        r.ability,
                        r.luck
                    );
                }
            }
        }
    }
    println!(
        "finished at turn {} | state hash {:016x}",
        state.turn,
        state.state_hash().full
    );
    ExitCode::SUCCESS
}

/// Look up a galaxy shape in the original rules. `Ok(None)` after printing
/// the list for `--galaxy list`.
fn original_galaxy(
    wanted: &str,
    lanes: Option<&str>,
    install: Option<&str>,
) -> Result<Option<GalaxyConfig>, String> {
    let install = match install {
        Some(dir) => Install::open(dir),
        None => Install::from_env().ok_or_else(|| {
            format!(
                "--galaxy needs the original game: pass --install DIR or set {}",
                moo3_data::install::INSTALL_DIR_ENV
            )
        })?,
    }
    .map_err(|e| e.to_string())?;
    let rules = install.rules().map_err(|e| e.to_string())?;
    let rows = moo3_data::rules::galaxy::load(&rules).map_err(|e| e.to_string())?;
    let lane_rows: Vec<_> = rows
        .iter()
        .filter(|g| g.menu == GalaxyMenu::StarLanes)
        .collect();
    if lanes == Some("list") {
        for g in &lane_rows {
            println!("{}  {}", g.key, g.name);
        }
        return Ok(None);
    }
    let lane_row = match lanes {
        None => None,
        Some(w) => Some(
            lane_rows
                .iter()
                .find(|g| g.key.eq_ignore_ascii_case(w) || g.name.eq_ignore_ascii_case(w))
                .ok_or_else(|| format!("no star-lane preset {w:?} (try --lanes list)"))?,
        ),
    };
    let shapes: Vec<_> = rows
        .iter()
        .filter(|g| g.menu == GalaxyMenu::Shape)
        .collect();
    if wanted == "list" {
        for g in &shapes {
            let stars = g.stars.map_or(0, |s| s.total);
            println!("{}  {:<24} {stars} stars", g.key, g.name);
        }
        return Ok(None);
    }
    let shape = shapes
        .iter()
        .find(|g| g.key.eq_ignore_ascii_case(wanted) || g.name.eq_ignore_ascii_case(wanted))
        .ok_or_else(|| format!("no galaxy shape {wanted:?} (try --galaxy list)"))?;
    let specials = moo3_data::rules::specials::load(&rules).ok();
    let sheet = moo3_data::rules::starsheet::load(&rules)
        .ok()
        .map(std::sync::Arc::new);
    let game = rules.game_rules().ok();
    let designs = install.ship_designs().ok();
    GalaxyConfig::from_original(shape, specials.as_ref())
        .map(|c| GalaxyConfig {
            systems: sheet,
            start: moo3_data::rules::start::load(&rules).unwrap_or_default(),
            // Average difficulty until there is a setting for it.
            races: game.as_ref().map(|g| match install.leader_names() {
                Ok(n) => moo3_sim::RaceRules::with_names(g, 2, &n),
                Err(_) => moo3_sim::RaceRules::new(g, 2),
            }),
            fleet: game
                .as_ref()
                .zip(designs.as_ref())
                .map(|(g, d)| std::sync::Arc::new(moo3_sim::FleetRules::new(g, d))),
            planet_specials: game.as_ref().map(|g| {
                moo3_sim::specials::SpecialRules::new(g, moo3_data::rules::specials::AVERAGE)
            }),
            ..c
        })
        .map(|c| match lane_row {
            Some(row) => c.with_lanes(row),
            None => c,
        })
        .map(Some)
        .ok_or_else(|| format!("galaxy shape {:?} has no star count", shape.name))
}
