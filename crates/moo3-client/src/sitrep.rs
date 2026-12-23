//! The situation report: what the last turn told the player.
//!
//! The sim raises the original's reports as its systems run
//! ([`moo3_sim::reports`]); each is written out here from its
//! `ReportType` row's texts (`Sitrep.txt`), the values put in for
//! `%Value1%`, `%Value2%`, `%subject%`, `%race1%` and `%race2%`. What the
//! sim does not report yet is found by comparing the state before and
//! after the turn.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x587500: Leader names as links, and which of a report's texts is shown.
// - 0x7bc1f0: Leader names as links, and which of a report's texts is shown.

use moo3_core::EmpireId;
use moo3_data::rules::sitrep::{Priority, ReportType};
use moo3_sim::reports::{kind, Report, Value};
use moo3_sim::{GameState, Issuer, TurnReport};

use crate::main_screen::{planet_name, Names, Table};

/// How the original colours a report: green for good news, yellow for
/// things to watch, red for trouble, and events (random events, in a
/// taller box with a large picture). In this order the screen lists them
/// (`0x5880b0` walks the reporter's lists red, event, yellow, green).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Red,
    Event,
    Yellow,
    Green,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub severity: Severity,
    pub text: String,
    /// The filter group (`0x587d50`): 0 none, 1 `TECH_BRKTHRU`,
    /// 2 `TF_BUILT`, 3 `SPIES`, 4 `MILT_CONST`, 5 `CONST`, 6 `MIGRATE`.
    pub class: u8,
    /// The row's `Icon` picture, empty for none.
    pub icon: String,
    /// Where its text's link leads, when the port follows it.
    pub link: Option<Link>,
}

/// A link of a report's own text (`<H>#<Diplomacy>#Diplomacy<H>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// The foreign office's DIPLOMACY tab (`0x456740`).
    Diplomacy,
}

/// The link in a text as the strings have it.
fn link(text: &str) -> Option<Link> {
    text.contains("<H>#<Diplomacy>#").then_some(Link::Diplomacy)
}

/// A report kind as the screen shows it: its colour, filter group, icon
/// and texts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kind {
    pub priority: Option<Priority>,
    /// See [`Item::class`].
    pub class: u8,
    pub icon: String,
    /// `TextTag`, `TextTag2`, `TextTag3` resolved; missing ones left out.
    pub texts: Vec<String>,
}

/// A row's `Class` as its filter group (`0x587d50`; anything else is 0).
pub fn class_of(class: &str) -> u8 {
    match class.trim().to_ascii_uppercase().as_str() {
        "TECH_BRKTHRU" => 1,
        "TF_BUILT" => 2,
        "SPIES" => 3,
        "MILT_CONST" => 4,
        "CONST" => 5,
        "MIGRATE" => 6,
        _ => 0,
    }
}

/// The screen's filter check boxes (`FilterNR`) and the bit of the
/// filter word each sets (`0x457470`: `FilterN` is bit N-1). The word is
/// kept in the player's settings (`+0x4c` of `+0x8c` of `0x9d8d94`).
pub const FILTERS: [(&str, u16); 9] = [
    ("Filter1R", 0x1),   // Green Items
    ("Filter2R", 0x2),   // Yellow Items
    ("Filter3R", 0x4),   // Espionage
    ("Filter4R", 0x8),   // Military Const.
    ("Filter5R", 0x10),  // Red Items
    ("Filter6R", 0x20),  // Tech Breakthroughs
    ("Filter7R", 0x40),  // Construction
    ("Filter8R", 0x80),  // Built Task Forces
    ("Filter9R", 0x100), // Migration
];

/// Every filter on: every report shows.
pub const ALL_FILTERS: u16 = 0x1ff;

/// Whether a report passes the filters (`0x5881b0`): its colour's box and
/// its group's box must both be checked. Events are never filtered, as
/// `0x5880b0` takes the event list without asking (kept as the original).
pub fn passes(item: &Item, filters: u16) -> bool {
    let colour = match item.severity {
        Severity::Event => return true,
        Severity::Green => 0x1,
        Severity::Yellow => 0x2,
        Severity::Red => 0x10,
    };
    let group = match item.class {
        1 => 0x20,
        2 => 0x80,
        3 => 0x4,
        4 => 0x8,
        5 => 0x40,
        6 => 0x100,
        _ => 0,
    };
    filters & colour != 0 && (group == 0 || filters & group != 0)
}

/// The item template each colour is drawn from (`0x457190`).
pub fn template(s: Severity) -> &'static str {
    match s {
        Severity::Red => "Sitrep_Red_Item_template",
        Severity::Event => "Sitrep_Event_Item_template",
        Severity::Yellow => "Sitrep_Yellow_Item_template",
        Severity::Green => "Sitrep_Green_Item_template",
    }
}

/// The gap between the listed reports (`ReprtLst`'s `AUTOSTCK`).
pub const ITEM_GAP: f32 = 5.0;

/// The header texts (`0x457690`): `SITRGCYC` with the galactic cycle to
/// one place (`%s %.1f`), and `SITRGTRN` with the turn (`%s %d`).
pub fn header(state: &GameState, strings: Option<&moo3_data::Strings>) -> (String, String) {
    let word = |key: &str, english: &str| {
        strings
            .and_then(|s| s.get(key))
            .unwrap_or(english)
            .trim()
            .to_owned()
    };
    (
        format!(
            "{} {}",
            word("SITRGCYC", "GALACTIC CYCLE"),
            crate::main_screen::galactic_cycle(state)
        ),
        format!(
            "{} {}",
            word("SITRGTRN", "GAME TURN"),
            crate::main_screen::shown_turn(state)
        ),
    )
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
                    class: class_of(&t.class),
                    icon: t.icon.trim().to_owned(),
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
        Some(Priority::Event) => Severity::Event,
        // The port's own reports, with no row.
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
        Value::Bill { id, target } => {
            crate::main_screen::bill_title(state, &names.strings, *id, *target)
        }
        Value::Number(n) => n.to_string(),
        Value::Spy(n) => crate::personnel::operative_name(state, Some(&names.strings), *n),
        Value::Text(name) => name.clone(),
        Value::Area(code) => crate::main_screen::area_name(names, u8::try_from(*code).unwrap_or(0)),
        Value::Units { kind, count } => {
            let tech = moo3_sim::ground::UNIT_TECH.get(usize::from(*kind));
            let name = tech
                .copied()
                .flatten()
                .map_or_else(|| format!("Unit {kind}"), |id| Names::get(&names.techs, id));
            // `0x665270`: how many, when more than one.
            if *count > 1 {
                format!("{name} x {count}")
            } else {
                name
            }
        }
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
    let class = kind.map_or(0, |k| k.class);
    let icon = kind.map(|k| k.icon.clone()).unwrap_or_default();
    let Some(text) = kind
        .filter(|k| !k.texts.is_empty())
        .map(|k| &k.texts[pick % k.texts.len()])
    else {
        return Item {
            severity,
            text: report.kind.clone(),
            class,
            icon,
            link: None,
        };
    };
    let value = |v: &Option<Value>| {
        v.as_ref()
            .map_or_else(String::new, |v| value_text(state, names, v))
    };
    let race = |e: Option<EmpireId>| e.map_or_else(String::new, |e| empire_name(state, e));
    let link = link(text);
    let mut text = fill(&shown(text), "%value1%", &value(&report.value1));
    text = fill(&text, "%value2%", &value(&report.value2));
    text = fill(&text, "%value3%", &value(&report.value3));
    text = fill(&text, "%subject%", &value(&report.subject));
    text = fill(&text, "%race1%", &race(report.race1));
    text = fill(&text, "%race2%", &race(report.race2));
    Item {
        severity,
        text,
        class,
        icon,
        link,
    }
}

fn star_name(state: &GameState, star: moo3_core::StarId) -> String {
    state
        .galaxy
        .names
        .get(star.0 as usize)
        .cloned()
        .unwrap_or_else(|| format!("Star {}", star.0))
}

/// A link as the original writes it into a report's values, and its own
/// texts about messages
/// (`<H>#<Planet>id#Name<H>`, `0x587170`, `0x587410`): what it shows.
fn shown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("<H>") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 3..];
        let Some(end) = after.find("<H>") else {
            rest = after;
            break;
        };
        let link = &after[..end];
        out.push_str(link.rsplit('#').next().unwrap_or(link).trim_end());
        rest = &after[end + 3..];
    }
    out.push_str(rest);
    out.trim_end().to_owned()
}

/// The reports an original save kept for its player (`SITREPSV`), as the
/// original shows them when the save is loaded: `0x588430` posts each
/// again through `0x587b30` with its saved values. Its four texts are the
/// args block's strings at `+0x10`, `+0x28`, `+0x40` and `+0x58`, that is
/// `%subject%`, `%Value1%`, `%Value2%` and `%Value3%`; links show their
/// names. The original picks the text again with `rand()`; here `pick`
/// does, by the line's place. Listed red, events, yellow, then green.
pub fn from_save(
    names: &Names,
    items: &[moo3_data::gam::small::SitRepItem],
    turn: u32,
) -> Vec<Item> {
    let mut out: Vec<Item> = items
        .iter()
        .enumerate()
        .map(|(i, saved)| {
            let kind = names.reports.get(saved.kind.trim());
            let severity = severity(kind.and_then(|k| k.priority));
            let class = kind.map_or(0, |k| k.class);
            let icon = kind.map(|k| k.icon.clone()).unwrap_or_default();
            let mut to = None;
            let text = match kind.filter(|k| !k.texts.is_empty()) {
                Some(k) => {
                    let pick = (turn as usize).wrapping_add(i) % k.texts.len();
                    to = link(&k.texts[pick]);
                    let mut text = shown(&k.texts[pick]);
                    for (key, v) in ["%subject%", "%value1%", "%value2%", "%value3%"]
                        .iter()
                        .zip(&saved.texts)
                    {
                        text = fill(&text, key, &shown(v));
                    }
                    text = fill(&text, "%race1%", "");
                    fill(&text, "%race2%", "")
                }
                None => saved.kind.clone(),
            };
            Item {
                severity,
                text,
                class,
                icon,
                link: to,
            }
        })
        .collect();
    out.sort_by_key(|i| i.severity);
    out
}

/// What the turn `report` ran told `player`: the sim's reports, then
/// what changed between `before` and `after` that it does not report yet
/// (refused orders, planets gained and lost some other way, task forces
/// that arrived and a treasury in debt). These have no `ReportType` row
/// in the original, which tells none of them. Red
/// first, then events, yellow and green.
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
        // A kind with no row in the report table is never shown, as in the
        // original: a senate proposal passed, for one.
        if !names.reports.is_empty() && !names.reports.contains_key(&r.kind) {
            continue;
        }
        // What was built on a planet, its unrest or a battle for it does
        // not say that it changed hands.
        let aside = r.kind == kind::CONSTRUCTION_COMPLETE
            || r.kind == kind::MILT_CONSTRUCTION_COMPLETE
            || r.kind.starts_with("Unrest")
            || r.kind.starts_with("SB")
            || r.kind.ends_with("PlanetDefenseless");
        if let (Some(Value::Planet { star, orbit }), false) = (&r.value1, aside) {
            told.insert((star.0 as usize, *orbit));
        }
        let pick = (report.turn as usize).wrapping_add(i);
        out.push(write(after, names, r, pick));
    }
    let mut add = |severity, text: String| {
        out.push(Item {
            severity,
            text,
            class: 0,
            icon: String::new(),
            link: None,
        })
    };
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
    // A field's new level is the sim's `TechTheoreticalComplete` report
    // (SITRF008), so it is not told twice here.
    if let (Some(_), Some(f)) = empires {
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
            Severity::Event => "EVENT",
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
            condemned: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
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
            blockaded: Vec::new(),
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
        // Something finished on a planet does not hide that it was lost.
        let mut report = report;
        let lost = Value::Planet {
            star: moo3_core::StarId(0),
            orbit: 1,
        };
        report
            .reports
            .push(Report::new(me, kind::CONSTRUCTION_COMPLETE).value1(lost));
        let items = changes(&before, &after, &report, me, &Names::default());
        let texts: Vec<_> = items.iter().map(|i| i.text.as_str()).collect();
        assert!(texts.contains(&"Alpha I is now ours"), "{texts:?}");
        assert!(texts.contains(&"Alpha II has been lost"), "{texts:?}");
        assert!(items.windows(2).all(|w| w[0].severity <= w[1].severity));
        assert_eq!(table(&[]).rows.len(), 1);
    }

    #[test]
    fn filters_hide_by_colour_and_group_but_never_events() {
        let item = |severity, class| Item {
            severity,
            text: String::new(),
            class,
            icon: String::new(),
            link: None,
        };
        let migrate = item(Severity::Yellow, class_of("Migrate"));
        assert!(passes(&migrate, ALL_FILTERS));
        assert!(!passes(&migrate, ALL_FILTERS & !0x100));
        assert!(!passes(&migrate, ALL_FILTERS & !0x2));
        let red = item(Severity::Red, 0);
        assert!(!passes(&red, ALL_FILTERS & !0x10));
        assert!(passes(&item(Severity::Event, 6), 0));
        assert_eq!(class_of("TECH_BRKTHRU"), 1);
        assert_eq!(class_of("Reg"), 0);
        let mut order = [
            Severity::Green,
            Severity::Event,
            Severity::Red,
            Severity::Yellow,
        ];
        order.sort();
        assert_eq!(
            order,
            [
                Severity::Red,
                Severity::Event,
                Severity::Yellow,
                Severity::Green
            ]
        );
    }

    #[test]
    fn reports_are_written_from_their_texts() {
        let me = EmpireId(1);
        let mut state = GameState::new(3, &GalaxyConfig::default());
        state.galaxy.systems = vec![Some(StarSystem {
            blockaded: Vec::new(),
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
                ..Kind::default()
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
        // One with no row is not in the turn's list.
        let mut turn = state.clone().advance_turn();
        turn.reports = vec![Report::new(me, "Found"), r];
        let list = changes(&state, &state, &turn, me, &names);
        assert_eq!(list.len(), 1, "{list:?}");
        assert_ne!(list[0].text, "Unknown");
    }

    /// `PendingMessages` links to the DIPLOMACY tab, in the turn's list and
    /// in a save's, once each.
    #[test]
    fn a_text_with_a_link_shows_its_name_and_leads_there() {
        let me = EmpireId(1);
        let state = GameState::new(3, &GalaxyConfig::default());
        let mut names = Names::default();
        names.reports.insert(
            kind::PENDING_MESSAGES.into(),
            Kind {
                priority: Some(Priority::Event),
                texts: vec!["Read the <H>#<Diplomacy>#Letters<H> soon.".into()],
                ..Kind::default()
            },
        );
        let mut turn = state.clone().advance_turn();
        turn.reports = vec![Report::new(me, kind::PENDING_MESSAGES)];
        let list = changes(&state, &state, &turn, me, &names);
        let saved = moo3_data::gam::small::SitRepItem {
            kind: kind::PENDING_MESSAGES.into(),
            field_08: 0,
            field_10: 0,
            texts: Default::default(),
            field_last: 6,
        };
        for list in [list, from_save(&names, &[saved], 2)] {
            assert_eq!(list.len(), 1, "{list:?}");
            assert_eq!(list[0].text, "Read the Letters soon.");
            assert_eq!(list[0].link, Some(Link::Diplomacy));
            assert_eq!(list[0].severity, Severity::Event);
        }
    }

    #[test]
    fn a_saved_report_shows_its_links_names() {
        assert_eq!(shown("<H>#<DEA>7013120+8589934600#Urna III<H>"), "Urna III");
        assert_eq!(shown("<H>#<Leaders>#MH-261 <H> left"), "MH-261 left");
        assert_eq!(shown("HUMAN "), "HUMAN");
        let mut names = Names::default();
        names.reports.insert(
            "Built".into(),
            Kind {
                priority: Some(Priority::Yellow),
                class: 5,
                texts: vec![
                    "Construction of %Value2% has been completed on planet %Value1%.".into(),
                ],
                ..Kind::default()
            },
        );
        names.reports.insert(
            "Stolen".into(),
            Kind {
                priority: Some(Priority::Red),
                texts: vec!["Spies stole %value1%.".into()],
                ..Kind::default()
            },
        );
        let item = |kind: &str, v1: &str, v2: &str| moo3_data::gam::small::SitRepItem {
            kind: kind.into(),
            field_08: 0,
            field_10: 0,
            texts: [String::new(), v1.into(), v2.into(), String::new()],
            field_last: 6,
        };
        let got = from_save(
            &names,
            &[
                item("Built", "<H>#<DEA>1+2#Urna III<H>", "Space Port"),
                item("Stolen", "<H>#<Research>Netizens#Netizenship<H>", "HUMAN "),
                item("NoRow", "", ""),
            ],
            99,
        );
        let texts: Vec<_> = got.iter().map(|i| (i.severity, i.text.as_str())).collect();
        assert_eq!(
            texts,
            [
                (Severity::Red, "Spies stole Netizenship."),
                (
                    Severity::Yellow,
                    "Construction of Space Port has been completed on planet Urna III."
                ),
                (Severity::Yellow, "NoRow"),
            ]
        );
        assert_eq!(got[1].class, 5);
    }

    #[test]
    fn the_sims_reports_read_as_the_originals_texts() {
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let types = moo3_data::rules::sitrep::load(&install.rules().unwrap()).unwrap();
        let strings = install.strings("English").unwrap();
        let mut names = Names::default();
        load_names(&mut names, &types, &strings);
        names.techs.insert("Netizens".into(), "Netizenship".into());
        let state = GameState::new(3, &GalaxyConfig::default());
        // `TechPrototype` (`0x55e740`): SITRF007, all three texts alike.
        let r =
            Report::new(EmpireId(1), kind::TECH_PROTOTYPE).value1(Value::Tech("Netizens".into()));
        for pick in 0..3 {
            let item = write(&state, &names, &r, pick);
            assert_eq!(
                item.text,
                "Good news! Netizenship is now ready to enter the prototype phase.  \
                 We will send updates on our progress."
            );
            assert_eq!((item.severity, item.class), (Severity::Yellow, 1));
        }
        // Every report the sim raises by name has a row with a text, so
        // none shows its bare name. `OutpostShipLanded`,
        // `ColonyFailedGuardianPlanet` and `BillNotSeconded` have none in
        // the original either (original-bugs.md 22) and are not raised.
        for k in [
            kind::SPECIAL_DISCOVERED,
            kind::SPLINTER_COLONY,
            kind::LOST_PLANET_POP_DOWN,
            kind::NEW_COLONY,
            kind::TARGETED_MIGRATION,
            kind::FIRST_CONTACT,
            kind::REESTABLISH_CONTACT,
            kind::ACCEPTED_OFFER,
            kind::DECLINED_OFFER,
            kind::BILL_PROPOSED,
            kind::BILL_FAIL,
            kind::TECH_LEVEL,
            kind::TECH_PROTOTYPE,
            kind::EMPIRE_BANKRUPT,
            kind::EXP_ENTIRE_SYSTEM,
            kind::TECH_VISIBLE,
            kind::TECH_AVAILABLE,
            kind::TECH_COMPLETE,
            kind::TECH_POSITIVE_OVERRUN,
            kind::TECH_OVERRUN,
            kind::CONSTRUCTION_COMPLETE,
            kind::MILT_CONSTRUCTION_COMPLETE,
            kind::SB_ATTACK_WON,
            kind::SB_ATTACK_LOST,
            kind::SB_DEFEND_WON,
            kind::SB_DEFEND_LOST,
            kind::THEIR_PLANET_DEFENSELESS,
            kind::OUR_PLANET_DEFENSELESS,
        ] {
            let k = names
                .reports
                .get(k)
                .unwrap_or_else(|| panic!("{k}: no row"));
            assert!(!k.texts.is_empty());
        }
        // What a spy's life tells: each row, and the target's.
        use moo3_sim::reports::SpyNews::*;
        for news in [
            Built,
            DeadNoLuck,
            DeadImprisonedKilled,
            DeadSuicideCaptured,
            DeadKilledCaptured,
            DeadSuicideEscaping,
            DeadKilledEscaping,
            DeadKilledSqueeze,
            PrisonEscapeCapture,
            PrisonSqueeze,
            EscapesPrison,
            EscapesCapture,
            SqueezeLetGo,
            InsertFailedEvades,
            MissionFailedEvades,
            ExtractFailedEvades,
            MissionFailed,
            InsertFailed,
            ExtractFailed,
            InsertSuccess,
            ExtractSuccess,
        ] {
            let told = moo3_sim::reports::spy(news, EmpireId(1), Some(EmpireId(2)), 0);
            assert_eq!(told.len(), 1 + usize::from(news.both()));
            for r in told {
                let k = names.reports.get(&r.kind);
                assert_eq!(k.map(|k| k.texts.len()), Some(3), "{}", r.kind);
                for pick in 0..3 {
                    let text = write(&state, &names, &r, pick).text;
                    assert!(!text.contains(['%', '\\']), "{text}");
                }
            }
        }
        // The sabotaged project of the turn QA compared.
        let r = Report::new(EmpireId(1), "ProjectFacilityT");
        assert!(write(&state, &names, &r, 0).text.starts_with("One of our"));
        // Several of a unit, and ones named by the game.
        let r = Report::new(EmpireId(1), kind::MILT_CONSTRUCTION_COMPLETE)
            .value1(Value::Star(moo3_core::StarId(0)))
            .value2(Value::Units { kind: 1, count: 3 });
        names.techs.insert("SpcMarin".into(), "Marine".into());
        assert!(write(&state, &names, &r, 0).text.contains("Marine x 3"));
    }
}
