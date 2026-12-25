//! Measuring tools for a new colony's growth (docs/plans/new-colony-growth.md):
//! what the port does to small planets in one turn, set against the
//! original's next save. They assert nothing, so they are ignored by default:
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... cargo test -p moo3-sim --release \
//!     --test new_colony -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_sim::system::Planet;
use moo3_sim::{Command, CommandBuffer, GameState, Issuer};

fn saves() -> Vec<PathBuf> {
    let Ok(dir) = std::env::var("MOO3_INSTALL_DIR") else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return Vec::new();
    };
    let mut dirs = match std::env::var("MOO3_COMPARE_DIR") {
        Ok(other) => vec![PathBuf::from(other)],
        Err(_) => vec![Path::new(&dir).join("SaveGameFiles")],
    };
    let mut out = Vec::new();
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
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

fn load(paths: &[PathBuf]) -> Vec<GameState> {
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let one = |p: &PathBuf| {
        let data = std::fs::read(p).unwrap();
        GameState::from_original(&data, &p.display().to_string(), &config).unwrap()
    };
    paths.iter().map(one).collect()
}

fn people(p: &Planet) -> Fixed {
    let regions = p.body.regions.iter();
    regions.fold(Fixed::ZERO, |a, r| a + r.population)
}

fn milli(v: Fixed) -> i64 {
    (v * Fixed::from_int(1000)).round()
}

/// For every planet with an owner and under three units of people in a
/// save, whether people came to it from other planets in the turn after:
/// in the port, playing it, and in the original, by the next save's own
/// figure (colony `+0x1e0`).
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn arrivals_on_small_planets() {
    let states = load(&saves());
    // By empire: planets, with arrivals in the port and in the save, and how many.
    let mut sums: BTreeMap<(String, bool), [i64; 5]> = BTreeMap::new();
    // The same over all of an empire's planets, whatever they hold.
    let mut whole: BTreeMap<(String, bool), [i64; 5]> = BTreeMap::new();
    for a in &states {
        let same = |b: &&GameState| {
            b.turn == a.turn + 1
                && b.galaxy.stars == a.galaxy.stars
                && b.galaxy.names == a.galaxy.names
        };
        let Some(b) = states.iter().find(same) else {
            continue;
        };
        let mut port = a.clone();
        port.advance(&[]);
        for (s, system) in a.galaxy.systems.iter().enumerate() {
            for (i, was) in system.iter().flat_map(|s| s.planets.iter().enumerate()) {
                let after =
                    |g: &GameState| g.galaxy.systems[s].as_ref().unwrap().planets[i].clone();
                let (p, q) = (after(&port), after(b));
                let Some(owner) = was
                    .owner
                    .filter(|&o| p.owner == Some(o) && q.owner == Some(o))
                else {
                    continue;
                };
                // The Guardian (32) is no empire of the list.
                let Some(e) = a.empire(owner) else {
                    continue;
                };
                let person = e.controller == moo3_sim::Controller::Human;
                let add = |sum: &mut [i64; 5]| {
                    sum[0] += 1;
                    sum[1] += i64::from(p.moves.arrived > Fixed::ZERO);
                    sum[2] += i64::from(q.moves.arrived > Fixed::ZERO);
                    sum[3] += milli(p.moves.arrived);
                    sum[4] += milli(q.moves.arrived);
                };
                add(whole.entry((e.name.clone(), person)).or_default());
                if people(was) >= Fixed::from_int(3) || people(was) == Fixed::ZERO {
                    continue;
                }
                add(sums.entry((e.name.clone(), person)).or_default());
                println!(
                    "T{} {} {}: {} star {s} orbit {} mark {:#x}, people {} -> port {} (growth {}, in {}, out {}), save {} (growth {}, in {}, out {})",
                    a.turn + 1, if person { "person" } else { "computer" }, e.name, a.galaxy.names[s],
                    was.orbit, was.migration_targets, milli(people(was)),
                    milli(people(&p)), milli(p.moves.growth), milli(p.moves.arrived), milli(p.moves.left),
                    milli(people(&q)), milli(q.moves.growth), milli(q.moves.arrived), milli(q.moves.left),
                );
            }
        }
    }
    println!("planets under 3 units: count, with arrivals port/save, people arrived port/save (thousandths)");
    for (what, sums) in [("small", sums), ("all", whole)] {
        for ((name, person), s) in sums {
            let who = if person { "person" } else { "computer" };
            println!(
                "SUM {what} {who} {name}: {} planets, {}/{} with arrivals, {}/{}",
                s[0], s[1], s[2], s[3], s[4]
            );
        }
    }
}

/// The stars after `from` on the shortest way to `to` along the lanes.
fn way(g: &GameState, from: StarId, to: StarId) -> Vec<StarId> {
    let mut back: BTreeMap<u32, u32> = BTreeMap::new();
    let mut queue = VecDeque::from([from.0]);
    while let Some(s) = queue.pop_front() {
        for l in &g.galaxy.lanes {
            let (a, b) = (l.from.0, l.to.0);
            let o = if a == s {
                b
            } else if b == s {
                a
            } else {
                continue;
            };
            if o != from.0 && !back.contains_key(&o) {
                back.insert(o, s);
                queue.push_back(o);
            }
        }
    }
    let mut out = vec![to];
    while let Some(&s) = back.get(&out.last().unwrap().0) {
        if s == from.0 {
            break;
        }
        out.push(StarId(s));
    }
    out.reverse();
    out
}

/// QA's turn-200 KLACKON game: colony ships to Drakka I, an outpost ship to
/// Drakka II, SET MIGRATION on Tarsin II, played to turn 205.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with the turn-200 KLACKON save"]
fn drakka_from_turn_200() {
    let mut paths = saves();
    paths.retain(|p| p.file_name().is_some_and(|n| n == "KLACKON  Turn 0200.gam"));
    paths.truncate(1);
    let Some(mut g) = load(&paths).pop() else {
        return;
    };
    // `DRAKKA_SEED`: other dice, to see how far the figures go by luck.
    if let Some(seed) = std::env::var("DRAKKA_SEED")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        g.seed = seed;
    }
    let star = |g: &GameState, name: &str| {
        StarId(g.galaxy.names.iter().position(|n| n == name).unwrap() as u32)
    };
    let (drakka, tarsin, voross) = (star(&g, "Drakka"), star(&g, "Tarsin"), star(&g, "Voross"));
    let me = g.empires.iter().find(|e| e.name == "KLACKON").unwrap();
    let id: EmpireId = me.id;
    let designs = me.designs.clone();
    println!("{:?}, auto colonize {}", me.controller, me.auto_colonize);
    for s in g.fleets.ships.iter().filter(|s| s.owner == id && !s.gone) {
        let d = &designs[usize::from(s.design)];
        if d.colony_pods > 0 || d.outpost_pods > 0 {
            println!("ship {} {} {:?} at {} (tf {:?}, wait {}, settles {:?}): colony pods {}, outpost pods {}", s.id.0, d.name, d.kind, g.galaxy.names[s.star.0 as usize], s.task_force, s.regroup, s.settle, d.colony_pods, d.outpost_pods);
        }
    }
    for st in [drakka, tarsin] {
        for (i, p) in g.galaxy.systems[st.0 as usize]
            .iter()
            .flat_map(|s| s.planets.iter().enumerate())
        {
            println!("{} planet {i} orbit {}: owner {:?} mark {:#x} people {} outpost {:?} standing {:?}", g.galaxy.names[st.0 as usize], p.orbit, p.owner, p.migration_targets, milli(people(p)), p.outpost, p.standing);
        }
    }
    let orbit =
        |st: StarId, n: usize| g.galaxy.systems[st.0 as usize].as_ref().unwrap().planets[n].orbit;
    let (d1, d2, t2) = (orbit(drakka, 0), orbit(drakka, 1), orbit(tarsin, 1));
    // `DRAKKA_BY`: `target` marks Drakka I for a colony and II for an outpost
    // and the ministry sends the ships; `system` sends one system colony ship
    // already at Drakka, `ship` one starship from Voross, `none` nothing.
    let mut orders = CommandBuffer::new(Issuer::Empire(id), g.turn);
    let by = std::env::var("DRAKKA_BY").unwrap_or_else(|_| "target".to_owned());
    let first = |at: StarId, kind| {
        let mut ships = g
            .fleets
            .ships
            .iter()
            .filter(|s| s.owner == id && !s.gone && s.task_force.is_none() && s.star == at);
        ships
            .find(|s| {
                designs[usize::from(s.design)].kind == kind
                    && designs[usize::from(s.design)].colony_pods > 0
            })
            .unwrap()
            .id
    };
    match by.as_str() {
        "system" => {
            orders.push(Command::SettleInSystem {
                ship: first(drakka, moo3_sim::fleet::HullKind::System),
                orbit: Some(d1),
            });
        }
        "ship" => {
            let ship = first(voross, moo3_sim::fleet::HullKind::Star);
            orders.push(Command::FormColonyTaskForce {
                ship,
                star: Some(voross),
                target: Some((drakka, d1)),
                route: way(&g, voross, drakka),
            });
        }
        "none" => {}
        "target" => {
            orders.push(Command::SetColonyTarget {
                star: drakka,
                orbit: d1,
                on: true,
            });
            orders.push(Command::SetOutpostTarget {
                star: drakka,
                orbit: d2,
                on: true,
            });
        }
        other => panic!("DRAKKA_BY is target, system, ship or none, not {other}"),
    }
    // `DRAKKA_MARKS`: the planets of Tarsin that get SET MIGRATION, by
    // their number in the system: `2` unless given, `2,3,4` as QA's run 6
    // (docs/plans/new-colony-growth-2.md), empty for none.
    let marks = std::env::var("DRAKKA_MARKS").unwrap_or_else(|_| "2".to_owned());
    for n in marks
        .split(',')
        .filter_map(|n| n.trim().parse::<usize>().ok())
    {
        orders.push(Command::SetMigrationTarget {
            star: tarsin,
            orbit: orbit(tarsin, n - 1),
            on: true,
        });
    }
    let mut buffers = vec![orders];
    for _ in 0..5 {
        let had = g.fleets.ships.clone();
        let report = g.advance(&buffers);
        for s in had.iter().filter(|s| s.owner == id && !s.gone) {
            let now = &g.fleets.ships[s.id.0 as usize];
            if now.gone && designs[usize::from(s.design)].colony_pods > 0 {
                println!(
                    "T{} used up: ship {} {:?} settles {:?} task force {:?}",
                    g.turn + 1,
                    s.id.0,
                    designs[usize::from(s.design)].kind,
                    s.settle,
                    s.task_force
                );
            }
        }
        for (issuer, c) in &report.applied {
            let c = format!("{c:?}");
            if *issuer == Issuer::Empire(id)
                && (c.contains("olon")
                    || c.contains("Outpost")
                    || c.contains("Settle")
                    || c.contains("FormTask")
                    || c.contains("Migration"))
            {
                println!("T{} applied {c}", g.turn);
            }
        }
        buffers.clear();
        for r in &report.rejected {
            if r.issuer == Issuer::Empire(id) {
                println!("rejected: {r:?}");
            }
        }
        let shown = g.turn + 1;
        for r in report
            .reports
            .iter()
            .filter(|r| r.empire == id && format!("{r:?}").contains("Colony"))
        {
            println!("T{shown} report {r:?}");
        }
        for t in g
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == id && t.active() && t.colonize.is_some())
        {
            println!(
                "T{shown} task force {:?} at {} for {:?}: {} ships",
                t.id,
                g.galaxy.names[t.star.0 as usize],
                t.colonize,
                t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len()
            );
        }
        for (st, orbit) in [(drakka, d1), (drakka, d2), (tarsin, t2)] {
            let p = g.galaxy.systems[st.0 as usize]
                .as_ref()
                .unwrap()
                .planets
                .iter()
                .find(|p| p.orbit == orbit)
                .unwrap();
            let regions: Vec<_> = p.body.regions.iter().map(|r| milli(r.population)).collect();
            println!("T{shown} {} {orbit}: owner {:?} mark {:#x} people {} ({:.5}) {regions:?} growth {} in {} out {}", g.galaxy.names[st.0 as usize], p.owner, p.migration_targets, milli(people(p)), people(p).to_f64(), milli(p.moves.growth), milli(p.moves.arrived), milli(p.moves.left));
        }
    }
}
