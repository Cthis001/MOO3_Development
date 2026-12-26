//! What is left at the stars where a battle may have happened, in the port
//! and in the original.

use std::collections::{BTreeMap, BTreeSet};

use moo3_core::StarId;
use moo3_sim::modifiers::Tag;
use moo3_sim::GameState;
use moo3_sim::TurnReport;

use super::{Counts, Turn};

const BASES: [&str; 4] = ["PlnShd01", "MisBase1", "BeamBase", "SpaceBas"];

/// Empire name -> design name -> ships at the star (not on a lane).
type Ships = BTreeMap<String, BTreeMap<String, u32>>;
/// Orbit -> (owner name, bases).
type Bases = BTreeMap<u8, (String, Vec<&'static str>)>;

fn ships_at(state: &GameState, star: StarId) -> Ships {
    let mut out = Ships::new();
    let f = &state.fleets;
    for s in f.ships.iter().filter(|s| !s.gone && s.star == star) {
        let moving = s
            .task_force
            .and_then(|t| f.task_forces.get(t.0 as usize))
            .is_some_and(|t| t.travel.is_some());
        if moving {
            continue;
        }
        let empire = state
            .empire(s.owner)
            .map_or_else(|| format!("#{}", s.owner.0), |e| e.name.clone());
        let design = state
            .design(s.owner, s.design)
            .map_or_else(|| format!("design {}", s.design), |d| d.name.clone());
        *out.entry(empire).or_default().entry(design).or_default() += 1;
    }
    out
}

fn bases_at(state: &GameState, star: StarId) -> Bases {
    let mut out = Bases::new();
    let Some(Some(system)) = state.galaxy.systems.get(star.0 as usize) else {
        return out;
    };
    for p in &system.planets {
        let Some(owner) = p.owner else { continue };
        let name = state
            .empire(owner)
            .map_or_else(|| format!("#{}", owner.0), |e| e.name.clone());
        let have: Vec<&'static str> = BASES
            .into_iter()
            .filter(|b| p.buildings.iter().any(|t| *t == Tag::new(b)))
            .collect();
        out.insert(p.orbit, (name, have));
    }
    out
}

fn show_ships(s: &Ships) -> String {
    let parts: Vec<String> = s
        .iter()
        .map(|(e, d)| {
            let ds: Vec<String> = d.iter().map(|(n, c)| format!("{n} x{c}")).collect();
            format!("{e}: {}", ds.join(", "))
        })
        .collect();
    parts.join("; ")
}

fn show_bases(b: &Bases) -> String {
    let parts: Vec<String> = b
        .iter()
        .filter(|(_, (_, v))| !v.is_empty())
        .map(|(o, (e, v))| format!("orbit {o} {e} [{}]", v.join(" ")))
        .collect();
    parts.join("; ")
}

/// Counts the battle stars where something changed whose ships, survivors
/// and bases are the next save's, and tells each star in `out`.
pub fn battles(
    turn: &Turn,
    played: &GameState,
    report: &TurnReport,
    counts: &mut Counts,
    out: &mut Vec<String>,
) {
    let (a, b) = (&turn.a, &turn.b);
    let mut at: BTreeSet<StarId> = report.battles.iter().map(|r| r.star).collect();
    at.extend(moo3_sim::battle::find_battles(a).iter().map(|c| c.star));
    at.extend(moo3_sim::battle::find_battles(b).iter().map(|c| c.star));
    let mut header = false;
    for star in at {
        let (sa, sp, sb) = (ships_at(a, star), ships_at(played, star), ships_at(b, star));
        let (ba, bp, bb) = (bases_at(a, star), bases_at(played, star), bases_at(b, star));
        let fought = report.battles.iter().filter(|r| r.star == star).count();
        if sa == sp && sa == sb && ba == bp && ba == bb && fought == 0 {
            continue;
        }
        if !header {
            out.push(format!(
                "{} -> {} (turn {})",
                turn.file,
                turn.next_file,
                turn.number()
            ));
            header = true;
        }
        counts.count("battle ships", sp == sb);
        counts.count("battle bases", bp == bb);
        // Only the empires that were there before: what survived.
        let kept = |s: &Ships| -> Ships {
            s.iter()
                .filter(|(e, _)| sa.contains_key(*e))
                .map(|(e, d)| {
                    let d = d
                        .iter()
                        .filter(|(n, _)| sa[e].contains_key(*n))
                        .map(|(n, c)| (n.clone(), (*c).min(sa[e][n])))
                        .collect();
                    (e.clone(), d)
                })
                .collect()
        };
        let same = kept(&sp) == kept(&sb);
        counts.count("battle survivors", same);
        let mark = match (same, bp == bb) {
            (true, true) => "",
            (false, true) => " SURVIVORS DIFFER",
            (true, false) => " BASES DIFFER",
            (false, false) => " SURVIVORS AND BASES DIFFER",
        };
        out.push(format!("  star {}: port battles {fought}{mark}", star.0));
        out.push(format!("    before ships: {}", show_ships(&sa)));
        out.push(format!("    port   ships: {}", show_ships(&sp)));
        out.push(format!("    save   ships: {}", show_ships(&sb)));
        out.push(format!("    before bases: {}", show_bases(&ba)));
        out.push(format!("    port   bases: {}", show_bases(&bp)));
        out.push(format!("    save   bases: {}", show_bases(&bb)));
        for r in report.battles.iter().filter(|r| r.star == star) {
            out.push(format!(
                "    port battle {:?}: ships {:?} planets {:?} hull {:?} lost {:?} retreated {:?} winner {:?}",
                r.empires, r.ships, r.planets, r.hull, r.lost, r.retreated, r.winner
            ));
        }
    }
}
