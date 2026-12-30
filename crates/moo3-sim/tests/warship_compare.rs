//! Do computer empires keep as many warships as in the original?
//! (plan row 7.4, `docs/plans/warships-in-task-forces.md`)
//!
//! Measuring tools, ignored by default. Each prints a tab separated line for
//! every empire a turn. `one_turn` plays one turn from each save under
//! `MOO3_COMPARE_DIR` with `MOO3_DICE` dice and prints what the port ("port")
//! and the original's next save ("orig") have after it. `saved` prints the
//! saves of the turns `MOO3_AT` (split by `,`) as they are. `played_on` plays the
//! saves of turn `MOO3_FROM` on for `MOO3_TURNS` turns. `new_games` plays
//! `MOO3_GAMES` new games with `MOO3_COMPUTERS` computers for `MOO3_TURNS`
//! turns.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_core::{EmpireId, StarId};
use moo3_sim::diplomacy::Stance;
use moo3_sim::fleet::{duty, HullKind};
use moo3_sim::{Controller, EmpireSetup, GameState};
use new_game::{number, set_up};

const COLUMNS: &str = "kind\tgame\tdie\tturn\tempire\twho\trace\tplanets\tpeople\tproduct\ttreasury\titem0\titem1\
    \titem2\titem3\tfooting\twars\tready\tregroup\tdeployed\thome_size\tout_size\tcost\tbuilt\tgone\
    \tsentout\tforces\ttransports\tcolony\tqueued\tqueue_cost\tqueue_done\ttroops\tm0\tm1\tm2\tm3\tm4\tm5\tm6\
    \tf_none\tf_explore\tf_guard\tf_defend\tf_attack\ts_none\ts_explore\ts_guard\ts_defend\ts_attack\
    \tfresh\tsystems\texplored\tborder\tthreatened\towned\toutposts\thome_planets\tlanes";

/// An empire's warships: by design (its name, size and mission), those at home and in task forces.
type Held = BTreeMap<(String, i64, u32), (i64, i64)>;

fn held(state: &GameState, me: EmpireId) -> Held {
    let mut out = Held::new();
    let Some(e) = state.empire(me) else {
        return out;
    };
    for s in state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone)
    {
        let Some(d) = e.designs.get(usize::from(s.design)) else {
            continue;
        };
        if d.mission < 7 && d.kind == HullKind::Star {
            let n = out
                .entry((d.name.clone(), d.hull_size, d.mission))
                .or_default();
            if s.task_force.is_some() {
                n.1 += 1;
            } else {
                n.0 += 1;
            }
        }
    }
    out
}

fn all_held(state: &GameState) -> Vec<Held> {
    state.empires.iter().map(|e| held(state, e.id)).collect()
}

/// A line for every empire; `before` is what each held a turn before.
fn lines(kind: &str, game: &str, die: u64, state: &GameState, before: &[Held]) -> String {
    let mut out = String::new();
    for (at, e) in state.empires.iter().enumerate().filter(|(_, e)| e.alive) {
        let me = e.id;
        let who = match (me.0, e.controller == Controller::Human) {
            (0, _) => "orions",
            (_, true) => "human",
            _ => "computer",
        };
        let planets: Vec<_> = state
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(me))
            .collect();
        let design = |i: u16| e.designs.get(usize::from(i));
        let mine = || {
            state
                .fleets
                .ships
                .iter()
                .filter(|s| s.owner == me && !s.gone)
        };
        let of = |m: u32| mine().filter(move |s| design(s.design).is_some_and(|d| d.mission == m));
        let star = |i: u16| design(i).is_some_and(|d| d.mission < 7 && d.kind == HullKind::Star);
        let regroup = mine()
            .filter(|s| star(s.design) && s.task_force.is_none() && s.regroup > 0)
            .count() as i64;
        let now = held(state, me);
        let none = Held::new();
        let was = before.get(at).unwrap_or(&none);
        let sum = |h: &Held| h.values().map(|v| v.0 + v.1).sum::<i64>();
        // More of a design than before are new ones, fewer are gone.
        let change = |a: &Held, b: &Held| -> i64 {
            b.iter()
                .map(|(k, n)| {
                    let w = a.get(k).copied().unwrap_or_default();
                    (n.0 + n.1 - w.0 - w.1).max(0)
                })
                .sum()
        };
        let sent: i64 = now
            .iter()
            .map(|(k, n)| (n.1 - was.get(k).copied().unwrap_or_default().1).max(0))
            .sum();
        let home: i64 = now.values().map(|v| v.0).sum();
        let cost: i64 = mine()
            .filter(|s| star(s.design))
            .filter_map(|s| design(s.design))
            .map(|d| d.cost.trunc())
            .sum();
        let queue: Vec<_> = planets
            .iter()
            .flat_map(|p| &p.ship_queue)
            .filter(|i| i.building.is_none() && !i.troop && star(i.design))
            .collect();
        let forces = state.fleets.task_forces.iter();
        let forces = forces.filter(|t| t.owner == me && t.active() && t.mission < 5);
        let wars = state.empires.iter().filter(|o| {
            let r = state.diplomacy.relation(me, o.id);
            o.alive && r.is_some_and(|r| r.stance == Stance::War)
        });
        let _ = write!(
            out,
            "{kind}\t{game}\t{die}\t{}\t{}\t{who}\t{}\t{}\t{}\t{}\t{}",
            state.turn + 1,
            me.0,
            e.race,
            planets.len(),
            planets
                .iter()
                .flat_map(|p| &p.body.regions)
                .map(|r| f64::from(r.population.trunc() as i32))
                .sum::<f64>(),
            planets.iter().map(|p| p.economy.gross_product).sum::<i64>(),
            e.treasury,
        );
        for v in e.budget_items.iter().copied().chain([
            i64::from(e.war_footing),
            wars.count() as i64,
            home - regroup,
            regroup,
            sum(&now) - home,
            now.iter().map(|(k, v)| k.1 * v.0).sum(),
            now.iter().map(|(k, v)| k.1 * v.1).sum(),
            cost,
            change(was, &now),
            change(&now, was),
            sent,
            forces.count() as i64,
            of(7).count() as i64,
            of(8).count() as i64,
            queue.len() as i64,
            queue.iter().map(|i| i.cost).sum(),
            queue.iter().map(|i| i.progress).sum(),
            e.troop_pool.iter().flatten().count() as i64,
        ]) {
            let _ = write!(out, "\t{v}");
        }
        for m in 0..7 {
            let n: i64 = now
                .iter()
                .filter(|(k, _)| k.2 == m)
                .map(|(_, v)| v.0 + v.1)
                .sum();
            let _ = write!(out, "\t{n}");
        }
        // Its warships' task forces by what they are to do, and their ships.
        let kind = |t: &moo3_sim::fleet::TaskForce| match t.duty.map(|d| d.kind) {
            Some(duty::EXPLORE) => 1,
            Some(duty::GUARD) => 2,
            Some(duty::DEFEND) => 3,
            Some(duty::ATTACK) => 4,
            _ => 0,
        };
        let (mut of_kind, mut ships) = ([0; 5], [0; 5]);
        let mut fresh = 0;
        for t in state.fleets.task_forces.iter() {
            if t.owner == me && t.active() && t.mission < 5 {
                of_kind[kind(t)] += 1;
                ships[kind(t)] +=
                    t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len();
                fresh += usize::from(t.fresh);
            }
        }
        // Stars with one of its planets, and with one of its outposts.
        let stars_of = |f: &dyn Fn(&moo3_sim::system::Planet) -> bool| {
            let systems = state.galaxy.systems.iter().flatten();
            systems.filter(|s| s.planets.iter().any(f)).count()
        };
        let home = e.home.unwrap_or(StarId(0));
        let at_home = state.galaxy.systems.get(home.0 as usize);
        let at_home = at_home.into_iter().flatten().flat_map(|s| &s.planets);
        let at_home = at_home.filter(|p| p.owner == Some(me));
        let lanes = state.galaxy.lanes.iter();
        let lanes = lanes.filter(|l| l.from == home || l.to == home);
        let stars = 0..state.galaxy.stars.len();
        let explored = stars.filter(|&s| state.fog.is_explored(me, StarId(s as u32)));
        for n in of_kind.into_iter().chain(ships).chain([
            fresh,
            e.systems.len(),
            explored.count(),
            e.border_stars.len(),
            e.threatened_stars.len(),
            stars_of(&|p| p.owner == Some(me)),
            stars_of(&|p| p.outpost_of() == Some(me)),
            at_home.count(),
            lanes.count(),
        ]) {
            let _ = write!(out, "\t{n}");
        }
        out.push('\n');
    }
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn one_turn() {
    let config = common::config();
    let dice: u64 = number("MOO3_DICE", 1);
    println!("{COLUMNS}");
    common::each_turn(&common::saves(), &config, |t| {
        let game = std::path::Path::new(&t.file).parent().unwrap();
        let game = game.file_name().unwrap().to_string_lossy().into_owned();
        let before = all_held(&t.a);
        let mut out = lines("orig", &game, 0, &t.b, &before);
        for die in 0..dice {
            let mut state = t.a.clone();
            let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            state.seed = state.seed.wrapping_add(step);
            state.advance(&[]);
            out += &lines("port", &game, die, &state, &before);
        }
        print!("{out}");
    });
}

/// Turns split by `,`, from the environment.
fn turns_of(name: &str) -> Vec<u32> {
    let list = std::env::var(name).unwrap_or_else(|_| "1".into());
    list.split(',').map(|v| v.parse().unwrap()).collect()
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn saved() {
    let config = common::config();
    let at: Vec<String> = turns_of("MOO3_AT")
        .iter()
        .map(|t| format!("{t:05}."))
        .collect();
    let mut saves = common::saves();
    saves.retain(|p| at.iter().any(|t| p.to_string_lossy().contains(t)));
    println!("{COLUMNS}");
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<usize>("MOO3_THREADS", 6) {
            scope.spawn(|| {
                while let Some(path) = saves.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let game = path.parent().and_then(|p| p.file_name()).unwrap();
                    let state = common::load(path, &config);
                    let held = all_held(&state);
                    print!(
                        "{}",
                        lines("orig", &game.to_string_lossy(), 0, &state, &held)
                    );
                }
            });
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and saves; run with --ignored --nocapture"]
fn played_on() {
    let config = common::config();
    let from: u32 = number("MOO3_FROM", 1);
    let turns: u32 = number("MOO3_TURNS", 40);
    let dice: u64 = number("MOO3_DICE", 4);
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
        for _ in 0..number::<usize>("MOO3_THREADS", 6) {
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
                    for _ in 0..turns {
                        let before = all_held(&state);
                        state.advance(&[]);
                        print!("{}", lines("on", game, *die, &state, &before));
                    }
                }
            });
        }
    });
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn new_games() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (config, races) = set_up(&key);
    let turns: u32 = number("MOO3_TURNS", 121);
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let games: u64 = number("MOO3_GAMES", 6);
    let computers: usize = number("MOO3_COMPUTERS", 8);
    println!("{COLUMNS}");
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<u32>("MOO3_THREADS", 6) {
            scope.spawn(|| loop {
                let n = first + next.fetch_add(1, Ordering::Relaxed) as u64;
                if n >= first + games {
                    break;
                }
                // Far apart, as the clock's seeds are.
                let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                let others = moo3_sim::start::computer_races(seed, &[0], computers, &races);
                let mut empires: Vec<_> = std::iter::once(0)
                    .chain(others)
                    .map(|race| EmpireSetup {
                        name: String::new(),
                        controller: Controller::Ai,
                        start: Default::default(),
                        race,
                        banner: Default::default(),
                        picks: None,
                    })
                    .collect();
                let rules = config.races.as_ref().unwrap();
                moo3_sim::start::by_race(&mut empires, |race| rules.start(race));
                let mut state = GameState::with_empires(seed, &config, &empires);
                state.empires[1].auto_run = true;
                while state.turn < turns && !state.victory.over() {
                    let before = all_held(&state);
                    state.advance(&[]);
                    print!("{}", lines("new", &n.to_string(), 0, &state, &before));
                }
            });
        }
    });
}
