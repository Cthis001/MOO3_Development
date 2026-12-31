//! The figures compared: empires', planets' and trade's.

use moo3_data::gam::players::Empire as Saved;
use moo3_sim::diplomacy::Message;
use moo3_sim::system::Planet;
use moo3_sim::{Empire, GameState};

use super::{Counts, Turn};

/// One figure: its name, the port's value after the turn and the save's.
pub type Figure = (&'static str, i64, i64);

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

/// Counts each living empire's figures (`empire ...`), and in `calm` those of
/// the empires no random event struck in either game; tells every miss.
pub fn empires(
    turn: &Turn,
    played: &GameState,
    counts: &mut Counts,
    calm: &mut Counts,
    misses: &mut Vec<String>,
) {
    let (ours_struck, theirs_struck) = (struck(played), struck(&turn.b));
    for e in played.empires.iter().filter(|e| e.alive) {
        let Some(p) = turn
            .next_players
            .iter()
            .find(|p| p.slot < 32 && p.empire.name == e.name)
        else {
            continue;
        };
        let hit = ours_struck.contains(&e.name) || theirs_struck.contains(&e.name);
        for (name, ours, theirs) in figures(played, e, &p.empire, &turn.b) {
            counts.count(&format!("empire {name}"), ours == theirs);
            if !hit {
                calm.count(&format!("empire {name}"), ours == theirs);
            }
            if ours != theirs {
                let mark = if hit { " (event)" } else { "" };
                misses.push(format!(
                    "  {name:<18} {:<14} {ours}/{theirs}{mark} (turn {})",
                    e.name,
                    turn.number()
                ));
            }
        }
    }
}

/// The empires a random event struck this turn. The port draws its random
/// numbers from its own streams, so the events it strikes are not the
/// original's; an empire either game struck cannot be expected to match.
pub fn struck(s: &GameState) -> Vec<String> {
    s.events
        .active
        .iter()
        .filter(|v| v.first)
        .filter_map(|v| s.empires.iter().find(|e| e.id == v.empire))
        .map(|e| e.name.clone())
        .collect()
}

/// Every planet with the same owner in the port and in the next save: its
/// star, the port's and the save's.
pub fn owned<'a>(
    played: &'a GameState,
    next: &'a GameState,
) -> Vec<(usize, &'a Planet, &'a Planet)> {
    let mut out = Vec::new();
    let systems = played.galaxy.systems.iter().zip(&next.galaxy.systems);
    for (star, (ours, theirs)) in systems.enumerate() {
        let (Some(ours), Some(theirs)) = (ours, theirs) else {
            continue;
        };
        for p in &ours.planets {
            let q = theirs.planets.iter().find(|q| q.orbit == p.orbit);
            if let Some(q) = q.filter(|q| p.owner.is_some() && p.owner == q.owner) {
                out.push((star, p, q));
            }
        }
    }
    out
}

/// Counts every owned planet's unrest (the highest of its regions' scores,
/// whole points), tax rate and first region's infrastructure (thousandths);
/// tells the misses, and gives the sum of the gaps in unrest.
pub fn unrest(
    played: &GameState,
    next: &GameState,
    counts: &mut Counts,
    out: &mut Vec<String>,
) -> i64 {
    let mut gap = 0;
    for (si, p, q) in owned(played, next) {
        let u = |p: &Planet| moo3_sim::government::planet_unrest(&p.body.regions).trunc();
        let t = |p: &Planet| (p.tax_rate * moo3_core::Fixed::from_int(1000)).trunc();
        let infra = |p: &Planet| {
            let first = p.body.regions.first().map(|r| r.infrastructure);
            first.unwrap_or_default().to_f64()
        };
        let same = (infra(p) - infra(q)).abs() < 0.001;
        counts.count("planet unrest", u(p) == u(q));
        counts.count("planet tax rate", t(p) == t(q));
        counts.count("planet infrastructure", same);
        gap += (u(p) - u(q)).abs();
        if u(p) != u(q) || t(p) != t(q) || !same {
            let regions = |p: &Planet| -> Vec<String> {
                let regions = p.body.regions.iter();
                regions
                    .map(|r| format!("{:.2}/{}", r.unrest.to_f64(), r.unrest_state))
                    .collect()
            };
            out.push(format!(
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
            ));
        }
    }
    gap
}

/// A planet's money: its gift (colony `+0xb0`) and flag (`+0xac`), balance
/// (`+0x88`), tax income (planet `+0x30`, the planets screen's AU), gross
/// product, trade (`+0x38`), ledger AU (`+0x68`), fixed costs, grant, industry
/// and research.
pub fn money(p: &Planet) -> [(&'static str, i64); 11] {
    [
        ("gift", p.budget.gift),
        ("gift on", i64::from(p.budget.gift_on)),
        ("balance", p.budget.balance),
        ("income", p.budget.income),
        ("gross", p.economy.gross_product),
        ("trade", p.economy.trade),
        ("ledger au", p.economy.au),
        // Not the clean-up, which a save just read has no price for.
        ("upkeep", p.budget.upkeep.iter().sum()),
        ("granted", p.budget.granted),
        ("industry", p.economy.industry.trunc()),
        ("research", p.economy.research.trunc()),
    ]
}

/// Counts the money of the computers' planets: a person's orders are not in
/// the saves.
pub fn planet_money(played: &GameState, next: &GameState, counts: &mut Counts) {
    for (_, p, q) in owned(played, next) {
        let owner = p.owner.and_then(|e| next.empire(e));
        if owner.map_or(true, |e| {
            e.controller == moo3_sim::empire::Controller::Human
        }) {
            continue;
        }
        for ((name, ours), (_, theirs)) in money(p).into_iter().zip(money(q)) {
            counts.count(&format!("planet {name}"), ours == theirs);
        }
    }
}

/// Counts the trade agreements proposed in the turn whose size is what the
/// port works out from the save before it, with the star sets
/// (`Empire::shared_stars`, `near_stars`) and, as `trade size, no star
/// sets`, without them (U-10). No dice are in this.
pub fn trade_sizes(turn: &Turn, counts: &mut Counts, out: &mut Vec<String>) {
    let (a, b) = (&turn.a, &turn.b);
    let offers = |s: &GameState| -> Vec<Message> {
        let sides = s.diplomacy.relations.iter().flat_map(|r| &r.sides);
        sides
            .flat_map(|side| &side.read)
            .filter(|m| moo3_sim::diplomacy::trade_column(m.kind).is_some())
            .cloned()
            .collect()
    };
    let old = offers(a);
    let mut bare = a.clone();
    for e in &mut bare.empires {
        e.shared_stars.clear();
        e.near_stars.clear();
    }
    for m in offers(b) {
        // One sent this turn, not an answer coming back.
        let back = |o: &&Message| (o.kind, o.from) == (m.kind, m.from);
        if old.iter().any(|o| back(&o) && o.to == m.to) {
            continue;
        }
        let size = |s: &GameState| s.trade_offer(m.kind, m.from, m.to).map(|t| t.0);
        let (ours, before) = (size(a), size(&bare));
        counts.count("trade size", ours == Some(m.size));
        counts.count("trade size, no star sets", before == Some(m.size));
        if ours != Some(m.size) || before != Some(m.size) {
            out.push(format!(
                "  turn {} kind {} {:?} to {:?}: {ours:?}, without the sets {before:?}, save {}",
                b.turn, m.kind, m.from, m.to, m.size
            ));
        }
    }
}

/// Counts the empires whose two star sets for trade are the next save's.
pub fn star_sets(turn: &Turn, played: &GameState, counts: &mut Counts, out: &mut Vec<String>) {
    for (x, y) in played.empires.iter().zip(&turn.b.empires) {
        counts.count("shared stars", x.shared_stars == y.shared_stars);
        counts.count("near stars", x.near_stars == y.near_stars);
        if x.near_stars != y.near_stars {
            out.push(format!(
                "  turn {} {}: near {:?}, save {:?}",
                turn.b.turn, x.name, x.near_stars, y.near_stars
            ));
        }
    }
}
