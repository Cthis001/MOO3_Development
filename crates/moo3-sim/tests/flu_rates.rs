//! How often planets and empires get forced labourers (FLUs), the port's dice
//! beside the original's own saves (`docs/plans/flu-rates.md`): measuring
//! tools.
//!
//! `MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR="folder;folder" SEEDS=40 cargo test
//! --release -p moo3-sim --test flu_rates -- --ignored --nocapture in_saves`

#![allow(clippy::unwrap_used)]

mod common;

use moo3_sim::economy::AreaKind;
use moo3_sim::specials::Class;
use moo3_sim::{Controller, Empire, GalaxyConfig, GameState};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FIGURES: [&str; 11] = [
    "gained by areas",
    "lost by areas",
    "areas that gained",
    "held by areas",
    "mines",
    "farms",
    "industry",
    "recreation",
    "government",
    "research",
    "empire's own",
];
const WHO: [&str; 3] = [
    "the person, no generator",
    "computers, no generator",
    "empires with a generator",
];
type Row = [f64; FIGURES.len()];

fn number(name: &str, or: u64) -> u64 {
    std::env::var(name).map_or(or, |s| s.parse().unwrap())
}

/// Which row of [`WHO`] an empire is in, by its planets before the turn.
fn who(s: &GameState, e: &Empire) -> usize {
    let mut planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
    let generator = planets.any(|p| {
        p.owner == Some(e.id)
            && p.body
                .regions
                .iter()
                .any(|r| r.specials.iter().any(|s| s.class == Class::FluGenerator))
    });
    match (generator, e.controller == Controller::Human) {
        (true, _) => 2,
        (_, true) => 0,
        _ => 1,
    }
}

/// The figures of each group of empires, `after` a turn from `before`.
fn figures(before: &GameState, after: &GameState) -> [Row; 3] {
    let mut out = [[0.0; FIGURES.len()]; 3];
    let group: Vec<usize> = before.empires.iter().map(|e| who(before, e)).collect();
    for (e, &g) in after.empires.iter().zip(&group) {
        out[g][10] += e.labourers.len() as f64;
    }
    for (a, b) in before.galaxy.systems.iter().zip(&after.galaxy.systems) {
        let (Some(a), Some(b)) = (a, b) else { continue };
        for p in &a.planets {
            let Some(q) = b.planets.iter().find(|q| q.orbit == p.orbit) else {
                continue;
            };
            let Some(owner) = p.owner.filter(|_| p.owner == q.owner) else {
                continue;
            };
            // The natives' owner is no empire.
            let Some(at) = before.empires.iter().position(|e| e.id == owner) else {
                continue;
            };
            let row = &mut out[group[at]];
            for (r, t) in p.body.regions.iter().zip(&q.body.regions) {
                for slot in 0..2 {
                    let was = r.labourers[slot].len() as f64;
                    let is = t.labourers[slot].len() as f64;
                    row[0] += (is - was).max(0.0);
                    row[1] += (was - is).max(0.0);
                    row[2] += f64::from(u8::from(is > was));
                    row[3] += is;
                    let kind = match t.areas.0[slot] {
                        Some(AreaKind::Mine) => 4,
                        Some(AreaKind::Farm) => 5,
                        Some(AreaKind::Industry) => 6,
                        Some(AreaKind::Recreation) => 7,
                        Some(AreaKind::Government) => 8,
                        Some(AreaKind::Research) => 9,
                        _ => continue,
                    };
                    row[kind] += is;
                }
            }
        }
    }
    out
}

/// The labourers each planet's areas gained, by its owner, people and place.
fn gained(before: &GameState, after: &GameState) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (star, (a, b)) in before
        .galaxy
        .systems
        .iter()
        .zip(&after.galaxy.systems)
        .enumerate()
    {
        let (Some(a), Some(b)) = (a, b) else { continue };
        for p in a.planets.iter().filter(|p| p.owner.is_some()) {
            let Some(q) = b.planets.iter().find(|q| q.orbit == p.orbit) else {
                continue;
            };
            let people: i64 = p.body.regions.iter().map(|r| r.population.trunc()).sum();
            for (i, (r, t)) in p.body.regions.iter().zip(&q.body.regions).enumerate() {
                for slot in 0..2 {
                    let n = t.labourers[slot]
                        .len()
                        .saturating_sub(r.labourers[slot].len());
                    if n > 0 {
                        out.push((
                            format!(
                                "{:?} star {star} orbit {} people {people} region {i} {:?}",
                                p.owner.unwrap(),
                                p.orbit,
                                t.areas.0[slot]
                            ),
                            n,
                        ));
                    }
                }
            }
        }
    }
    out
}

/// `first` played a turn with the dice `die`.
fn play(first: &GameState, die: u64) -> GameState {
    let mut s = first.clone();
    s.seed = s
        .seed
        .wrapping_add((die + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    s.advance(&[]);
    s
}

/// `f` of every number below `n`, on half the machine's threads, in order.
fn spread<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let out = f(i);
                done.lock().unwrap().insert(i, out);
            });
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

/// The original's sums, the port's mean sums and the variance chance gives
/// the difference.
#[derive(Default, Clone)]
struct Sums {
    turns: usize,
    rows: [[(f64, f64, f64); FIGURES.len()]; 3],
}

impl Sums {
    /// `theirs`: the original's results of one start. `ours`: the port's.
    fn add(&mut self, theirs: &[[Row; 3]], ours: &[[Row; 3]]) {
        let (n, m) = (theirs.len() as f64, ours.len() as f64);
        self.turns += theirs.len();
        for g in 0..3 {
            for f in 0..FIGURES.len() {
                let mean = ours.iter().map(|o| o[g][f]).sum::<f64>() / m;
                let var = ours.iter().map(|o| (o[g][f] - mean).powi(2)).sum::<f64>() / (m - 1.0);
                let t = &mut self.rows[g][f];
                t.0 += theirs.iter().map(|o| o[g][f]).sum::<f64>();
                t.1 += mean * n;
                t.2 += var * n + var / m * n * n;
            }
        }
    }

    fn print(&self, name: &str) {
        println!("== {name}: {} turns of the original", self.turns);
        for (who, row) in WHO.iter().zip(&self.rows) {
            if row.iter().all(|t| t.0 == 0.0 && t.1 == 0.0) {
                continue;
            }
            println!("  {who}");
            for (figure, &(o, p, var)) in FIGURES.iter().zip(row) {
                let z = if var > 0.0 { (o - p) / var.sqrt() } else { 0.0 };
                println!("    {figure:<18} original {o:>9.0}  port {p:>9.1}  {z:>5.1} sd");
            }
        }
    }
}

fn ready() -> Option<GalaxyConfig> {
    if std::env::var("MOO3_INSTALL_DIR").is_err() {
        eprintln!("skipped: set MOO3_INSTALL_DIR and the saves");
        return None;
    }
    Some(common::config())
}

/// Every pair of saves a turn apart under `MOO3_COMPARE_DIR`, by folder.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and MOO3_COMPARE_DIR"]
fn flus_in_saves() {
    let Some(config) = ready() else { return };
    let dice = number("SEEDS", 40);
    let mut all = Sums::default();
    for dir in std::env::var("MOO3_COMPARE_DIR").unwrap().split(';') {
        let saves = common::saves_under(vec![PathBuf::from(dir)]);
        let turns = common::each_turn(&saves, &config, |t| {
            let ours: Vec<_> = (0..dice).map(|d| figures(&t.a, &play(&t.a, d))).collect();
            // The person's areas: what each gained, and the port's mean.
            let me =
                t.a.empires
                    .iter()
                    .find(|e| e.controller == Controller::Human);
            let mut mine: BTreeMap<String, [f64; 2]> = BTreeMap::new();
            if let Some(me) = me {
                let own = format!("{:?} ", me.id);
                let runs: Vec<_> = (0..dice).map(|d| gained(&t.a, &play(&t.a, d))).collect();
                let theirs = gained(&t.a, &t.b);
                let all = std::iter::once((0, 1.0, &theirs))
                    .chain(runs.iter().map(|r| (1, 1.0 / dice as f64, r)));
                for (side, weight, list) in all {
                    for (at, n) in list.iter().filter(|(at, _)| at.starts_with(&own)) {
                        let at = at.replace(&own, "");
                        let part: Vec<&str> = at.split(' ').collect();
                        let at = format!("star {} orbit {} {}", part[1], part[3], part[8]);
                        mine.entry(at).or_default()[side] += *n as f64 * weight;
                    }
                }
            }
            (figures(&t.a, &t.b), ours, mine)
        });
        let mut here = Sums::default();
        let mut mine: BTreeMap<String, [f64; 2]> = BTreeMap::new();
        for (theirs, ours, own) in &turns {
            here.add(&[*theirs], ours);
            all.add(&[*theirs], ours);
            for (at, [o, p]) in own {
                let t = mine.entry(at.clone()).or_default();
                t[0] += o;
                t[1] += p;
            }
        }
        here.print(dir);
        for (at, [o, p]) in &mine {
            println!("  the person's {at}: gained, original {o:.0}, port {p:.2}");
        }
    }
    all.print("all");
}

/// One save (`FIRST`) played a turn in the original with many dice: every
/// save in the folder `NEXT` whose name starts with `PRE`.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR, FIRST and NEXT"]
fn flus_of_one_save() {
    let Some(config) = ready() else { return };
    let first = common::load(&PathBuf::from(std::env::var("FIRST").unwrap()), &config);
    let pre = std::env::var("PRE").unwrap_or_default();
    // Every planet's people and every empire's money, to tell games apart.
    let mark = |s: &GameState| -> Vec<String> {
        let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
        let regions = planets.flat_map(|p| &p.body.regions);
        let people = regions.map(|r| format!("{:?}", r.population));
        let money = s.empires.iter().map(|e| e.treasury.to_string());
        people.chain(money).collect()
    };
    let (mut theirs, mut marks) = (Vec::new(), Vec::new());
    let mut gains = Vec::new();
    for path in common::saves_under(vec![PathBuf::from(std::env::var("NEXT").unwrap())]) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with(&pre) {
            continue;
        }
        let next = common::load(&path, &config);
        // The same dice played twice count once.
        let m = mark(&next);
        if marks.contains(&m) {
            println!("{name}: as one before");
            continue;
        }
        marks.push(m);
        theirs.push(figures(&first, &next));
        gains.push(gained(&first, &next));
    }
    let (ours, our_gains): (Vec<_>, Vec<_>) = spread(number("SEEDS", 200) as usize, |d| {
        let next = play(&first, d as u64);
        (figures(&first, &next), gained(&first, &next))
    })
    .into_iter()
    .unzip();
    let mut sums = Sums::default();
    sums.add(&theirs, &ours);
    sums.print(&pre);
    // Where they went, a turn, by planet.
    let mut by: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    for (side, all) in [&gains, &our_gains].into_iter().enumerate() {
        for (planet, n) in all.iter().flatten() {
            by.entry(planet.clone()).or_default()[side] += *n as f64 / all.len() as f64;
        }
    }
    for (planet, [o, p]) in by.iter().filter(|(_, [o, p])| o + p > 0.05) {
        println!("  {planet}: gained a turn, original {o:.2}, port {p:.2}");
    }
}

/// The person's capital and own labourers a turn after `KEPT_SAVES` (split
/// by `;`), over many dice.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn flus_of_the_person() {
    let Some(config) = ready() else { return };
    for path in std::env::var("KEPT_SAVES").unwrap().split(';') {
        let first = common::load(Path::new(path), &config);
        let human = |e: &&Empire| e.controller == Controller::Human;
        let me = first.empires.iter().find(human).unwrap();
        println!(
            "{path}: turn {}, own {}, slave oppression {}",
            first.turn + 1,
            me.labourers.len(),
            me.slave_oppression
        );
        let planets = |s: &GameState| -> Vec<(String, i64, Vec<[usize; 2]>)> {
            let systems = s.galaxy.systems.iter().flatten();
            systems
                .flat_map(|s| &s.planets)
                .filter(|p| p.owner == Some(me.id))
                .map(|p| {
                    let regions = &p.body.regions;
                    (
                        p.name.clone(),
                        regions.iter().map(|r| r.population.trunc()).sum(),
                        regions
                            .iter()
                            .map(|r| [r.labourers[0].len(), r.labourers[1].len()])
                            .collect(),
                    )
                })
                .collect()
        };
        for (name, people, held) in planets(&first) {
            println!("  {name}: people {people}, held {held:?}");
        }
        let dice = number("SEEDS", 1000) as usize;
        let runs = spread(dice, |d| {
            let s = play(&first, d as u64);
            let own = s.empires.iter().find(human).unwrap().labourers.len();
            let held: usize = planets(&s).iter().flat_map(|p| &p.2).flatten().sum();
            (own, held)
        });
        let mut seen: BTreeMap<(usize, usize), u32> = BTreeMap::new();
        for r in runs {
            *seen.entry(r).or_default() += 1;
        }
        println!("  after a turn, of {dice}: (empire's own, held by areas) {seen:?}");
    }
}

/// The original's own counts: its saves keep, in each empire's accounts, how
/// many of its planets gave labourers that turn (`+0xd0`), how many they
/// gave (`+0x50`) and how many generators gave theirs (`+0xc8`). Set beside
/// the rule's odds for the people on the planets a turn before: a chance of
/// the people in percent above 4, then 0, 1 or 2 labourers.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and MOO3_COMPARE_DIR"]
fn flus_the_original_counted() {
    let Some(config) = ready() else { return };
    // Per group: turns, planets above 4 people, planets that gave, the odds'
    // sum and variance, labourers given.
    let mut all = [[0.0f64; 6]; 2];
    let mut given = [[0u32; 3]; 2];
    let mut generators = (0usize, 0u32);
    for dir in std::env::var("MOO3_COMPARE_DIR").unwrap().split(';') {
        let saves = common::saves_under(vec![PathBuf::from(dir)]);
        let turns = common::each_turn(&saves, &config, |t| {
            let mut out = Vec::new();
            for (e, next) in t.a.empires.iter().zip(&t.next_players) {
                let accounts = &next.empire.accounts;
                let (mut n, mut sum, mut var, mut sites) = (0.0, 0.0, 0.0, 0);
                let planets = t.a.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
                for p in planets.filter(|p| p.owner == Some(e.id)) {
                    let people = p.body.regions.iter().map(|r| r.population.trunc());
                    let people: i64 = people.sum();
                    if people > 4 {
                        let odds = (people as f64 / 100.0).min(1.0);
                        n += 1.0;
                        sum += odds;
                        var += odds * (1.0 - odds);
                    }
                    let specials = p
                        .body
                        .regions
                        .iter()
                        .flat_map(|r| r.specials.iter().take(2));
                    sites += specials.filter(|s| s.class == Class::FluGenerator).count();
                }
                let gave = accounts.field_c8[2];
                let new = accounts.field_00[20];
                let group = usize::from(e.controller != Controller::Human);
                out.push((
                    group,
                    [1.0, n, f64::from(gave), sum, var, f64::from(new)],
                    (gave == 1).then_some(new),
                    (sites, accounts.field_c8[0]),
                ));
            }
            out
        });
        let mut here = [[0.0f64; 6]; 2];
        for (group, row, one, sites) in turns.into_iter().flatten() {
            for (k, v) in row.iter().enumerate() {
                here[group][k] += v;
                all[group][k] += v;
            }
            if let Some(slot) = one.and_then(|n| given[group].get_mut(n as usize)) {
                *slot += 1;
            }
            generators.0 += sites.0;
            generators.1 += sites.1;
        }
        println!("== {dir}");
        show_counted(&here);
    }
    println!("== all");
    show_counted(&all);
    println!("0, 1 and 2 labourers from one planet: the person's {given:?} computers'");
    println!(
        "generators: on their planets {}, that gave in the original {}",
        generators.0, generators.1
    );
}

fn show_counted(rows: &[[f64; 6]; 2]) {
    for (who, [turns, n, gave, sum, var, new]) in ["the person", "computers"].iter().zip(rows) {
        println!(
            "  {who}: {turns} empire turns, {n} planets above 4 people; gave {gave}, by the odds {sum:.1} ({:+.1} sd); labourers {new}",
            (gave - sum) / var.sqrt().max(1e-9)
        );
    }
}
