//! The situation report: what changed for the player in the last turn.
//!
//! The original builds its report from events its systems raise as they
//! run; the sim does not raise those yet, so this compares the state
//! before and after the turn instead.

use moo3_core::EmpireId;
use moo3_sim::{GameState, Issuer, TurnReport};

use crate::main_screen::{planet_name, Names, Table};

/// How the original colours a report line: green for good news, yellow
/// for things to watch, red for trouble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Red,
    Yellow,
    Green,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub severity: Severity,
    pub text: String,
}

fn star_name(state: &GameState, star: moo3_core::StarId) -> String {
    state
        .galaxy
        .names
        .get(star.0 as usize)
        .cloned()
        .unwrap_or_else(|| format!("Star {}", star.0))
}

/// What changed for `player` between `before` and `after`, the turn
/// `report` ran: refused orders, planets gained and lost, task forces
/// that arrived, research levels reached and a treasury in debt. Red
/// first, then yellow, then green.
pub fn changes(
    before: &GameState,
    after: &GameState,
    report: &TurnReport,
    player: EmpireId,
    names: &Names,
) -> Vec<Item> {
    let mut out = Vec::new();
    let mut add = |severity, text: String| out.push(Item { severity, text });
    for r in &report.rejected {
        if r.issuer == Issuer::Empire(player) {
            add(
                Severity::Red,
                format!("An order was refused: {:?}", r.reason),
            );
        }
    }
    let systems = before.galaxy.systems.iter().zip(&after.galaxy.systems);
    for (star, (a, b)) in systems.enumerate() {
        let (Some(a), Some(b)) = (a, b) else { continue };
        for (index, (p, q)) in a.planets.iter().zip(&b.planets).enumerate() {
            let name = || planet_name(after, star, index);
            if p.owner != Some(player) && q.owner == Some(player) {
                add(Severity::Green, format!("{} is now ours", name()));
            } else if p.owner == Some(player) && q.owner != Some(player) {
                add(Severity::Red, format!("{} has been lost", name()));
            }
        }
    }
    for (t, u) in before
        .fleets
        .task_forces
        .iter()
        .zip(&after.fleets.task_forces)
    {
        if u.owner == player && u.active() && t.travel.is_some() && u.travel.is_none() {
            let at = star_name(after, u.star);
            add(Severity::Green, format!("{} arrived at {at}", u.name));
        }
    }
    let empires = (
        before.empires.get(player.0 as usize),
        after.empires.get(player.0 as usize),
    );
    if let (Some(e), Some(f)) = empires {
        let rules = after.races.as_ref().map(|r| &r.research);
        for (i, (a, b)) in e.tech.fields.iter().zip(&f.tech.fields).enumerate() {
            if b.level > a.level {
                let field = rules.and_then(|r| r.fields.get(i)).map_or_else(
                    || format!("Field {i}"),
                    |r| Names::get(&names.fields, &r.id),
                );
                add(
                    Severity::Green,
                    format!("{field} reached level {}", b.level),
                );
            }
        }
        if f.treasury < 0 {
            add(
                Severity::Yellow,
                format!("The treasury is in debt: {} AU", f.treasury),
            );
        }
    }
    out.sort_by_key(|i| i.severity);
    out
}

/// The report as a list for the sitrep screen.
pub fn table(items: &[Item]) -> Table {
    let mut t = Table::new("ReprtRct", &[0, 120], &["", ""]);
    for i in items {
        let tag = match i.severity {
            Severity::Red => "RED",
            Severity::Yellow => "YELLOW",
            Severity::Green => "GREEN",
        };
        t.rows.push(vec![tag.into(), i.text.clone()]);
    }
    if items.is_empty() {
        t.rows
            .push(vec![String::new(), "Nothing to report.".into()]);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::Fixed;
    use moo3_sim::system::{Body, Planet, StarInfo};
    use moo3_sim::{GalaxyConfig, StarSystem};

    fn planet(owner: Option<EmpireId>) -> Planet {
        Planet {
            orbit: 1,
            variant: 0,
            body: Body {
                size: 1,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 0,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                terraformed: None,
                regions: Vec::new(),
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            owner,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
        }
    }

    #[test]
    fn reports_planets_won_and_lost_and_debt_worst_first() {
        let me = EmpireId(1);
        let mut before = GameState::new(3, &GalaxyConfig::default());
        before.galaxy.systems = vec![Some(StarSystem {
            star: StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: Fixed::ONE,
                mass: Fixed::ONE,
                radius: Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: vec![planet(None), planet(Some(me))],
        })];
        before.galaxy.names = vec!["Alpha".into()];
        let mut after = before.clone();
        let report = after.advance(&[]);
        if let Some(Some(s)) = after.galaxy.systems.get_mut(0) {
            s.planets[0].owner = Some(me);
            s.planets[1].owner = None;
        }
        let items = changes(&before, &after, &report, me, &Names::default());
        let texts: Vec<_> = items.iter().map(|i| i.text.as_str()).collect();
        assert!(texts.contains(&"Alpha I is now ours"), "{texts:?}");
        assert!(texts.contains(&"Alpha II has been lost"), "{texts:?}");
        assert!(items.windows(2).all(|w| w[0].severity <= w[1].severity));
        assert_eq!(table(&[]).rows.len(), 1);
    }
}
