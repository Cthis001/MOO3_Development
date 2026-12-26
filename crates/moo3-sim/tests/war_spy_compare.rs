//! The computer empires' wars, peace and spies against the original's saves
//! (`docs/plans/computer-wars-and-spies.md`).
//!
//! `one_turn` plays every save one turn over many dice and sets how each
//! diplomatic and spy figure moves beside how the original's next save has
//! it. `z` is the difference over what the dice alone would make of it: within
//! about 3 is chance, far outside is a rule. `long_run` plays one save on and
//! sets where the games stand beside the original's saves of the same turns.
//!
//! Measuring tools, not tests: they assert nothing.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=.../longrun \
//!   cargo test -p moo3-sim --release --test war_spy_compare one_turn -- --ignored --nocapture
//! ```
//!
//! `MOO3_DICE` sets the number of dice (one turn 12, long run 10), and
//! `MOO3_FIGURE` names a figure of `one_turn` whose misses to print.

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;

use moo3_sim::diplomacy::{Relation, Stance};
use moo3_sim::empire::{Controller, NEW_ORIONS};
use moo3_sim::GameState;

fn number(name: &str, or: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

type Figures = Vec<(String, f64)>;

fn stance(r: &Relation) -> &'static str {
    match r.stance {
        Stance::War => "war",
        Stance::Treaty => "treaty",
        Stance::Neutral => "neutral",
        Stance::EnforcedPeace => "enforced",
    }
}

/// How the relations and offices of `a` have moved in `b`, by figure.
fn moves(a: &GameState, b: &GameState) -> Vec<(String, Figures)> {
    let mut out = Vec::new();
    for r in a.diplomacy.relations.iter().filter(|r| r.contact != 0) {
        let Some(n) = b.diplomacy.relation(r.empires.0, r.empires.1) else {
            continue;
        };
        if n.contact == 0 {
            continue;
        }
        let of = if r.empires.0 == NEW_ORIONS {
            "New Orions"
        } else {
            stance(r)
        };
        let mut f: Figures = Vec::new();
        let mut put = |name: &str, was: i32, now: i32| {
            f.push((name.to_owned(), f64::from(now - was)));
        };
        put("relation", r.relation, n.relation);
        put("relation change", 0, n.change);
        put("base", r.base, n.base);
        put("war turns", r.war_turns, n.war_turns);
        put("trade", r.trade.len() as i32, n.trade.len() as i32);
        put(
            "treaty kind",
            r.treaty.as_ref().map_or(0, |m| i32::from(m.kind)),
            n.treaty.as_ref().map_or(0, |m| i32::from(m.kind)),
        );
        put(
            "pronouncements",
            r.pronouncements.len() as i32,
            n.pronouncements.len() as i32,
        );
        let war = |r: &Relation| i32::from(r.stance == Stance::War);
        put("at war", war(r), war(n));
        for (s, t) in r.sides.iter().zip(&n.sides) {
            put("casus belli", s.casus_belli, t.casus_belli);
            put("casus belli change", 0, t.casus_belli_change);
            put("base core", s.base_core, t.base_core);
            put("government", s.government, t.government);
            for (i, name) in moo3_sim::diplomacy::REACTIONS.iter().enumerate() {
                put(name, s.reactions[i], t.reactions[i]);
            }
            put("means war", s.means_war, t.means_war);
            put("war limit", s.war_limit, t.war_limit);
            put("gave up", i32::from(s.gave_up), i32::from(t.gave_up));
            put("sanctions", s.flags as i32 & 1, t.flags as i32 & 1);
            put("embargo", s.flags as i32 & 2, t.flags as i32 & 2);
            put("war score", 0, t.war_score.round() as i32);
            put("lost troops", 0, t.losses.troops);
            put("lost hulls", 0, t.losses.hulls);
            put("lost people", 0, t.losses.population.round() as i32);
            put("lost planets", 0, t.losses.planets);
            put("messages", 0, t.read.len() as i32);
            put(
                "border policy",
                i32::from(s.border_policy),
                i32::from(t.border_policy),
            );
        }
        out.push((of.to_owned(), f));
    }
    for (i, (o, n)) in a.spies.offices.iter().zip(&b.spies.offices).enumerate() {
        let Some(e) = a.empires.get(i) else { continue };
        if !e.alive || e.controller != Controller::Ai || e.id == NEW_ORIONS {
            continue;
        }
        let count = |o: &moo3_sim::spies::Office, f: &dyn Fn(u8) -> bool| {
            o.spies.iter().flatten().filter(|s| f(s.status)).count() as f64
        };
        let line = |o: &moo3_sim::spies::Office| o.queue.iter().flatten().count() as f64;
        let mut f: Figures = vec![
            ("spies".into(), count(n, &|_| true) - count(o, &|_| true)),
            (
                "bench".into(),
                count(n, &|s| s == 0) - count(o, &|s| s == 0),
            ),
            (
                "prison".into(),
                count(n, &|s| s == 4) - count(o, &|s| s == 4),
            ),
            ("training".into(), line(n) - line(o)),
            ("budget".into(), (n.budget - o.budget) as f64),
        ];
        for (k, name) in ["risk", "edge"].iter().enumerate() {
            let sum = |o: &moo3_sim::spies::Office| {
                let row = if k == 0 { &o.risk } else { &o.advantage };
                row.iter().sum::<i64>() as f64
            };
            f.push(((*name).to_owned(), sum(n) - sum(o)));
        }
        out.push(("office".to_owned(), f));
    }
    out
}

#[derive(Default, Clone, Copy)]
struct Tally {
    of: f64,
    original: f64,
    port: f64,
    var: f64,
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn one_turn() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let dice = number("MOO3_DICE", 12);
    let config = common::config();
    let wanted = std::env::var("MOO3_FIGURE").ok();
    let turns = common::each_turn(&saves, &config, |turn| {
        let truth = moves(&turn.a, &turn.b);
        let mut sums: Vec<Vec<[f64; 2]>> =
            truth.iter().map(|(_, f)| vec![[0.0; 2]; f.len()]).collect();
        let mut played = 0.0;
        for d in 0..dice {
            let mut s = turn.a.clone();
            s.seed ^= d.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            s.advance(&[]);
            let port = moves(&turn.a, &s);
            // Contact made or lost otherwise: leave these dice out.
            if port.len() != truth.len() {
                continue;
            }
            played += 1.0;
            for (sum, (_, f)) in sums.iter_mut().zip(&port) {
                for (s, (_, v)) in sum.iter_mut().zip(f) {
                    s[0] += v;
                    s[1] += v * v;
                }
            }
        }
        let mut out: BTreeMap<(String, String), Tally> = BTreeMap::new();
        if played < 2.0 {
            return out;
        }
        for (i, ((of, f), sum)) in truth.iter().zip(&sums).enumerate() {
            for ((name, v), s) in f.iter().zip(sum) {
                if wanted.as_deref() == Some(name.as_str()) && (v - s[0] / played).abs() > 0.9 {
                    let mut pairs = turn.a.diplomacy.relations.iter().filter(|r| r.contact != 0);
                    println!(
                        "turn {} {of} {:?}: {name} original {v:+}, port {:+.2}",
                        turn.number(),
                        pairs.nth(i).map(|r| r.empires),
                        s[0] / played
                    );
                }
                let t = out.entry((of.clone(), name.clone())).or_default();
                let mean = s[0] / played;
                t.of += 1.0;
                t.original += v;
                t.port += mean;
                t.var +=
                    (s[1] / played - mean * mean) * played / (played - 1.0) * (1.0 + 1.0 / played);
            }
        }
        out
    });
    let mut all: BTreeMap<(String, String), Tally> = BTreeMap::new();
    for t in &turns {
        for (k, v) in t {
            let a = all.entry(k.clone()).or_default();
            a.of += v.of;
            a.original += v.original;
            a.port += v.port;
            a.var += v.var;
        }
    }
    println!("{} turns, {dice} dice; mean change a turn", turns.len());
    for ((of, name), t) in all {
        if t.original == 0.0 && t.port == 0.0 {
            continue;
        }
        let z = (t.port - t.original) / t.var.sqrt().max(1e-9);
        println!(
            "{of:10} {name:20} of {:5}: original {:+8.3}, port {:+8.3}, z {:+7.1}{}",
            t.of,
            t.original / t.of,
            t.port / t.of,
            z.clamp(-999.0, 999.0),
            if z.abs() > 4.0 { "  <--" } else { "" }
        );
    }
}

/// Where a game stands: means over pairs in contact without the New Orions,
/// and over the computers' offices.
fn standing(s: &GameState) -> [f64; 11] {
    let pairs: Vec<&Relation> = s
        .diplomacy
        .relations
        .iter()
        .filter(|r| r.contact != 0 && r.empires.0 != NEW_ORIONS)
        .collect();
    let n = pairs.len().max(1) as f64;
    let mean =
        |f: &dyn Fn(&Relation) -> i32| pairs.iter().map(|r| f64::from(f(r))).sum::<f64>() / n;
    let count = |f: &dyn Fn(&Relation) -> bool| pairs.iter().filter(|r| f(r)).count() as f64;
    let offices: Vec<_> = s
        .empires
        .iter()
        .zip(&s.spies.offices)
        .filter(|(e, _)| e.alive && e.controller == Controller::Ai && e.id != NEW_ORIONS)
        .map(|(_, o)| o)
        .collect();
    let m = offices.len().max(1) as f64;
    let spies = |f: &dyn Fn(u8) -> bool| {
        offices
            .iter()
            .flat_map(|o| o.spies.iter().flatten())
            .filter(|s| f(s.status))
            .count() as f64
            / m
    };
    [
        pairs.len() as f64,
        mean(&|r| r.relation),
        mean(&|r| r.base),
        mean(&|r| (r.sides[0].casus_belli + r.sides[1].casus_belli) / 2),
        count(&|r| r.stance == Stance::War),
        count(&|r| r.treaty.is_some()),
        count(&|r| !r.trade.is_empty()),
        count(&|r| r.sides.iter().any(|s| s.flags & 3 != 0)),
        spies(&|_| true),
        spies(&|s| s != 0 && s != 4),
        spies(&|s| s == 4),
    ]
}

const STANDING: [&str; 11] = [
    "pairs", "relation", "base", "casus", "wars", "treaties", "trading", "sanctns", "spies",
    "field", "prison",
];

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn long_run() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let dice = number("MOO3_DICE", 10);
    let config = common::config();
    let original: Vec<GameState> = std::thread::scope(|scope| {
        let part = saves.len().div_ceil(10);
        let loads: Vec<_> = saves
            .chunks(part)
            .map(|c| {
                let config = &config;
                scope.spawn(move || {
                    c.iter()
                        .map(|p| common::load(p, config))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        loads.into_iter().flat_map(|l| l.join().unwrap()).collect()
    });
    let first = &original[0];
    let turns = number("MOO3_TURNS", original.len() as u64 - 1) as usize;
    let games: Vec<Vec<[f64; 11]>> = std::thread::scope(|scope| {
        let games: Vec<_> = (0..dice)
            .map(|d| {
                let mut s = first.clone();
                s.seed ^= d.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                scope.spawn(move || {
                    let mut out = vec![standing(&s)];
                    for _ in 0..turns {
                        s.advance(&[]);
                        out.push(standing(&s));
                    }
                    out
                })
            })
            .collect();
        games.into_iter().map(|g| g.join().unwrap()).collect()
    });
    println!("{dice} dice; original / port's mean (its spread)");
    println!("turn {}", STANDING.map(|n| format!("{n:>22}")).join(""));
    for t in (0..=turns).step_by(10) {
        let truth = original.get(t).map(standing);
        let cells: Vec<String> = (0..STANDING.len())
            .map(|i| {
                let v: Vec<f64> = games.iter().map(|g| g[t][i]).collect();
                let mean = v.iter().sum::<f64>() / v.len() as f64;
                let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>()
                    / (v.len() as f64 - 1.0).max(1.0))
                .sqrt();
                let o = truth.map_or("-".into(), |x| format!("{:.1}", x[i]));
                format!("{:>22}", format!("{o} / {mean:.1} ({sd:.1})"))
            })
            .collect();
        println!("{:4} {}", first.turn as usize + 1 + t, cells.join(""));
    }
}

/// What each empire's border policy towards another becomes in a turn, by
/// what it was: the original's count, and the port's mean.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn border_policies() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let dice = number("MOO3_DICE", 8);
    let config = common::config();
    let turns = common::each_turn(&saves, &config, |turn| {
        let mut out: BTreeMap<String, [f64; 2]> = BTreeMap::new();
        let mut tell = |b: &GameState, port: usize, share: f64| {
            for r in turn.a.diplomacy.relations.iter().filter(|r| r.contact != 0) {
                let Some(n) = b.diplomacy.relation(r.empires.0, r.empires.1) else {
                    continue;
                };
                for (i, (s, t)) in r.sides.iter().zip(&n.sides).enumerate() {
                    let me = if i == 0 { r.empires.0 } else { r.empires.1 };
                    let who = match turn.a.empire(me) {
                        _ if me == NEW_ORIONS => "New Orions",
                        Some(e) if e.controller == Controller::Ai => "computer",
                        _ => "person",
                    };
                    let band = moo3_sim::foreign_ai::band(
                        &turn.a.races.as_ref().unwrap().diplomacy.casus_belli,
                        s.casus_belli,
                    );
                    let key = format!(
                        "{who:10} {:8} seen {:2} band {band:2} policy {} to {}",
                        stance(r),
                        s.seen_stance,
                        s.border_policy,
                        t.border_policy
                    );
                    out.entry(key).or_default()[port] += share;
                }
            }
        };
        tell(&turn.b, 0, 1.0);
        for d in 0..dice {
            let mut s = turn.a.clone();
            s.seed ^= d.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            s.advance(&[]);
            tell(&s, 1, 1.0 / dice as f64);
        }
        out
    });
    let mut all: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    for (k, v) in turns.into_iter().flatten() {
        let a = all.entry(k).or_default();
        a[0] += v[0];
        a[1] += v[1];
    }
    for (k, [o, p]) in all {
        println!("{k}: original {o}, port {p:.1}");
    }
}

/// Every message of the original's saves as its receiver read it, with the
/// figures of the save before, and the kinds the port's dice send instead.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn messages() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let dice = number("MOO3_DICE", 8);
    let config = common::config();
    let read = |s: &GameState| {
        let mut out: BTreeMap<(u32, u32), Vec<u8>> = BTreeMap::new();
        for r in &s.diplomacy.relations {
            for m in r.sides.iter().flat_map(|s| &s.read) {
                out.entry((m.from.0, m.to.0)).or_default().push(m.kind);
            }
        }
        out
    };
    let turns = common::each_turn(&saves, &config, |turn| {
        let truth = read(&turn.b);
        let mut sent: BTreeMap<(u32, u32), BTreeMap<Vec<u8>, u32>> = BTreeMap::new();
        for d in 0..dice {
            let mut s = turn.a.clone();
            s.seed ^= d.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            s.advance(&[]);
            for (k, v) in read(&s) {
                *sent.entry(k).or_default().entry(v).or_default() += 1;
            }
        }
        let mut out = Vec::new();
        let pairs: std::collections::BTreeSet<_> = truth.keys().chain(sent.keys()).collect();
        for k in pairs {
            let (from, to) = (moo3_core::EmpireId(k.0), moo3_core::EmpireId(k.1));
            let Some(r) = turn.a.diplomacy.relation(from, to) else {
                continue;
            };
            let (me, them) = (r.side(from).unwrap(), r.side(to).unwrap());
            out.push(format!(
                "turn {} {from:?} to {to:?} {}: original {:?}, port {:?}; relation {} casus {}/{} flags {:x}/{:x} attitude {}/{} gave up {}/{} means {}/{}",
                turn.number(),
                stance(r),
                truth.get(k),
                sent.get(k),
                r.relation,
                me.casus_belli,
                them.casus_belli,
                me.flags,
                them.flags,
                r.attitude(from),
                r.attitude(to),
                me.gave_up,
                them.gave_up,
                me.means_war,
                me.war_limit,
            ));
        }
        out
    });
    for line in turns.into_iter().flatten() {
        println!("{line}");
    }
}
/// tmp
#[derive(Default)]
struct Life {
    since: std::collections::BTreeMap<(String, String), (u8, u32)>,
    n: std::collections::BTreeMap<String, f64>,
}
impl Life {
    fn see(&mut self, s: &moo3_sim::GameState) {
        for r in &s.diplomacy.relations {
            let k = (r.empires.0 .0, r.empires.1 .0);
            if k.0 == 0 || r.contact == 0 {
                continue;
            }
            let alive = |e| s.empire(e).is_some_and(|e| e.alive);
            if !alive(r.empires.0) || !alive(r.empires.1) {
                continue;
            }
            let c = r.stance.code() as u8 * 10 + u8::from(!r.trade.is_empty());
            let was = self.since.get(&k).copied();
            let mut add = |x: String, v: f64| *self.n.entry(x).or_default() += v;
            add(format!("state {c:02}"), 1.0);
            if c == 20 {
                let gave = r.sides.iter().filter(|s| s.gave_up).count();
                let sanc = r.sides.iter().filter(|s| s.flags & 3 != 0).count();
                add(
                    format!("neutral rel band {}", r.relation.div_euclid(25)),
                    1.0,
                );
                add(format!("neutral gave {gave} sanc {sanc}"), 1.0);
                add("neutral rel sum".into(), f64::from(r.relation));
                add(
                    "neutral CRTrade sum".into(),
                    f64::from(r.sides[0].reactions[2] + r.sides[1].reactions[2]),
                );
            }
            match was {
                Some((w, t)) if w != c => {
                    add(format!("move {w:02}->{c:02}"), 1.0);
                    add(format!("move {w:02}->{c:02} after"), f64::from(s.turn - t));
                    self.since.insert(k.clone(), (c, s.turn));
                }
                None => {
                    add(format!("new {c:02}"), 1.0);
                    add("new rel".into(), f64::from(r.relation));
                    self.since.insert(k, (c, s.turn));
                }
                _ => {}
            }
        }
    }
}
#[test]
#[ignore = "tmp"]
fn tmp_trade() {
    let config = common::config();
    let mut saves: Vec<_> = common::saves()
        .iter()
        .map(|p| common::load(p, &config))
        .collect();
    saves.sort_by_key(|s| s.turn);
    let mut o = Life::default();
    for s in &saves {
        o.see(s);
    }
    let dice = 10u64;
    let first = &saves[0];
    let last = saves.last().unwrap().turn;
    let runs: Vec<Life> = std::thread::scope(|sc| {
        let h: Vec<_> = (0..dice)
            .map(|d| {
                sc.spawn(move || {
                    let mut s = first.clone();
                    s.seed ^= (d + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    let mut l = Life::default();
                    l.see(&s);
                    while s.turn < last {
                        s.advance(&[]);
                        l.see(&s);
                    }
                    l
                })
            })
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut keys: std::collections::BTreeSet<String> = o.n.keys().cloned().collect();
    for r in &runs {
        keys.extend(r.n.keys().cloned());
    }
    for k in keys {
        let v: Vec<f64> = runs
            .iter()
            .map(|r| r.n.get(&k).copied().unwrap_or(0.0))
            .collect();
        let m = v.iter().sum::<f64>() / v.len() as f64;
        let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        println!(
            "L {k:28} {:8.1} | {m:8.1} ({sd:.1})",
            o.n.get(&k).copied().unwrap_or(0.0)
        );
    }
}
