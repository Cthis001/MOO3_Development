//! The situation report: what the last turn told the player.
//!
//! The sim raises the original's reports as its systems run
//! ([`moo3_sim::reports`]); each is written out here from its
//! `ReportType` row's texts (`Sitrep.txt`), the values put in for
//! `%Value1%`, `%Value2%`, `%subject%`, `%race1%` and `%race2%`. What the
//! sim does not report yet is found by comparing the state before and
//! after the turn.

use moo3_core::EmpireId;
use moo3_data::rules::sitrep::{Priority, ReportType};
use moo3_sim::reports::{Report, Value};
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

/// A report kind as the screen shows it: its colour and its texts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kind {
    pub priority: Option<Priority>,
    /// `TextTag`, `TextTag2`, `TextTag3` resolved; missing ones left out.
    pub texts: Vec<String>,
}

/// Keep the report kinds and the strings for writing reports out.
pub fn load_names(names: &mut Names, types: &[ReportType], strings: &moo3_data::Strings) {
    names.reports = types
        .iter()
        .map(|t| {
            let texts = t
                .texts
                .iter()
                .filter_map(|tag| strings.get(tag.trim()))
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            (
                t.key.clone(),
                Kind {
                    priority: t.priority,
                    texts,
                },
            )
        })
        .collect();
    names.strings = strings.clone();
}

fn severity(p: Option<Priority>) -> Severity {
    match p {
        Some(Priority::Red) => Severity::Red,
        Some(Priority::Green) => Severity::Green,
        _ => Severity::Yellow,
    }
}

/// What a value shows as.
fn value_text(state: &GameState, names: &Names, v: &Value) -> String {
    match v {
        Value::Planet { star, orbit } => {
            let index = state
                .galaxy
                .systems
                .get(star.0 as usize)
                .and_then(|s| s.as_ref())
                .and_then(|s| s.planets.iter().position(|p| p.orbit == *orbit))
                .unwrap_or(usize::from(*orbit));
            planet_name(state, star.0 as usize, index)
        }
        Value::Star(star) => star_name(state, *star),
        Value::Empire(e) => empire_name(state, *e),
        Value::String(tag) => {
            let id: String = tag
                .0
                .iter()
                .take_while(|b| **b != 0)
                .map(|b| char::from(*b))
                .collect();
            let id = id.trim();
            names.strings.get(id).unwrap_or(id).to_owned()
        }
        Value::Tech(id) => Names::get(&names.techs, id),
        Value::Field(id) => Names::get(&names.fields, id),
        Value::Species(n) => state
            .races
            .as_ref()
            .and_then(|r| r.habitability.iter().find(|h| h.species == *n))
            .map_or_else(|| format!("Species {n}"), |h| h.name.clone()),
        Value::Bill { id, target } => crate::main_screen::bill_title(state, *id, *target),
        Value::Number(n) => n.to_string(),
        // The port loads how many operative names there are, not the names.
        Value::Spy(n) => format!("Operative {}", n + 1),
    }
}

fn empire_name(state: &GameState, e: EmpireId) -> String {
    state
        .empires
        .iter()
        .find(|x| x.id == e)
        .map_or_else(|| format!("Empire {}", e.0), |x| x.name.clone())
}

/// Put `with` in for `key` (`%Value1%` and the like) wherever it comes,
/// in any case, as the original's statement generator does.
fn fill(text: &str, key: &str, with: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let key = key.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = lower[at..].find(&key) {
        out.push_str(&text[at..at + i]);
        out.push_str(with);
        at += i + key.len();
    }
    out.push_str(&text[at..]);
    out
}

/// A report written out. The original picks one of its texts with C
/// `rand()`; here `pick` chooses, so a report reads the same each time
/// the screen is drawn. A kind with no row or no text shows its name.
pub fn write(state: &GameState, names: &Names, report: &Report, pick: usize) -> Item {
    let kind = names.reports.get(&report.kind);
    let severity = severity(kind.and_then(|k| k.priority));
    let Some(text) = kind
        .filter(|k| !k.texts.is_empty())
        .map(|k| &k.texts[pick % k.texts.len()])
    else {
        return Item {
            severity,
            text: report.kind.clone(),
        };
    };
    let value = |v: &Option<Value>| {
        v.as_ref()
            .map_or_else(String::new, |v| value_text(state, names, v))
    };
    let race = |e: Option<EmpireId>| e.map_or_else(String::new, |e| empire_name(state, e));
    let mut text = fill(text, "%value1%", &value(&report.value1));
    text = fill(&text, "%value2%", &value(&report.value2));
    text = fill(&text, "%value3%", &value(&report.value3));
    text = fill(&text, "%subject%", &value(&report.subject));
    text = fill(&text, "%race1%", &race(report.race1));
    text = fill(&text, "%race2%", &race(report.race2));
    Item { severity, text }
}

fn star_name(state: &GameState, star: moo3_core::StarId) -> String {
    state
        .galaxy
        .names
        .get(star.0 as usize)
        .cloned()
        .unwrap_or_else(|| format!("Star {}", star.0))
}

/// What the turn `report` ran told `player`: the sim's reports, then
/// what changed between `before` and `after` that it does not report yet
/// (refused orders, planets gained and lost some other way, task forces
/// that arrived, research levels reached and a treasury in debt). Red
/// first, then yellow, then green.
pub fn changes(
    before: &GameState,
    after: &GameState,
    report: &TurnReport,
    player: EmpireId,
    names: &Names,
) -> Vec<Item> {
    let mut out = Vec::new();
    let mut told = std::collections::BTreeSet::new();
    for (i, r) in report.reports.iter().enumerate() {
        if r.empire != player {
            continue;
        }
        if let Some(Value::Planet { star, orbit }) = &r.value1 {
            told.insert((star.0 as usize, *orbit));
        }
        let pick = (report.turn as usize).wrapping_add(i);
        out.push(write(after, names, r, pick));
    }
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
            if told.contains(&(star, q.orbit)) {
                continue;
            }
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
            migration_targets: 0,
            zones: Vec::new(),
            standing: Default::default(),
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
                destroyed: false,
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
            viceroy_off: false,
            repeat: false,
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

    #[test]
    fn reports_are_written_from_their_texts() {
        let me = EmpireId(1);
        let mut state = GameState::new(3, &GalaxyConfig::default());
        state.galaxy.systems = vec![Some(StarSystem {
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
            planets: vec![planet(None), {
                let mut p = planet(Some(me));
                p.orbit = 4;
                p
            }],
        })];
        state.galaxy.names = vec!["Alpha".into()];
        let mut names = Names::default();
        names.reports.insert(
            "Found".into(),
            Kind {
                priority: Some(Priority::Green),
                texts: vec![
                    "%Value2% found on %VALUE1%.".into(),
                    "On %value1%: %value2%.".into(),
                ],
            },
        );
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::StringTable::parse_str("t.txt", "\\*spGem Gems"));
        names.strings = strings;
        let r = Report::new(me, "Found")
            .value1(Value::Planet {
                star: moo3_core::StarId(0),
                orbit: 4,
            })
            .value2(Value::String(moo3_sim::specials::name_tag("spGem")));
        let item = write(&state, &names, &r, 0);
        assert_eq!(item.severity, Severity::Green);
        assert_eq!(item.text, "Gems found on Alpha II.");
        assert_eq!(write(&state, &names, &r, 3).text, "On Alpha II: Gems.");
        // A kind with no text shows its name.
        let r = Report::new(me, "Unknown");
        assert_eq!(write(&state, &names, &r, 0).text, "Unknown");
    }
}
