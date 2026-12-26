//! Colony task forces that reached their planet: did they land, in the port
//! and in the original?

use moo3_core::{EmpireId, StarId};
use moo3_sim::GameState;

use super::{Counts, Turn};

fn owner_of(s: &GameState, star: StarId, orbit: u8) -> Option<EmpireId> {
    s.galaxy
        .systems
        .get(star.0 as usize)
        .and_then(|x| x.as_ref())
        .and_then(|x| x.planets.iter().find(|p| p.orbit == orbit))
        .and_then(|p| p.owner)
}

/// The empires with a task force (not on a lane) or a system ship at
/// `star`, as `colonize::kept_away` counts them.
fn guards(s: &GameState, star: StarId) -> Vec<u32> {
    let mut g: Vec<u32> = s
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.active() && t.travel.is_none() && t.star == star)
        .map(|t| t.owner.0)
        .collect();
    for sh in s.fleets.ships.iter().filter(|x| !x.gone && x.star == star) {
        let system = s
            .empire(sh.owner)
            .and_then(|e| e.designs.get(usize::from(sh.design)))
            .is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::System);
        if system {
            g.push(sh.owner.0);
        }
    }
    g.sort_unstable();
    g.dedup();
    g
}

/// Counts every colony task force at the free planet it was sent to settle
/// (`landings`), and those with another empire's ships at the star
/// (`landings beside others`), which `out` lists.
pub fn landings(turn: &Turn, played: &GameState, counts: &mut Counts, out: &mut Vec<String>) {
    let Turn { file, a, b, .. } = turn;
    for t in &a.fleets.task_forces {
        let Some((star, orbit)) = t.colonize else {
            continue;
        };
        if !t.active() || t.travel.is_some() || t.star != star {
            continue;
        }
        if owner_of(a, star, orbit).is_some() {
            continue;
        }
        let save = owner_of(b, star, orbit) == Some(t.owner);
        let port = owner_of(played, star, orbit) == Some(t.owner);
        counts.count("landings", save == port);
        let others: Vec<String> = guards(a, star)
            .into_iter()
            .filter(|&o| o != t.owner.0)
            .map(|o| {
                let r = a.diplomacy.relation(t.owner, EmpireId(o));
                let treaty = r.and_then(|r| r.treaty.as_ref()).map(|m| m.kind);
                format!("{o} (treaty {treaty:?})")
            })
            .collect();
        if others.is_empty() {
            continue;
        }
        counts.count("landings beside others", save == port);
        out.push(format!(
            "turn {} star {} orbit {}: empire {} with {} there; guards before {:?}, port after {:?}, save after {:?}; settled: port {port}, save {save} ({file})",
            a.turn + 1,
            star.0,
            orbit,
            t.owner.0,
            others.join(", "),
            guards(a, star),
            guards(played, star),
            guards(b, star),
        ));
    }
}
