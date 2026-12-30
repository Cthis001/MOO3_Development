//! Do computer empires gain and lose as many planets as in the original?
//! (plan row 7.4, `docs/plans/planets-from-turn-100.md`)
//!
//! Measuring tools, ignored by default, run as those of `warship_compare`
//! are: `one_turn`, `played_on` and `new_games` print a tab separated line for
//! every empire a turn, with the planets it gained and lost that turn by cause.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/new_game.rs"]
mod new_game;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use moo3_core::EmpireId;
use moo3_sim::diplomacy::Stance;
use moo3_sim::fleet::HullKind;
use moo3_sim::{Controller, EmpireSetup, GameState};
use new_game::{number, set_up};

const COLUMNS: &str = "kind\tgame\tdie\tturn\tempire\twho\trace\tplanets\tstars\tpeople\tproduct\
    \tg_task\tg_system\tg_grown\tg_moved\tg_new_star\tg_war\tg_peace\tl_none\tl_revolt\tl_war\tl_peace\
    \tcol_free\tcol_sent\tcol_system\tcol_system_sent\tq_colony\tq_system\tfree_own\tfree_known\tseeds\ttreasury";

type At = (usize, usize);

/// What a turn's gains and losses are told by, as it stood a turn before.
#[derive(Default)]
struct Before {
    owner: BTreeMap<At, EmpireId>,
    /// Who had people on a planet nobody owned.
    people: BTreeSet<(At, EmpireId)>,
    /// Where a task force was sent to settle.
    aimed: BTreeSet<(At, EmpireId)>,
    /// Stars with a system colony ship.
    ships: BTreeSet<(usize, EmpireId)>,
    stars: BTreeSet<(usize, EmpireId)>,
}

fn before(state: &GameState) -> Before {
    let mut out = Before::default();
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        for (at, p) in system.iter().flat_map(|s| &s.planets).enumerate() {
            if let Some(o) = p.owner {
                out.owner.insert((star, at), o);
                out.stars.insert((star, o));
            }
            for e in p.settlers() {
                out.people.insert(((star, at), e));
            }
        }
    }
    for t in state.fleets.task_forces.iter().filter(|t| t.active()) {
        if let Some((star, orbit)) = t.colonize {
            let system = state.galaxy.systems[star.0 as usize].iter();
            for (at, p) in system.flat_map(|s| &s.planets).enumerate() {
                if p.orbit == orbit {
                    out.aimed.insert(((star.0 as usize, at), t.owner));
                }
            }
        }
    }
    for s in state.fleets.ships.iter().filter(|s| !s.gone) {
        let e = state.empire(s.owner);
        let d = e.and_then(|e| e.designs.get(usize::from(s.design)));
        if d.is_some_and(|d| d.kind == HullKind::System && d.colony_pods > 0) {
            out.ships.insert((s.star.0 as usize, s.owner));
        }
    }
    out
}

/// A line for every empire; `was` is how it stood a turn before.
fn lines(kind: &str, game: &str, die: u64, state: &GameState, was: &Before) -> String {
    let mut out = String::new();
    let now = before(state);
    for e in state.empires.iter().filter(|e| e.alive) {
        let me = e.id;
        let who = match (me.0, e.controller == Controller::Human) {
            (0, _) => "orions",
            (_, true) => "human",
            _ => "computer",
        };
        let at_war = |o: EmpireId| {
            let r = state.diplomacy.relation(me, o);
            r.is_some_and(|r| r.stance == Stance::War)
        };
        let (mut gain, mut loss) = ([0; 7], [0; 4]);
        for (at, _) in now.owner.iter().filter(|(_, o)| **o == me) {
            match was.owner.get(at) {
                Some(o) if *o == me => continue,
                Some(o) if at_war(*o) => gain[5] += 1,
                Some(_) => gain[6] += 1,
                None => {
                    gain[if was.people.contains(&(*at, me)) {
                        2
                    } else if was.aimed.contains(&(*at, me)) {
                        0
                    } else if was.ships.contains(&(at.0, me)) {
                        1
                    } else {
                        3
                    }] += 1;
                    gain[4] += i32::from(!was.stars.contains(&(at.0, me)));
                }
            }
        }
        for (at, _) in was.owner.iter().filter(|(_, o)| **o == me) {
            match now.owner.get(at) {
                Some(o) if *o == me => {}
                None => loss[0] += 1,
                Some(o) if !state.empire(*o).is_some_and(|o| o.alive) => loss[1] += 1,
                Some(o) if at_war(*o) => loss[2] += 1,
                Some(_) => loss[3] += 1,
            }
        }
        let design = |i: u16| e.designs.get(usize::from(i));
        let mut ships = [0; 4];
        for s in state.fleets.ships.iter() {
            let Some(d) =
                design(s.design).filter(|d| s.owner == me && !s.gone && d.colony_pods > 0)
            else {
                continue;
            };
            ships[match d.kind {
                HullKind::Star => usize::from(s.task_force.is_some()),
                _ => 2 + usize::from(s.settle.is_some()),
            }] += 1;
        }
        let planets = || {
            state
                .galaxy
                .systems
                .iter()
                .flatten()
                .flat_map(|s| &s.planets)
        };
        let mine: Vec<_> = planets().filter(|p| p.owner == Some(me)).collect();
        let mut queued = [0; 2];
        for i in mine.iter().flat_map(|p| &p.ship_queue) {
            if i.building.is_none() && !i.troop {
                if let Some(d) = design(i.design).filter(|d| d.colony_pods > 0) {
                    queued[usize::from(d.kind != HullKind::Star)] += 1;
                }
            }
        }
        let (mut free_own, mut free_known) = (0, 0);
        for (star, s) in state.galaxy.systems.iter().enumerate() {
            for p in s.iter().flat_map(|s| &s.planets) {
                let known = p.scans.get(me.0 as usize).is_some_and(|s| s.level() >= 2);
                if p.owner.is_none() && !p.body.regions.is_empty() {
                    free_own += i32::from(now.stars.contains(&(star, me)));
                    free_known += i32::from(known);
                }
            }
        }
        let people = mine.iter().flat_map(|p| &p.body.regions);
        let _ = write!(
            out,
            "{kind}\t{game}\t{die}\t{}\t{}\t{who}\t{}\t{}\t{}\t{}\t{}",
            state.turn + 1,
            me.0,
            e.race,
            mine.len(),
            now.stars.iter().filter(|(_, o)| *o == me).count(),
            people.map(|r| r.population.to_f64()).sum::<f64>(),
            mine.iter().map(|p| p.economy.gross_product).sum::<i64>(),
        );
        for n in gain.into_iter().chain(loss).chain(ships).chain(queued) {
            let _ = write!(out, "\t{n}");
        }
        let seeds = now.people.iter().filter(|(_, o)| *o == me).count();
        let _ = writeln!(out, "\t{free_own}\t{free_known}\t{seeds}\t{}", e.treasury);
    }
    out
}

const STEP: u64 = 0x9e37_79b9_7f4a_7c15;

/// The original's count of a task force's failed landings is not in its saves.
/// One that stands at its star while its planet is taken has failed there, and
/// draws another planet this turn.
fn count_failed_landings(state: &mut GameState) {
    let systems = &state.galaxy.systems;
    for tf in &mut state.fleets.task_forces {
        let Some((star, orbit)) = tf.colonize else {
            continue;
        };
        let taken = systems[star.0 as usize].as_ref().is_some_and(|s| {
            let mut planets = s.planets.iter();
            planets.any(|p| p.orbit == orbit && p.owner.is_some())
        });
        if tf.active() && tf.travel.is_none() && tf.star == star && taken {
            tf.landings = 1;
        }
    }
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
        let was = before(&t.a);
        let mut start = t.a.clone();
        count_failed_landings(&mut start);
        let mut out = lines("orig", &game, 0, &t.b, &was);
        for die in 0..dice {
            let mut state = start.clone();
            state.seed = state.seed.wrapping_add(die.wrapping_mul(STEP));
            state.advance(&[]);
            out += &lines("port", &game, die, &state, &was);
        }
        print!("{out}");
    });
}

/// `jobs` on `MOO3_THREADS` threads.
fn share(jobs: usize, f: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number::<usize>("MOO3_THREADS", 6) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                if n >= jobs {
                    break;
                }
                f(n);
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
    let mut paths = common::saves();
    paths.retain(|p| p.to_string_lossy().contains(&format!("{from:05}.")));
    share(paths.len() * dice as usize, |n| {
        let path = &paths[n / dice as usize];
        let die = n as u64 % dice;
        let game = path.parent().and_then(|p| p.file_name()).unwrap();
        let mut state = common::load(path, &config);
        // The player's empire stays the computer's.
        for e in state.empires.iter_mut().filter(|e| e.id.0 != 0) {
            e.auto_run = e.controller == Controller::Human;
            e.controller = Controller::Ai;
        }
        state.seed = state.seed.wrapping_add(die.wrapping_mul(STEP));
        for _ in 0..turns {
            let was = before(&state);
            state.advance(&[]);
            print!(
                "{}",
                lines("on", &game.to_string_lossy(), die, &state, &was)
            );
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
    let computers: usize = number("MOO3_COMPUTERS", 8);
    println!("{COLUMNS}");
    share(number("MOO3_GAMES", 6), |n| {
        let n = first + n as u64;
        // Far apart, as the clock's seeds are.
        let seed = n.wrapping_mul(STEP);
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
            let was = before(&state);
            state.advance(&[]);
            print!("{}", lines("new", &n.to_string(), 0, &state, &was));
        }
    });
}
