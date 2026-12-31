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
//! ignored by default (`parity_floors` is the test). Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... cargo test -p moo3-sim --release --test autosave_compare -- --ignored --nocapture
//! ```
//!
//! To look at another figure, add a line to `figures` in
//! `common/figures.rs` (and keep it when
//! the pass is done, so the next pass measures it too).

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{figures, Counts};
use moo3_sim::GameState;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn compare_one_turn_with_the_next_save() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let mut played = turn.a.clone();
        played.advance(&[]);
        let (mut counts, mut calm) = (Counts::default(), Counts::default());
        let mut misses = Vec::new();
        figures::empires(turn, &played, &mut counts, &mut calm, &mut misses);
        let mut head = format!("{} -> {}", turn.file, turn.next_file);
        let (ours, theirs) = (figures::struck(&played), figures::struck(&turn.b));
        if !ours.is_empty() || !theirs.is_empty() {
            head += &format!("\n  events struck: port {ours:?}, save {theirs:?}");
        }
        (head, counts, calm, misses)
    });
    if turns.is_empty() {
        eprintln!("skipped: no two saves of one game a turn apart");
        return;
    }
    let (mut tally, mut calm) = (Counts::default(), Counts::default());
    for (head, counts, quiet, _) in &turns {
        println!("{head}");
        tally.join(counts);
        calm.join(quiet);
    }
    println!("exact matches (empire turns):");
    for (name, (exact, of)) in &tally.0 {
        let (c, cof) = calm.get(name);
        println!("  {name:<25} {exact} of {of}   (no event: {c} of {cof})");
    }
    println!("misses (port/save):");
    for m in turns.iter().flat_map(|t| &t.3) {
        println!("{m}");
    }
}

/// Every owned planet's unrest, tax rate and infrastructure after one turn
/// of the port, against the next save (row 9.8: the unrest differences pass
/// 168 left). Run as the probe above, with `planet_unrest` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn planet_unrest() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let mut played = turn.a.clone();
        played.advance(&[]);
        let (mut counts, mut out) = (Counts::default(), Vec::new());
        out.push(format!("{} -> {}", turn.file, turn.next_file));
        let gap = figures::unrest(&played, &turn.b, &mut counts, &mut out);
        (counts, out, gap)
    });
    let (mut all, mut gap) = (Counts::default(), 0);
    for (counts, out, wide) in &turns {
        all.join(counts);
        gap += wide;
        out.iter().for_each(|l| println!("{l}"));
    }
    let (exact, of) = all.get("planet unrest");
    println!(
        "planet unrest exact {exact} of {of} (gap {gap}), tax rates exact {}, infrastructure {} of {of}",
        all.get("planet tax rate").0,
        all.get("planet infrastructure").0
    );
}

/// The sizes of the trade agreements proposed in a turn against what the
/// port works out from the save before it, and both star sets after one
/// turn of the port against the next save's (U-10). Run as the probe above,
/// with `trade_sizes` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn trade_sizes() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let (mut counts, mut out) = (Counts::default(), Vec::new());
        figures::trade_sizes(turn, &mut counts, &mut out);
        let mut played = turn.a.clone();
        played.advance(&[]);
        figures::star_sets(turn, &played, &mut counts, &mut out);
        (counts, out)
    });
    let mut all = Counts::default();
    for (counts, out) in &turns {
        all.join(counts);
        out.iter().for_each(|l| println!("{l}"));
    }
    let (with, of) = all.get("trade size");
    let without = all.get("trade size, no star sets").0;
    println!("sizes exact {with} of {of}, without the star sets {without}");
    let (shared, empires) = all.get("shared stars");
    let near = all.get("near stars").0;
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
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let config = common::config();
    let show = std::env::var("MOO3_SHOW").is_ok();
    // Each pair of saves on its own thread.
    std::thread::scope(|scope| {
        for pair in saves.windows(2) {
            let config = &config;
            scope.spawn(move || {
                let load = |path: &Path| common::load(path, config);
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
let f = figures::money;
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
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let seeds = std::env::var("MOO3_SPY_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(40u64);
    let config = common::config();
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
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let seeds = std::env::var("MOO3_SPY_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(100u64);
    let config = common::config();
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
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let seeds = std::env::var("MOO3_SPY_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50u64);
    let config = common::config();
    let load = |path: &PathBuf| common::load(path, &config);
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

/// The missions' and spies' reports to each save's person over one turn,
/// against those in the situation report of the original's next save: per
/// kind the original's count, the port's mean over `MOO3_SPY_SEEDS` seeds
/// (8) and how many spreads apart they are. Only the pairs with a spy in
/// the field that the person owns or suffers count, as no other can have a
/// mission. `MOO3_SPY_STEP` (1) takes every so-many-th pair. Run as the
/// probe above, with `spy_reports` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn spy_reports() {
    let number = |name: &str, or: u64| {
        let set = std::env::var(name).ok();
        set.and_then(|s| s.parse().ok()).unwrap_or(or)
    };
    let (seeds, step) = (
        number("MOO3_SPY_SEEDS", 8),
        number("MOO3_SPY_STEP", 1) as usize,
    );
    let saves = common::saves();
    let config = common::config();
    let missions = &config.races.as_ref().unwrap().spies.missions;
    let told: std::collections::BTreeSet<&str> = missions
        .iter()
        .flat_map(|m| [m.source.as_str(), m.target.as_str()])
        .filter(|s| !s.is_empty())
        .collect();
    let counts = |kind: &str| told.contains(kind) || kind.starts_with("Spy");
    let pairs: Vec<&[PathBuf]> = saves.windows(2).step_by(step).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Per kind: the original's count, the port's sum, and its sum of
    // variances; then the pairs and the spies in the field.
    let all = std::sync::Mutex::new((BTreeMap::<String, [f64; 3]>::new(), [0usize; 3]));
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(pair) = pairs.get(i) else { break };
                if pair[0].parent() != pair[1].parent() {
                    continue;
                }
                let name = pair[1].display().to_string();
                let data = std::fs::read(&pair[1]).unwrap();
                let Ok(save) = moo3_data::gam::Save::parse(&name, &data) else {
                    continue;
                };
                let old = std::fs::read(&pair[0]).unwrap();
                let turn = |d: &[u8]| {
                    let s = moo3_data::gam::Save::parse(&name, d).ok()?;
                    s.turn(&name).ok()
                };
                if turn(&old).map(|t| t + 1) != turn(&data) {
                    continue;
                }
                let Ok(start) = GameState::from_original(&old, &name, &config) else {
                    continue;
                };
                let Some(person) = start
                    .empires
                    .iter()
                    .find(|e| e.controller != moo3_sim::Controller::Ai)
                    .map(|e| e.id)
                else {
                    continue;
                };
                let (mut own, mut foes) = (0, 0);
                for s in start.spies.offices.iter().flat_map(|o| &o.spies).flatten() {
                    if !matches!(s.status, 0 | 4) {
                        own += usize::from(s.owner == person);
                        foes += usize::from(s.target == Some(person));
                    }
                }
                if own + foes == 0 {
                    continue;
                }
                let Ok(small) = save.small_sections(&name) else {
                    continue;
                };
                let mut found: BTreeMap<String, [f64; 3]> = BTreeMap::new();
                for item in small.sit_rep.items.iter().filter(|r| counts(&r.kind)) {
                    found.entry(item.kind.clone()).or_default()[0] += 1.0;
                }
                let mut squares: BTreeMap<String, f64> = BTreeMap::new();
                for seed in 0..seeds {
                    let mut played = start.clone();
                    played.seed = seed * 1000 + i as u64 + 1;
                    let mut here: BTreeMap<String, f64> = BTreeMap::new();
                    for r in &played.advance(&[]).reports {
                        if r.empire == person && counts(r.kind.as_str()) {
                            *here.entry(r.kind.to_string()).or_default() += 1.0;
                        }
                    }
                    for (kind, n) in here {
                        found.entry(kind.clone()).or_default()[1] += n / seeds as f64;
                        *squares.entry(kind).or_default() += n * n / seeds as f64;
                    }
                }
                for (kind, f) in &mut found {
                    let spread = squares.get(kind).copied().unwrap_or(0.0) - f[1] * f[1];
                    f[2] = spread * seeds as f64 / (seeds - 1).max(1) as f64;
                }
                let mut all = all.lock().unwrap();
                for (kind, f) in found {
                    let t = all.0.entry(kind).or_default();
                    (0..3).for_each(|k| t[k] += f[k]);
                }
                all.1[0] += 1;
                all.1[1] += own;
                all.1[2] += foes;
            });
        }
    });
    let (kinds, [pairs, own, foes]) = all.into_inner().unwrap();
    println!("{pairs} pairs, {seeds} seeds; turns of spies in the field: the person's {own}, in the person {foes}");
    for (kind, [original, port, spread]) in kinds {
        // The original's one roll and the port's mean of `seeds` rolls.
        let sd = (spread * (1.0 + 1.0 / seeds as f64)).sqrt().max(0.5);
        println!(
            "  {kind:<26} original {original:>5}  port {port:>7.1}  {:+.1} spreads",
            (original - port) / sd
        );
    }
}

/// Each computer spy's own odds, from the spies' part of the turn alone: from
/// every save of the original, with the spies sent where its next save says,
/// over `MOO3_SPY_SEEDS` seeds (40). Per fate the original's count, the port's
/// expected one with how many spreads apart they are, and the same by the rule
/// until protocol 127. A spy sent to the empire it was at last is left out: if
/// it fails, the next save does not show it was sent. First, how many
/// of the edges and risks in the next save a whole turn from every
/// `MOO3_SPY_STEP`-th save (10) works out alike. Run as the probe above, with
/// `spy_odds` for the test name.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn spy_odds() {
    use moo3_sim::spies::{order, status, Spy};
    use moo3_sim::PastRules;
    let number = |name: &str, or: u64| {
        let set = std::env::var(name).ok();
        set.and_then(|s| s.parse().ok()).unwrap_or(or)
    };
    let seeds = number("MOO3_SPY_SEEDS", 40);
    let step = number("MOO3_SPY_STEP", 10) as usize;
    let saves = common::saves();
    let config = common::config();
    let word = |status: u8| match status {
        status::BENCH => "home",
        status::PRISON => "prison",
        _ => "field",
    };
    let same = |a: &Spy, b: &Spy| a.name == b.name && a.cost == b.cost;
    let at = |s: &GameState, i: usize, k: usize| -> Option<Spy> {
        s.spies.offices.get(i)?.spies.get(k)?.clone()
    };
    let pairs: Vec<&[PathBuf]> = saves.windows(2).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Per fate: the original's count, then expected count and variance now and
    // by the older rule; per figure: alike, all.
    type Fates = BTreeMap<String, [f64; 5]>;
    let all = std::sync::Mutex::new((Fates::new(), BTreeMap::<String, [u32; 2]>::new(), 0));
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(pair) = pairs.get(i) else { break };
                let Some(turn) = common::Turn::load(pair, &config) else {
                    continue;
                };
                let (mut a, b) = (turn.a, turn.b);
                let mut alike: BTreeMap<String, [u32; 2]> = BTreeMap::new();
                if i % step == 0 {
                    let mut played = a.clone();
                    played.advance(&[]);
                    for (e, office) in b.spies.offices.iter().enumerate() {
                        for t in b.empires.iter().filter(|t| t.alive) {
                            let t = t.id.0 as usize;
                            let ours = &played.spies.offices[e];
                            for (what, x, y) in [
                                ("edge", office.advantage[t], ours.advantage[t]),
                                ("risk", office.risk[t], ours.risk[t]),
                            ] {
                                let n = alike.entry(what.into()).or_default();
                                n[0] += u32::from(x == y);
                                n[1] += 1;
                                let n = alike.entry(format!("{what} not 0")).or_default();
                                n[0] += u32::from(x == y && x != 0);
                                n[1] += u32::from(x != 0);
                            }
                        }
                    }
                }
                // The computers' spies, sent as the original sent them.
                let mut spies: Vec<(usize, usize, Spy, bool)> = Vec::new();
                for e in 0..a.spies.offices.len() {
                    if a.empires.get(e).map(|e| e.controller) != Some(moo3_sim::Controller::Ai) {
                        continue;
                    }
                    for k in 0..a.spies.offices[e].spies.len() {
                        let Some(s) = at(&a, e, k) else { continue };
                        let now = at(&b, e, k).filter(|n| same(n, &s));
                        let to = now.and_then(|n| {
                            let went = n.target != s.target || n.status != status::BENCH;
                            n.target.filter(|_| s.status == status::BENCH && went)
                        });
                        if let (Some(to), Some(spy)) = (to, &mut a.spies.offices[e].spies[k]) {
                            spy.order = order::INSERT;
                            spy.order_target = Some(to);
                        }
                        // One on the bench and not sent rolls only its luck.
                        if to.map_or(s.status != status::BENCH, |to| s.target != Some(to)) {
                            spies.push((e, k, s, to.is_some()));
                        }
                    }
                }
                let fate = |s: &Spy, sent: bool, now: Option<Spy>| {
                    let from = if sent { "sent" } else { word(s.status) };
                    let to = now
                        .filter(|n| same(n, s))
                        .map_or("gone", |n| word(n.status));
                    format!("{from} to {to}")
                };
                let mut fates = Fates::new();
                for (e, k, s, sent) in &spies {
                    fates.entry(fate(s, *sent, at(&b, *e, *k))).or_default()[0] += 1.0;
                }
                for (way, older) in [false, true].into_iter().enumerate() {
                    let past = if older {
                        PastRules::ALL[0]
                    } else {
                        PastRules::default()
                    };
                    let mut odds: Vec<BTreeMap<String, f64>> = vec![BTreeMap::new(); spies.len()];
                    for seed in 0..seeds {
                        let mut played = a.clone();
                        played.seed = seed * 100_000 + i as u64 + 1;
                        played.play_spies(past);
                        for ((e, k, s, sent), odds) in spies.iter().zip(&mut odds) {
                            let f = fate(s, *sent, at(&played, *e, *k));
                            *odds.entry(f).or_default() += 1.0 / seeds as f64;
                        }
                    }
                    // One sent and lost at once looks like one lost on the
                    // bench in the next save, so the odds of a spy sent are
                    // those of one still there.
                    for odds in &mut odds {
                        let left = 1.0 - odds.remove("sent to gone").unwrap_or(0.0);
                        odds.values_mut()
                            .filter(|_| left > 0.0)
                            .for_each(|p| *p /= left);
                    }
                    for (f, p) in odds.into_iter().flatten() {
                        let n = fates.entry(f).or_default();
                        n[1 + 2 * way] += p;
                        n[2 + 2 * way] += p * (1.0 - p);
                    }
                }
                let mut all = all.lock().unwrap();
                for (f, n) in fates {
                    let t = all.0.entry(f).or_default();
                    (0..5).for_each(|k| t[k] += n[k]);
                }
                for (what, n) in alike {
                    let t = all.1.entry(what).or_default();
                    (0..2).for_each(|k| t[k] += n[k]);
                }
                all.2 += 1;
            });
        }
    });
    let (fates, alike, pairs) = all.into_inner().unwrap();
    println!("{pairs} pairs of saves, {seeds} seeds");
    for (what, [n, of]) in alike {
        println!("  {what}: {n} of {of} as in the next save after a turn");
    }
    for (what, [original, now, v, then, w]) in fates {
        let apart = |x: f64, v: f64| (original - x) / v.sqrt().max(0.5);
        println!(
            "  {what:<16} original {original:>5}  port {now:>7.1} {:+.1} spreads  by the older rule {then:>7.1} {:+.1}",
            apart(now, v),
            apart(then, w)
        );
    }
}
