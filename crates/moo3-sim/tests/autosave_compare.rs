//! Autosave comparison probe: how close one turn of the port comes to the
//! original's next turn.
//!
//! For every two saves of one game a turn apart in the install's
//! `SaveGameFiles` (the GOG install's `AutoSave_00006`..`10` are), the
//! first is loaded with `GameState::from_original`, played one turn with
//! no orders, and each empire's figures are set against the second save.
//! It prints, per figure, how many empire turns match exactly and every
//! miss as `port/save`, so a change can be judged by the counts going up
//! ("treasury 4 of 40 -> 18 of 40").
//!
//! It asserts nothing: it is a measuring tool, not a test, so it is
//! ignored by default. Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... cargo test -p moo3-sim --release --test autosave_compare -- --ignored --nocapture
//! ```
//!
//! To look at another figure, add a line to `figures` (and keep it when
//! the pass is done, so the next pass measures it too).

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use moo3_data::gam::players::Empire as Saved;
use moo3_data::gam::Save;
use moo3_sim::{Empire, GameState};

/// Every `.gam` under the install's `SaveGameFiles`, in name order, or
/// under `MOO3_COMPARE_DIR` when that is set (saves kept outside the
/// install, such as a long game's, which the install's own tests would
/// also read).
fn saves() -> Vec<PathBuf> {
    let Ok(dir) = std::env::var("MOO3_INSTALL_DIR") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dirs = match std::env::var("MOO3_COMPARE_DIR") {
        Ok(other) => vec![PathBuf::from(other)],
        Err(_) => vec![Path::new(&dir).join("SaveGameFiles")],
    };
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gam")) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// One figure: its name, the port's value after the turn and the save's.
type Figure = (&'static str, i64, i64);

/// The sum of the unrest scores (whole points) of an empire's regions.
fn region_unrest(state: &GameState, of: &str) -> i64 {
    let Some(e) = state.empires.iter().find(|e| e.name == of) else {
        return 0;
    };
    state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(e.id))
        .flat_map(|p| &p.body.regions)
        .map(|r| r.unrest.trunc())
        .sum()
}

/// The figures compared for one empire. `state` is the port after its
/// turn, `saved` the same empire in the next save and `next` that save
/// loaded.
fn figures(state: &GameState, e: &Empire, saved: &Saved, next: &GameState) -> Vec<Figure> {
    let gross: i64 = state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(e.id))
        .map(|p| p.economy.gross_product)
        .sum();
    let mut out = vec![
        ("treasury", e.treasury, i64::from(saved.treasury)),
        (
            "taxes in",
            e.ledger.taxes,
            i64::from(saved.unit.field_30[0]),
        ),
        ("gross", gross, i64::from(saved.unit.field_30[1] as i32)),
        (
            "maintenance",
            e.maintenance,
            i64::from(saved.budget_items[9]),
        ),
        ("tax empire", e.taxes.empire.raw(), saved.taxes[0]),
        ("tax system", e.taxes.system.raw(), saved.taxes[1]),
        ("tax planet", e.taxes.planet.raw(), saved.taxes[2]),
        (
            "region unrest",
            region_unrest(state, &e.name),
            region_unrest(next, &e.name),
        ),
    ];
    const ITEMS: [&str; 4] = [
        "item 0 grants",
        "item 1 mil grants",
        "item 2 research",
        "item 3 unrest",
    ];
    for (i, name) in ITEMS.iter().enumerate() {
        out.push((name, e.budget_items[i], i64::from(saved.budget_items[i])));
    }
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn compare_one_turn_with_the_next_save() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut loaded = Vec::new();
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = GameState::from_original(&data, &file, &config).unwrap();
        let players = Save::parse(&file, &data).unwrap().players(&file).unwrap();
        loaded.push((path.parent().map(Path::to_path_buf), file, state, players));
    }
    // name -> (exact, compared), for every empire turn and for those no
    // random event struck in either game.
    let mut tally: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut calm: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut misses = Vec::new();
    for pair in loaded.windows(2) {
        let (dir, file, a, _) = &pair[0];
        let (next_dir, next_file, b, next_players) = &pair[1];
        // One game, one turn on: the same map, and every empire one more
        // turn into its government.
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if dir != next_dir || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        let mut played = a.clone();
        played.advance(&[]);
        println!("{file} -> {next_file}");
        // The port draws its random numbers from its own streams, so the
        // events it strikes are not the original's; an empire either game
        // struck this turn cannot be expected to match.
        let struck = |s: &GameState| -> Vec<String> {
            s.events
                .active
                .iter()
                .filter(|v| v.first)
                .filter_map(|v| s.empires.iter().find(|e| e.id == v.empire))
                .map(|e| e.name.clone())
                .collect()
        };
        let (ours_struck, theirs_struck) = (struck(&played), struck(b));
        if !ours_struck.is_empty() || !theirs_struck.is_empty() {
            println!("  events struck: port {ours_struck:?}, save {theirs_struck:?}");
        }
        for e in played.empires.iter().filter(|e| e.alive) {
            let Some(p) = next_players
                .iter()
                .find(|p| p.slot < 32 && p.empire.name == e.name)
            else {
                continue;
            };
            let hit = ours_struck.contains(&e.name) || theirs_struck.contains(&e.name);
            for (name, ours, theirs) in figures(&played, e, &p.empire, b) {
                let count = |t: &mut BTreeMap<&str, (u32, u32)>| {
                    let t = t.entry(name).or_default();
                    t.1 += 1;
                    t.0 += u32::from(ours == theirs);
                };
                count(&mut tally);
                if !hit {
                    count(&mut calm);
                }
                if ours != theirs {
                    let mark = if hit { " (event)" } else { "" };
                    // The turn is the original's, of the save played from.
                    let turn = a.turn + 1;
                    misses.push(format!(
                        "  {name:<18} {:<14} {ours}/{theirs}{mark} (turn {turn})",
                        e.name
                    ));
                }
            }
        }
    }
    if tally.is_empty() {
        eprintln!("skipped: no two saves of one game a turn apart");
        return;
    }
    println!("exact matches (empire turns):");
    for (name, (exact, of)) in &tally {
        let (c, cof) = calm.get(name).copied().unwrap_or_default();
        println!("  {name:<18} {exact} of {of}   (no event: {c} of {cof})");
    }
    println!("misses (port/save):");
    for m in &misses {
        println!("{m}");
    }
}

/// Every owned planet's unrest (the highest of its regions' scores, whole
/// points) and tax rate (thousandths) after one turn of the port, against
/// the next save (row 9.8: the unrest differences pass 168 left). Run as
/// the probe above, with `planet_unrest` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn planet_unrest() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut loaded = Vec::new();
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = GameState::from_original(&data, &file, &config).unwrap();
        loaded.push((path.parent().map(Path::to_path_buf), file, state));
    }
    let (mut exact, mut of, mut taxes, mut gap) = (0u32, 0u32, 0u32, 0i64);
    // The regions' infrastructure (to a thousandth) goes by the same areas.
    let mut built = 0u32;
    for pair in loaded.windows(2) {
        let (dir, file, a) = &pair[0];
        let (next_dir, next_file, b) = &pair[1];
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if dir != next_dir || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        let mut played = a.clone();
        played.advance(&[]);
        println!("{file} -> {next_file}");
        for (si, (ours, theirs)) in played
            .galaxy
            .systems
            .iter()
            .zip(&b.galaxy.systems)
            .enumerate()
        {
            let (Some(ours), Some(theirs)) = (ours, theirs) else {
                continue;
            };
            for p in &ours.planets {
                let Some(q) = theirs.planets.iter().find(|q| q.orbit == p.orbit) else {
                    continue;
                };
                if p.owner.is_none() || p.owner != q.owner {
                    continue;
                }
                let u = |p: &moo3_sim::system::Planet| {
                    moo3_sim::government::planet_unrest(&p.body.regions).trunc()
                };
                let t = |p: &moo3_sim::system::Planet| {
                    (p.tax_rate * moo3_core::Fixed::from_int(1000)).trunc()
                };
                of += 1;
                exact += u32::from(u(p) == u(q));
                taxes += u32::from(t(p) == t(q));
                gap += (u(p) - u(q)).abs();
                let infra = |p: &moo3_sim::system::Planet| {
                    let first = p.body.regions.first().map(|r| r.infrastructure);
                    first.unwrap_or_default().to_f64()
                };
                let same = (infra(p) - infra(q)).abs() < 0.001;
                built += u32::from(same);
                if u(p) != u(q) || t(p) != t(q) || !same {
                    let regions = |p: &moo3_sim::system::Planet| -> Vec<String> {
                        p.body
                            .regions
                            .iter()
                            .map(|r| format!("{:.2}/{}", r.unrest.to_f64(), r.unrest_state))
                            .collect()
                    };
                    println!(
                        "  star {si} orbit {} owner {:?}: unrest {}/{} tax {}/{} infrastructure {:.3}/{:.3} regions {:?} / {:?}",
                        p.orbit,
                        p.owner,
                        u(p),
                        u(q),
                        t(p),
                        t(q),
                        infra(p),
                        infra(q),
                        regions(p),
                        regions(q)
                    );
                }
            }
        }
    }
    println!("planet unrest exact {exact} of {of} (gap {gap}), tax rates exact {taxes}, infrastructure {built} of {of}");
}

/// The sizes of the trade agreements proposed in a turn against what the
/// port works out from the save before it, with the star sets
/// (`Empire::shared_stars`, `near_stars`) and without them, and both sets
/// after one turn of the port against the next save's (U-10). Run as the
/// probe above, with `trade_sizes` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn trade_sizes() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let load = |path: &PathBuf| {
        let data = std::fs::read(path).unwrap();
        GameState::from_original(&data, &path.display().to_string(), &config).unwrap()
    };
    let offers = |s: &GameState| -> Vec<moo3_sim::diplomacy::Message> {
        let sides = s.diplomacy.relations.iter().flat_map(|r| &r.sides);
        sides
            .flat_map(|side| &side.read)
            .filter(|m| moo3_sim::diplomacy::trade_column(m.kind).is_some())
            .cloned()
            .collect()
    };
    let (mut with, mut without, mut of) = (0u32, 0u32, 0u32);
    let (mut shared, mut near, mut empires) = (0u32, 0u32, 0u32);
    let mut last: Option<(&PathBuf, GameState)> = None;
    for path in &saves {
        let b = load(path);
        let pair = last.take().filter(|(p, a)| {
            p.parent() == path.parent()
                && a.galaxy.stars == b.galaxy.stars
                && b.turn == a.turn + 1
                && a.empires.len() == b.empires.len()
        });
        if let Some((_, a)) = pair {
            let old = offers(&a);
            let mut bare = a.clone();
            for e in &mut bare.empires {
                e.shared_stars.clear();
                e.near_stars.clear();
            }
            for m in offers(&b) {
                // One sent this turn, not an answer coming back.
                let back = |o: &&moo3_sim::diplomacy::Message| (o.kind, o.from) == (m.kind, m.from);
                if old.iter().any(|o| back(&o) && o.to == m.to) {
                    continue;
                }
                let size = |s: &GameState| s.trade_offer(m.kind, m.from, m.to).map(|t| t.0);
                let (ours, before) = (size(&a), size(&bare));
                of += 1;
                with += u32::from(ours == Some(m.size));
                without += u32::from(before == Some(m.size));
                if ours != Some(m.size) || before != Some(m.size) {
                    println!(
                        "  turn {} kind {} {:?} to {:?}: {ours:?}, without the sets {before:?}, save {}",
                        b.turn, m.kind, m.from, m.to, m.size
                    );
                }
            }
            let mut played = a;
            played.advance(&[]);
            for (x, y) in played.empires.iter().zip(&b.empires) {
                empires += 1;
                shared += u32::from(x.shared_stars == y.shared_stars);
                near += u32::from(x.near_stars == y.near_stars);
                if x.near_stars != y.near_stars {
                    println!(
                        "  turn {} {}: near {:?}, save {:?}",
                        b.turn, x.name, x.near_stars, y.near_stars
                    );
                }
            }
        }
        last = Some((path, b));
    }
    println!("sizes exact {with} of {of}, without the star sets {without}");
    println!("after a turn: shared {shared} and near {near} of {empires} empires' sets exact");
}

/// Planets that match, planets, the port's sum, the save's sum and the
/// sum of the misses, for one figure of [`planet_money`].
type Tally = (u32, u32, i64, i64, i64);

/// Every owned planet's money after one turn of the port against the next
/// save: its gift (colony `+0xb0`) and flag (`+0xac`), balance (`+0x88`),
/// tax income (planet `+0x30`, the planets screen's AU), gross product,
/// ledger AU (`+0x68`), fixed costs, and what the ledger of its empire
/// shows (row 9.65: the gifts from planets). People's and computer players'
/// planets are counted apart: a person's orders are not in the saves.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn planet_money() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let show = std::env::var("MOO3_SHOW").is_ok();
    // Each pair of saves on its own thread.
    std::thread::scope(|scope| {
        for pair in saves.windows(2) {
            let config = &config;
            scope.spawn(move || {
                let load = |path: &PathBuf| {
                    let data = std::fs::read(path).unwrap();
                    GameState::from_original(&data, &path.display().to_string(), config).unwrap()
                };
                let (a, b) = (load(&pair[0]), load(&pair[1]));
                if a.galaxy.stars != b.galaxy.stars || b.turn != a.turn + 1 {
                    return;
                }
                let mut played = a.clone();
                played.advance(&[]);
                let mut out = format!("turn {} -> {}\n", a.turn + 1, b.turn + 1);
                let mut detail = String::new();
                let mut tally: BTreeMap<(bool, &str), Tally> = BTreeMap::new();
                for (s, (ours, theirs)) in
                    (played.galaxy.systems.iter().zip(&b.galaxy.systems)).enumerate()
                {
                    let (Some(ours), Some(theirs)) = (ours, theirs) else {
                        continue;
                    };
                    for p in &ours.planets {
                        let Some(q) = theirs.planets.iter().find(|q| q.orbit == p.orbit) else {
                            continue;
                        };
                        let Some(e) = p.owner.filter(|_| p.owner == q.owner) else {
                            continue;
                        };
                        let Some(empire) = b.empire(e) else {
                            continue;
                        };
                        let person = empire.controller == moo3_sim::empire::Controller::Human;
                        let f = |p: &moo3_sim::system::Planet| {
                            [
                                ("gift", p.budget.gift),
                                ("gift on", i64::from(p.budget.gift_on)),
                                ("balance", p.budget.balance),
                                ("income", p.budget.income),
                                ("gross", p.economy.gross_product),
                                ("ledger au", p.economy.au),
                                // Not the clean-up, which a save just read has no price for.
                                ("upkeep", p.budget.upkeep.iter().sum()),
                                ("granted", p.budget.granted),
                                ("industry", p.economy.industry.trunc()),
                                ("research", p.economy.research.trunc()),
                            ]
                        };
                        for ((name, x), (_, y)) in f(p).into_iter().zip(f(q)) {
                            let t = tally.entry((person, name)).or_default();
                            t.0 += u32::from(x == y);
                            t.1 += 1;
                            t.2 += x;
                            t.3 += y;
                            t.4 += (x - y).abs();
                        }
                        if show {
                            // What makes up the fixed costs and the product.
                            let d = |p: &moo3_sim::system::Planet| {
                                format!(
                                    "{:?} clean {} rate {:.3} {:?}",
                                    p.budget.upkeep,
                                    p.budget.pollution.cost(0),
                                    p.tax_rate.to_f64(),
                                    p.economy
                                )
                            };
                            detail += &format!(
                                "{s}.{} {e:?}\n   port {}\n   save {}\n",
                                p.orbit,
                                d(p),
                                d(q)
                            );
                        }
                        // The original's own gift from its own balance and
                        // income: the balance above ten turns of income.
                        let b = &q.budget;
                        let rule = if b.granted < 1 && b.balance > 1000 {
                            (b.balance - 10 * b.income).clamp(0, b.balance - 1000)
                        } else {
                            0
                        };
                        let t = tally.entry((person, "gift rule")).or_default();
                        t.0 += u32::from(rule == b.gift);
                        t.1 += 1;
                        t.2 += rule;
                        t.3 += b.gift;
                        t.4 += (rule - b.gift).abs();
                        if show && person {
                            let was = a.galaxy.systems[s]
                                .as_ref()
                                .unwrap()
                                .planets
                                .iter()
                                .find(|w| w.orbit == p.orbit)
                                .unwrap();
                            out += &format!(
                                "  {s}.{} was {:?}\n     port {:?}\n     save {:?}\n",
                                p.orbit,
                                f(was).map(|v| v.1),
                                f(p).map(|v| v.1),
                                f(q).map(|v| v.1)
                            );
                        }
                    }
                }
                for ((person, name), (same, of, x, y, gap)) in tally {
                    let who = if person { "person" } else { "computer" };
                    out += &format!(
                        "  {who:<9}{name:<12} {same:>4} of {of:<4} sum {x}/{y} gap {gap}\n"
                    );
                }
                println!("{out}");
                if show {
                    for ((x, y), z) in played.empires.iter().zip(&b.empires).zip(&a.empires) {
                        println!(
                            "empire {} {:?} {}: foot was {:.4} port {:.4} save {:.4}; military upkeep {}/{}; taxes {}/{}; gifts {}/{}; start {}/{}; treasury {}/{}",
                            b.turn + 1, x.id, x.name,
                            z.heavy_foot.to_f64(), x.heavy_foot.to_f64(), y.heavy_foot.to_f64(),
                            x.maintenance, y.maintenance,
                            x.ledger.taxes, y.ledger.taxes,
                            x.ledger.planet_gifts, y.ledger.planet_gifts,
                            x.ledger.start_treasury, y.ledger.start_treasury,
                            x.treasury, y.treasury,
                        );
                    }
                    println!("detail {}\n{detail}", a.turn + 1);
                }
            });
        }
    });
}

/// What spies do in a turn, over many dice: the `SpyMissions` rows, and
/// for each save how often each mission's reports come in one turn with
/// `MOO3_SPY_SEEDS` seeds (40), then how many technologies each empire in
/// it loses over ten turns with a quarter as many. Run as the probe above,
/// with `spy_missions` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn spy_missions() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let seeds = std::env::var("MOO3_SPY_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(40u64);
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let spies = &config.races.as_ref().unwrap().spies;
    println!("openness {:?}", spies.activity.map(|a| a.to_f64()));
    for m in &spies.missions {
        println!(
            "{} circle {} ops {} balls {} {} {:?} turns {} -> {} / {}",
            m.id, m.circle, m.ops, m.balls, m.class, m.modifiers, m.turns, m.source, m.target
        );
    }
    let told: std::collections::BTreeSet<&str> = spies
        .missions
        .iter()
        .flat_map(|m| [m.source.as_str(), m.target.as_str()])
        .filter(|s| !s.is_empty())
        .collect();
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let start = GameState::from_original(&data, &file, &config).unwrap();
        println!("\n{file}");
        for (i, o) in start.spies.offices.iter().enumerate() {
            for s in o.spies.iter().flatten().filter(|s| s.status != 0) {
                println!(
                    "  empire {i} spy in {:?}: circle {} status {} dagger {} cloak {} edge {:?}",
                    s.target,
                    s.circle,
                    s.status,
                    s.dagger,
                    s.cloak,
                    s.target.map(|t| o.advantage[t.0 as usize])
                );
            }
        }
        let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
        for seed in 0..seeds {
            let mut played = start.clone();
            played.seed = seed + 1;
            for r in &played.advance(&[]).reports {
                if told.contains(r.kind.as_str()) {
                    *kinds
                        .entry(format!("{} to {}", r.kind, r.empire.0))
                        .or_default() += 1;
                }
            }
        }
        println!("  one turn, {seeds} seeds: {kinds:#?}");
        // Ten turns: thefts by victim, and per turn the spies (home, in the
        // field, in prison) and those in the field in the save's person.
        let person = start
            .empires
            .iter()
            .find(|e| e.controller != moo3_sim::Controller::Ai)
            .map(|e| e.id);
        // The save's own dice, as a person who loads it and gives no orders.
        let mut own = start.clone();
        for _ in 0..15 {
            let report = own.advance(&[]);
            for r in report
                .reports
                .iter()
                .filter(|r| told.contains(r.kind.as_str()))
            {
                if Some(r.empire) == person {
                    println!(
                        "  own dice, turn {}: {} {:?}",
                        report.turn, r.kind, r.value1
                    );
                }
            }
        }
        let games = seeds / 4;
        let mut stolen: BTreeMap<u32, u32> = BTreeMap::new();
        let mut spies = [[0u32; 4]; 10];
        for seed in 0..games {
            let mut played = start.clone();
            played.seed = seed + 1;
            for turn in &mut spies {
                for r in &played.advance(&[]).reports {
                    if r.kind == "StealTechT" {
                        *stolen.entry(r.empire.0).or_default() += 1;
                    }
                }
                for s in played.spies.offices.iter().flat_map(|o| &o.spies) {
                    let Some(s) = s else { continue };
                    turn[match s.status {
                        0 => 0,
                        4 => 2,
                        _ => 1,
                    }] += 1;
                    turn[3] += u32::from(!matches!(s.status, 0 | 4) && s.target == person);
                }
            }
        }
        println!("  ten turns, {games} seeds: thefts by victim {stolen:?}");
        for (i, t) in spies.iter().enumerate() {
            let mean = t.map(|n| f64::from(n) / games.max(1) as f64);
            println!(
                "    after {} turns: home, field, prison, in person {mean:.2?}",
                i + 1
            );
        }
    }
}

/// Each spy one turn on from each save, over `MOO3_SPY_SEEDS` seeds (100):
/// whom the computers send theirs to, what becomes of the spies in the
/// save's person, and how many technologies it loses in the turn. To set
/// against what the original's next save has. Run as the probe above, with
/// `spy_moves` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn spy_moves() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let seeds = std::env::var("MOO3_SPY_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(100u64);
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    type Counts = BTreeMap<String, u32>;
    std::thread::scope(|scope| {
        let runs: Vec<_> = saves
            .iter()
            .map(|path| {
                let config = &config;
                scope.spawn(move || {
                    let data = std::fs::read(path).unwrap();
                    let file = path.display().to_string();
                    let start = GameState::from_original(&data, &file, config).unwrap();
                    let person = start
                        .empires
                        .iter()
                        .find(|e| e.controller != moo3_sim::Controller::Ai)
                        .map(|e| e.id);
                    let mut counts = Counts::new();
                    let mut count = |line: String| *counts.entry(line).or_default() += 1;
                    for seed in 0..seeds {
                        let mut played = start.clone();
                        played.seed = seed + 1;
                        let report = played.advance(&[]);
                        let stolen = report
                            .reports
                            .iter()
                            .filter(|r| r.kind == "StealTechT" && Some(r.empire) == person)
                            .count();
                        count(format!("thefts from the person: {stolen}"));
                        for (i, o) in start.spies.offices.iter().enumerate() {
                            for (k, s) in o.spies.iter().enumerate() {
                                let Some(s) = s else { continue };
                                let name = format!("empire {i} spy {k} circle {}", s.circle);
                                let now = played.spies.offices[i].spies[k].as_ref();
                                let now = now.filter(|n| n.name == s.name);
                                if s.status != 0 && s.target == person {
                                    let to = now.map_or(-1, |n| i32::from(n.status));
                                    count(format!("{name} in the person, {} -> {to}", s.status));
                                } else if s.status == 0 && Some(s.owner) != person {
                                    match now {
                                        Some(n) if n.target != s.target => count(format!(
                                            "{name} sent to {:?}, now {}",
                                            n.target, n.status
                                        )),
                                        Some(_) => {}
                                        None => count(format!("{name} gone")),
                                    }
                                }
                            }
                        }
                    }
                    (file, counts)
                })
            })
            .collect();
        for run in runs {
            let (file, counts) = run.join().unwrap();
            println!("\n{file}, {seeds} seeds: status -1 gone, 0 home, 3 field, 4 prison");
            for (line, n) in counts {
                println!("  {n:4} {line}");
            }
        }
    });
}

/// What becomes of every computer empire's spies in a turn, pooled over
/// all pairs of saves a turn apart: how often the original's next save has
/// each fate, against how often the port gives it over `MOO3_SPY_SEEDS`
/// seeds (50). Also the mean change of the luck, loyalty and `fingered` of
/// spies who stay in the field or in prison. Run as the probe above, with
/// `spy_fates` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn spy_fates() {
    use moo3_sim::spies::Spy;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let seeds = std::env::var("MOO3_SPY_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50u64);
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let load = |path: &PathBuf| {
        let data = std::fs::read(path).unwrap();
        GameState::from_original(&data, &path.display().to_string(), &config).unwrap()
    };
    let word = |status: u8| match status {
        0 => "home",
        4 => "prison",
        _ => "field",
    };
    // A spy's place now, and whether it was sent somewhere this turn.
    let fate = |was: &Spy, now: Option<&Spy>| -> String {
        let now = now.filter(|n| n.name == was.name && n.cost == was.cost);
        match (word(was.status), now) {
            ("home", Some(n)) if n.target == was.target && n.status == 0 => "home stays".into(),
            ("home", Some(n)) => format!("sent, then {}", word(n.status)),
            ("home", None) => "home, then gone".into(),
            (from, Some(n)) => format!("{from} to {}", word(n.status)),
            (from, None) => format!("{from} to gone"),
        }
    };
    // Per fate: the original's count and the port's mean; per figure of
    // those who stay: sums and counts of both.
    let mut fates: BTreeMap<String, (u32, f64)> = BTreeMap::new();
    let mut figures: BTreeMap<String, [f64; 4]> = BTreeMap::new();
    let mut pairs = 0;
    for pair in saves.windows(2) {
        if pair[0].parent() != pair[1].parent() {
            continue;
        }
        let (a, b) = (load(&pair[0]), load(&pair[1]));
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if !later || a.galaxy.stars != b.galaxy.stars {
            continue;
        }
        pairs += 1;
        let mut tell = |next: &GameState, original: bool, share: f64| {
            for (i, o) in a.spies.offices.iter().enumerate() {
                if a.empires.get(i).map(|e| e.controller) != Some(moo3_sim::Controller::Ai) {
                    continue;
                }
                for (k, s) in o.spies.iter().enumerate() {
                    let Some(s) = s else { continue };
                    let now = next.spies.offices[i].spies.get(k).and_then(Option::as_ref);
                    let f = fates.entry(fate(s, now)).or_default();
                    if original {
                        f.0 += 1;
                    } else {
                        f.1 += share;
                    }
                    let Some(n) = now.filter(|n| n.name == s.name && n.status == s.status) else {
                        continue;
                    };
                    let place = word(s.status);
                    for (what, change) in [
                        ("luck", n.luck - s.luck),
                        ("loyalty", n.loyalty - s.loyalty),
                        ("fingered", n.fingered - s.fingered),
                        ("exposed", i64::from(n.exposed) - i64::from(s.exposed)),
                    ] {
                        let f = figures.entry(format!("{place}, {what}")).or_default();
                        let at = if original { 0 } else { 2 };
                        f[at] += change as f64 * share;
                        f[at + 1] += share;
                    }
                }
            }
        };
        tell(&b, true, 1.0);
        for seed in 0..seeds {
            let mut played = a.clone();
            played.seed = seed + 1;
            played.advance(&[]);
            tell(&played, false, 1.0 / seeds as f64);
        }
    }
    println!("{pairs} pairs of saves, {seeds} seeds");
    for (what, (original, port)) in fates {
        println!("  {what}: original {original}, port {port:.1}");
    }
    for (what, [a, n, b, m]) in figures {
        println!(
            "  staying in {what}: original {:+.2} ({n:.0}), port {:+.2} ({m:.0})",
            a / n.max(1.0),
            b / m.max(1.0)
        );
    }
}
