//! The situation report: what the last turn told the player.
//!
//! The sim raises the original's reports as its systems run
//! ([`moo3_sim::reports`]); each is written out here from its
//! `ReportType` row's texts (`Sitrep.txt`), the values put in for
//! `%Value1%`, `%Value2%`, `%subject%`, `%race1%` and `%race2%`. Refused
//! orders and a treasury in debt are lines of the port's own.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x587500: Leader names as links, and which of a report's texts is shown.
// - 0x7bc1f0: Leader names as links, and which of a report's texts is shown.

use std::borrow::Cow;

use moo3_core::{EmpireId, GameRng};
use moo3_data::rules::sitrep::{Priority, ReportType};
use moo3_sim::reports::{kind, Report, Value};
use moo3_sim::senate::BillId;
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
    /// The links in the text.
    pub links: Vec<Span>,
    /// A line of the port's own, which the original does not tell: it does
    /// not bring the SitRep up ([`opens`]).
    pub own: bool,
    /// No filter hides it: an event in a game of the original's ([`passes`]).
    pub always: bool,
}

/// A link of a report: the name in the text that shows it, and where a
/// click on it leads (`0x456740`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// The bytes of [`Item::text`] it shows as.
    pub at: std::ops::Range<usize>,
    /// Where it leads; none for one whose planet, star or bill a loaded
    /// save's report names is not found.
    pub to: Option<Link>,
}

/// Where a link leads, by the tag the original writes into the text
/// (`<H>#<Kind>id#Name<H>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// `<Planet>`, `<DEA>`, `<MiltBQ>`, `<PlntBQ>` and `<FLUBot>`
    /// (`0x587170`): the planet's screen for the player's own, the star
    /// system screen with it picked for another's.
    Planet {
        star: usize,
        orbit: u8,
        shows: Shows,
    },
    /// `<System>` (`0x587620`): the star, picked on the map, or its system
    /// screen with Shift down (`0x6e4b80`).
    System(usize),
    /// `<Research>` (`0x587410`): the technology matrix at it, or the
    /// Victory screen's Antaran X's for one of those.
    Research(String),
    /// `<Diplomacy>` (`0x5874a0`): the foreign office's DIPLOMACY tab.
    Diplomacy,
    /// `<OrionSenate>` (`0x587760`): its ORION SENATE tab.
    Senate,
    /// `<SenateBill>` (`0x587560`): that tab with the bill open.
    Bill {
        id: BillId,
        target: Option<EmpireId>,
    },
    /// `<Leaders>` (`0x587500`): the Personnel screen's LEADERS tab.
    Leaders,
    /// `<Spies>` (`0x5876b0`): its ESPIONAGE tab.
    Spy(SpyLink),
}

/// The number in a link to a spy: its place in the office (`+0x0`), which
/// LIST OF SPIES takes for the number of a line, but not in 1.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpyLink {
    /// The number itself.
    Line(usize),
    /// That of the spy with this row of `OperativeNames`.
    Named(i64),
}

/// What a link to the player's own planet opens on its screen (`0x90fb78`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// `<Planet>`: the screen alone.
    Planet,
    /// `<DEA>` (0): PLANETARY INFRASTRUCTURE.
    Infrastructure,
    /// `<MiltBQ>` (1) and `<PlntBQ>` (2): the military and the planetary
    /// queue.
    Queue(u8),
}

impl Item {
    /// The text with its links marked for [`crate::screen`] to underline.
    pub fn marked(&self) -> String {
        let mut out = String::with_capacity(self.text.len());
        let mut at = 0;
        for l in &self.links {
            out.push_str(&self.text[at..l.at.start]);
            out.push_str(&crate::screen::linked(&self.text[l.at.clone()]));
            at = l.at.end;
        }
        out.push_str(&self.text[at..]);
        out
    }
}

/// A text being put together, with its links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Written {
    text: String,
    links: Vec<Span>,
}

impl Written {
    fn plain(text: String) -> Self {
        Self {
            text,
            links: Vec::new(),
        }
    }

    fn link(name: &str, to: Option<Link>) -> Self {
        let text = name.trim_end().to_owned();
        let at = 0..text.len();
        Self {
            links: vec![Span { at, to }],
            text,
        }
    }

    fn push(&mut self, other: Written) {
        let by = self.text.len();
        self.text.push_str(&other.text);
        self.links.extend(other.links.into_iter().map(|l| Span {
            at: l.at.start + by..l.at.end + by,
            to: l.to,
        }));
    }

    /// Without the blanks at its end.
    fn trimmed(mut self) -> Self {
        let end = self.text.trim_end().len();
        self.text.truncate(end);
        self.links.retain(|l| l.at.end <= end);
        self
    }
}

/// The original's own marks in a text (`<H>#<Kind>id#Name<H>`) read:
/// each shows its name, and `to` says where it leads.
fn read_links(text: &str, to: &dyn Fn(&str, &str, &str) -> Option<Link>) -> Written {
    let mut out = Written::default();
    let mut rest = text;
    while let Some(i) = rest.find("<H>") {
        out.text.push_str(&rest[..i]);
        let after = &rest[i + 3..];
        let Some(end) = after.find("<H>") else {
            rest = after;
            break;
        };
        let link = &after[..end];
        let (front, name) = link.rsplit_once('#').unwrap_or(("", link));
        let front = front.trim_start_matches('#');
        let (kind, id) = front
            .strip_prefix('<')
            .and_then(|f| f.split_once('>'))
            .unwrap_or(("", ""));
        out.push(Written::link(name, to(kind, id, name.trim())));
        rest = &after[end + 3..];
    }
    out.text.push_str(rest);
    out
}

/// Where a link of the original's own leads. A saved one names its object
/// by the original's number, which the port does not keep: planets,
/// stars and bills are found by the name it shows.
fn leads(state: &GameState, names: &Names, kind: &str, id: &str, name: &str) -> Option<Link> {
    let planet = |shows| {
        let systems = state.galaxy.systems.iter().enumerate();
        systems
            .filter_map(|(star, s)| Some((star, s.as_ref()?)))
            .flat_map(|(star, s)| (0..s.planets.len()).map(move |i| (star, i, s)))
            .find(|&(star, i, _)| planet_name(state, star, i).trim() == name)
            .map(|(star, i, s)| Link::Planet {
                star,
                orbit: s.planets[i].orbit,
                shows,
            })
    };
    match kind {
        "Planet" | "FLUBot" => planet(Shows::Planet),
        "DEA" => planet(Shows::Infrastructure),
        "MiltBQ" => planet(Shows::Queue(0)),
        "PlntBQ" => planet(Shows::Queue(1)),
        "System" => {
            let at = state.galaxy.names.iter().position(|n| n.trim() == name);
            at.map(Link::System)
        }
        "Research" => Some(Link::Research(id.trim().to_owned())),
        "Diplomacy" => Some(Link::Diplomacy),
        "OrionSenate" => Some(Link::Senate),
        "SenateBill" => {
            let found = state.senate.bills.iter().find(|b| {
                crate::main_screen::bill_title(state, &names.strings, b.id, b.target).trim() == name
            })?;
            Some(Link::Bill {
                id: found.id,
                target: found.target,
            })
        }
        "Leaders" => Some(Link::Leaders),
        "Spies" => Some(Link::Spy(SpyLink::Line(id.trim().parse().ok()?))),
        _ => None,
    }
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
/// its group's box must both be checked. The original never filters events, as
/// `0x5880b0` takes the event list without asking (original bug 89). In version
/// 1.3 one goes by its group's box too; as no box is its colour's, any of the
/// three colours' lets it through.
pub fn passes(item: &Item, filters: u16) -> bool {
    if item.always {
        return true;
    }
    let colour = match item.severity {
        Severity::Event => 0x1 | 0x2 | 0x10,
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

/// Whether the turn's reports bring the SitRep up by themselves
/// (`0x450220`): it counts those that pass the filters (`0x5880b0`) and
/// stays on the map when there are none.
pub fn opens(items: &[Item], filters: u16) -> bool {
    items.iter().any(|i| !i.own && passes(i, filters))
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

/// The listed reports' heights with the gap under each but the last
/// (`0x457190`): the list ends at its last report.
pub fn stacked(mut heights: Vec<f32>) -> Vec<f32> {
    let gaps = heights.len().saturating_sub(1);
    for h in &mut heights[..gaps] {
        *h += ITEM_GAP;
    }
    heights
}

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
        .chain(ground_kinds(strings))
        .collect();
    names.strings = strings.clone();
}

/// How a ground battle ended, which the report table has no rows for: the
/// program files the line itself (`0x5978a0`), as an event with the infantry's
/// picture. Its texts have string ids, but the game's own text file names
/// most of them otherwise (`GCSRAttb` for `GSSRAttb`), so the program's
/// words show.
fn ground_kinds(strings: &moo3_data::Strings) -> impl Iterator<Item = (String, Kind)> {
    let word = |(id, plain): (&str, &str)| {
        let found = strings.get(id).filter(|s| !s.is_empty());
        found.unwrap_or(plain).trim().to_owned()
    };
    let attack = word((
        "GSSRAttb",
        "Your forces have fought a battle against the %empire% empire on \
         <H>#<Planet>%SystemName%:%Orbit%,%MoonNum%#%planet%<H>. %result%",
    ));
    let defence = word((
        "GSSRDefb",
        "Your forces have fought a battle on \
         <H>#<Planet>%SystemName%:%Orbit%,%MoonNum%#%planet%<H> against the \
         invading forces of the %empire% empire. %result%",
    ));
    let gain = word(("GSSRGain", "You have gained %number% regions."));
    let loss = word(("GSSRLoss", "You have lost %number% regions."));
    let results = [
        (
            kind::GROUND_ATTACK_WON,
            word(("GSSRAttw", "You have conquered the planet.")),
        ),
        (
            kind::GROUND_ATTACK_LOST,
            word(("GSSRAttl", "Your invasion has failed.")),
        ),
        (
            kind::GROUND_ATTACK_HELD,
            word(("GSSRAtts", "Your invasion gained no ground.")),
        ),
        (kind::GROUND_ATTACK_GAIN, gain.clone()),
        (kind::GROUND_ATTACK_LOSS, loss.clone()),
        (
            kind::GROUND_DEFENCE_WON,
            word(("GSSRDefw", "You have forced the enemy off the planet.")),
        ),
        (
            kind::GROUND_DEFENCE_LOST,
            word(("GSSRDefl", "You have lost the planet.")),
        ),
        (
            kind::GROUND_DEFENCE_HELD,
            word(("GSSRDefs", "Your defense held the enemy to no gains.")),
        ),
        (kind::GROUND_DEFENCE_GAIN, gain),
        (kind::GROUND_DEFENCE_LOSS, loss),
    ];
    results
        .into_iter()
        .enumerate()
        .map(move |(i, (k, result))| {
            let text = if i < 5 { &attack } else { &defence };
            // The planet's value is a link of its own.
            let mut text = text.replace("%result%", &result);
            while let Some(from) = text.find("<H>") {
                let Some(to) = text[from + 3..].find("<H>") else {
                    break;
                };
                text.replace_range(from..from + to + 6, "%value2%");
            }
            let text = text
                .replace("%planet%", "%value2%")
                .replace("%empire%", "%value1%")
                .replace("%number%", "%value3%");
            let kind = Kind {
                priority: Some(Priority::Event),
                class: 0,
                icon: "Infantry".into(),
                texts: vec![text],
            };
            (k.to_owned(), kind)
        })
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
        // A building goes by its tag, cut to eight letters.
        Value::Tech(id) => names.tech_name(id),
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
        Value::Spy(n) => crate::personnel::operative_name(state, *n),
        Value::Text(name) | Value::Leader(name) => name.clone(),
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

/// The report of a spy that finished training.
const SPY_BUILT: &str = "SpyBuilt";

/// A value as the original writes it into a report of `kind`: its name, a
/// link where the original makes one. Planets are always links, to the
/// queue for what was built (`0x665980`); an empire is in the reports the
/// diplomacy and the spies' victims get, and the president's title
/// (`0x5c24a0`) leads to the senate.
fn value_written(state: &GameState, names: &Names, kind: &str, v: &Value) -> Written {
    let to = match v {
        Value::Planet { star, orbit } => Some(Link::Planet {
            star: star.0 as usize,
            orbit: *orbit,
            shows: match kind {
                kind::CONSTRUCTION_COMPLETE => Shows::Infrastructure,
                kind::MILT_CONSTRUCTION_COMPLETE => Shows::Queue(0),
                _ => Shows::Planet,
            },
        }),
        Value::Star(star) => Some(Link::System(star.0 as usize)),
        // What a queue built is a plain name.
        Value::Tech(id)
            if kind != kind::CONSTRUCTION_COMPLETE && kind != kind::MILT_CONSTRUCTION_COMPLETE =>
        {
            Some(Link::Research(names.tech_id(id).to_owned()))
        }
        Value::Empire(_) if links_empires(kind) => Some(Link::Diplomacy),
        // One that failed or passed is a plain name.
        Value::Bill { id, target } if matches!(kind, kind::BILL_PROPOSED | kind::BILL_SECONDED) => {
            Some(Link::Bill {
                id: *id,
                target: *target,
            })
        }
        // One who died or was struck down is a plain name (`0x67efd0`).
        Value::Leader(_) if kind == kind::ENTOURAGE_LEADER => Some(Link::Leaders),
        // The report of a new spy is written before the spy has its place
        // (`0x68a050`), so its link always says 0, but in 1.3 names the spy.
        Value::Spy(_) if kind == SPY_BUILT && state.edition.is_original() => {
            Some(Link::Spy(SpyLink::Line(0)))
        }
        Value::Spy(n) => Some(Link::Spy(SpyLink::Named(*n))),
        _ if kind == kind::SENATE_ELECTION_STARTS => Some(Link::Senate),
        _ => None,
    };
    let text = value_text(state, names, v);
    match to {
        Some(to) => Written::link(&text, Some(to)),
        None => Written::plain(text),
    }
}

/// Whether a report of `kind` names an empire as a link (`0x5874a0`'s
/// callers): a war that lapses (`0x5b2420`), a side's turn (`0x5b3a20`),
/// contact made (`0x5bd720`) and a spy's victim (`0x68dae0`).
fn links_empires(kind: &str) -> bool {
    matches!(
        kind,
        kind::WAR_LAPSE
            | kind::ENFORCED_PEACE_EXPIRING
            | kind::ENFORCED_PEACE_EXPIRED
            | kind::BROKEN_TRADE_AGREEMENT
            | kind::BROKEN_TREATY
            | kind::DECLARED_WAR
            | kind::DECLINED_OFFER
            | kind::COUNTER_OFFER
            | kind::ACCEPTED_OFFER
            | kind::FIRST_CONTACT
            | kind::REESTABLISH_CONTACT
    ) || (kind.starts_with("Spy") && kind.ends_with('E'))
}

fn empire_name(state: &GameState, e: EmpireId) -> String {
    state
        .empires
        .iter()
        .find(|x| x.id == e)
        .map_or_else(|| format!("Empire {}", e.0), |x| x.name.clone())
}

/// Put each value in for its key (`%Value1%` and the like) wherever it
/// comes, in any case, as the original's statement generator does.
fn fill(text: Written, values: &[(&str, Written)]) -> Written {
    let lower = text.text.to_ascii_lowercase();
    let mut out = Written::default();
    let mut links = text.links.into_iter().peekable();
    let mut at = 0;
    while at < lower.len() {
        // A link of the text's own, whole.
        if let Some(l) = links.next_if(|l| l.at.start <= at) {
            let name = Written::plain(text.text[l.at.clone()].to_owned());
            let name = fill(name, values).text;
            out.push(Written::link(&name, l.to));
            at = l.at.end.max(at + 1);
            continue;
        }
        let end = links.peek().map_or(lower.len(), |l| l.at.start);
        let here = &lower[at..end];
        let next = values
            .iter()
            .filter_map(|(key, v)| Some((here.find(key)?, key.len(), v)))
            .min_by_key(|n| n.0);
        match next {
            Some((i, long, v)) => {
                out.text.push_str(&text.text[at..at + i]);
                out.push(v.clone());
                at += i + long;
            }
            None => {
                out.text.push_str(&text.text[at..end]);
                at = end;
            }
        }
    }
    out
}

/// A report written out. The original picks one of its texts with C
/// `rand()`; here `pick` chooses ([`drawn_pick`]), so a report reads the
/// same each time the screen is drawn. A kind with no row or no text shows its name.
pub fn write(state: &GameState, names: &Names, report: &Report, pick: usize) -> Item {
    let kind = row(state, names, report);
    let kind = kind.as_deref();
    let severity = severity(kind.and_then(|k| k.priority));
    let always = unfiltered(state, severity);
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
            links: Vec::new(),
            own: false,
            always,
        };
    };
    let value = |v: &Option<Value>| {
        v.as_ref().map_or_else(Written::default, |v| {
            value_written(state, names, &report.kind, v)
        })
    };
    let race =
        |e: Option<EmpireId>| Written::plain(e.map_or_else(String::new, |e| empire_name(state, e)));
    let text = read_links(text, &|kind, id, name| leads(state, names, kind, id, name));
    let written = fill(
        text.trimmed(),
        &[
            ("%value1%", value(&report.value1)),
            ("%value2%", value(&report.value2)),
            ("%value3%", value(&report.value3)),
            ("%subject%", value(&report.subject)),
            ("%race1%", race(report.race1)),
            ("%race2%", race(report.race2)),
        ],
    );
    Item {
        severity,
        text: written.text,
        class,
        icon,
        links: written.links,
        own: false,
        always,
    }
}

/// How a report is shown: its row of the table or, where that has none or no
/// text and the game is one of version 1.3, words of our own
/// ([`crate::missing_words`]) with the looks of a row like it.
fn row<'a>(state: &GameState, names: &'a Names, report: &Report) -> Option<Cow<'a, Kind>> {
    let found = names.reports.get(&report.kind);
    if state.edition.is_original() || found.is_some_and(|k| !k.texts.is_empty()) {
        return found.map(Cow::Borrowed);
    }
    let Some(ours) = crate::missing_words::report(report) else {
        return found.map(Cow::Borrowed);
    };
    let like = found.or_else(|| names.reports.get(ours.like));
    Some(Cow::Owned(Kind {
        texts: vec![ours.text.to_owned()],
        ..like.cloned().unwrap_or_default()
    }))
}

/// Whether the SitRep lists a report. A kind with no row in the report table is
/// never shown in the original: a senate proposal passed, for one.
fn known(state: &GameState, names: &Names, report: &Report) -> bool {
    names.reports.is_empty() || row(state, names, report).is_some()
}

/// Whether no filter hides a report of this colour ([`Item::always`]).
fn unfiltered(state: &GameState, severity: Severity) -> bool {
    severity == Severity::Event && state.edition.is_original()
}

fn star_name(state: &GameState, star: moo3_core::StarId) -> String {
    state
        .galaxy
        .names
        .get(star.0 as usize)
        .cloned()
        .unwrap_or_else(|| format!("Star {}", star.0))
}

/// Add `kind`'s line to the list, unless one of the same kind and priority
/// already reads the same (`0x5879a0`): three colony ships that land on one
/// planet tell it once. `kinds` holds the kind of each line in `out`.
fn file<'a>(out: &mut Vec<Item>, kinds: &mut Vec<&'a str>, kind: &'a str, item: Item) {
    let same =
        |(k, i): (&&str, &Item)| *k == kind && i.severity == item.severity && i.text == item.text;
    if !kinds.iter().zip(out.iter()).any(same) {
        kinds.push(kind);
        out.push(item);
    }
}

/// Which of its row's texts a report just told shows: by chance, each as
/// often as the others, as the original's `rand() % 3` (`0x5cc4c0`). It is
/// drawn from the game's seed, the turn, how many numbers that turn drew
/// (`draws`) and the report's place, so the line stays the same when the
/// list is made again, after a load too. The turn's own dice are not touched.
fn drawn_pick(seed: u64, turn: u32, draws: u64, place: usize) -> usize {
    /// Sets these apart from the sim's streams, which have small numbers here.
    const WORDING: u64 = u64::from_be_bytes(*b"SITREP  ");
    let key = [u64::from(turn), WORDING, draws, place as u64];
    // A row has one to three texts; 6 leaves each as likely for all of them.
    GameRng::stream(seed, &key).aside(0, 6) as usize
}

/// Which of a row's `texts` a saved report was drawn with: a column of the
/// `ReportType` row, whose texts start at the fifth. `None` for one not
/// drawn yet (`0xff`) or past the row's end, which `0x5cc4c0` draws anew.
fn saved_pick(column: u8, texts: usize) -> Option<usize> {
    let pick = usize::from(column).checked_sub(4)?;
    (pick < texts).then_some(pick)
}

/// The reports an original save kept for its player (`SITREPSV`), as the
/// original shows them when the save is loaded: `0x588430` posts each
/// again through `0x587b30` with its saved values. Its four texts are the
/// args block's strings at `+0x10`, `+0x28`, `+0x40` and `+0x58`, that is
/// `%subject%`, `%Value1%`, `%Value2%` and `%Value3%`, with their links as
/// marked there. The last byte is the text it was drawn with
/// ([`saved_pick`]), so a line reads as it did. What `player` was told as the game
/// opened its turn (a warning of bankruptcy) follows, once if the save has
/// it already. Listed red, events, yellow, then green.
pub fn from_save(
    state: &GameState,
    names: &Names,
    items: &[moo3_data::gam::small::SitRepItem],
    player: EmpireId,
) -> Vec<Item> {
    let read = |text: &str| {
        let to = |kind: &str, id: &str, name: &str| leads(state, names, kind, id, name);
        read_links(text, &to).trimmed()
    };
    let (mut out, mut kinds) = (Vec::new(), Vec::new());
    for (i, saved) in items.iter().enumerate() {
        let kind = names.reports.get(saved.kind.trim());
        let severity = severity(kind.and_then(|k| k.priority));
        let class = kind.map_or(0, |k| k.class);
        let icon = kind.map(|k| k.icon.clone()).unwrap_or_default();
        let written = match kind.filter(|k| !k.texts.is_empty()) {
            Some(k) => {
                let pick = saved_pick(saved.field_last, k.texts.len())
                    .unwrap_or(drawn_pick(state.seed, state.turn, state.draws, i) % k.texts.len());
                let keys = ["%subject%", "%value1%", "%value2%", "%value3%"];
                let mut values: Vec<_> = keys
                    .into_iter()
                    .zip(saved.texts.iter().map(|t| read(t)))
                    .collect();
                values.push(("%race1%", Written::default()));
                values.push(("%race2%", Written::default()));
                fill(read(&k.texts[pick]), &values)
            }
            None => Written::plain(saved.kind.clone()),
        };
        let item = Item {
            severity,
            text: written.text,
            class,
            icon,
            links: written.links,
            own: false,
            always: unfiltered(state, severity),
        };
        file(&mut out, &mut kinds, saved.kind.trim(), item);
    }
    for (i, r) in state.reports.iter().enumerate() {
        if r.empire == player && known(state, names, r) {
            // After the saved lines, so that none shares a draw with them.
            let place = items.len() + i;
            let pick = drawn_pick(state.seed, state.turn, state.draws, place);
            file(&mut out, &mut kinds, &r.kind, write(state, names, r, pick));
        }
    }
    out.sort_by_key(|i| i.severity);
    out
}

/// What the turn `report` ran told `player`: the sim's reports, then two
/// kinds of line of the port's own, refused orders and a treasury in debt
/// (`after` is the state the turn left). These have no `ReportType` row
/// in the original, which tells neither. Red
/// first, then events, yellow and green.
pub fn changes(
    after: &GameState,
    report: &TurnReport,
    player: EmpireId,
    names: &Names,
) -> Vec<Item> {
    let (mut out, mut kinds) = (Vec::new(), Vec::new());
    for (i, r) in report.reports.iter().enumerate() {
        if r.empire != player {
            continue;
        }
        if !known(after, names, r) {
            continue;
        }
        let pick = drawn_pick(after.seed, report.turn, report.hash.draws, i);
        file(&mut out, &mut kinds, &r.kind, write(after, names, r, pick));
    }
    let mut add = |severity, text: String| {
        out.push(Item {
            severity,
            text,
            class: 0,
            icon: String::new(),
            links: Vec::new(),
            own: true,
            always: false,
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
    // A field's new level is the sim's `TechTheoreticalComplete` report
    // (SITRF008), so it is not told twice here.
    if let Some(f) = after.empires.get(player.0 as usize) {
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
            ruins: Vec::new(),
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
                look: None,
                terraformed: None,
                destroyed: false,
                regions: Vec::new(),
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            moon_slots: Vec::new(),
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
    fn planets_won_and_lost_have_no_line_of_their_own() {
        let me = EmpireId(1);
        let setup = moo3_sim::EmpireSetup {
            name: "E".into(),
            controller: moo3_sim::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let mut before = GameState::with_empires(3, &GalaxyConfig::default(), &[setup]);
        before.galaxy.systems = vec![Some(StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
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
        })]
        .into();
        before.galaxy.names = vec!["Alpha".into()];
        let mut after = before.clone();
        let report = after.advance(&[]);
        if let Some(Some(s)) = after.galaxy.systems.get_mut(0) {
            s.planets[0].owner = Some(me);
            s.planets[1].owner = None;
        }
        after.empires[1].treasury = -40;
        let mut report = report;
        report.reports = vec![Report::new(me, kind::CONSTRUCTION_COMPLETE)];
        let items = changes(&after, &report, me, &Names::default());
        // The original tells of neither planet.
        let own = items.iter().filter(|i| i.own);
        let own: Vec<_> = own.map(|i| i.text.as_str()).collect();
        assert_eq!(own, ["The treasury is in debt: -40 AU"]);
        assert_eq!(items.len(), 2, "{items:?}");
        assert!(items.windows(2).all(|w| w[0].severity <= w[1].severity));
        assert_eq!(table(&[]).rows.len(), 1);
    }

    #[test]
    fn filters_hide_by_colour_and_group() {
        let item = |severity, class| Item {
            severity,
            text: String::new(),
            class,
            icon: String::new(),
            links: Vec::new(),
            own: false,
            always: false,
        };
        let migrate = item(Severity::Yellow, class_of("Migrate"));
        assert!(passes(&migrate, ALL_FILTERS));
        assert!(!passes(&migrate, ALL_FILTERS & !0x100));
        assert!(!passes(&migrate, ALL_FILTERS & !0x2));
        let red = item(Severity::Red, 0);
        assert!(!passes(&red, ALL_FILTERS & !0x10));
        // Never an event of the original's. In 1.3 it goes by its group's
        // box and by any colour's.
        let mut event = item(Severity::Event, 6);
        event.always = true;
        assert!(passes(&event, 0));
        event.always = false;
        assert!(passes(&event, ALL_FILTERS) && !passes(&event, 0));
        assert!(!passes(&event, ALL_FILTERS & !0x100));
        for colour in [0x1, 0x2, 0x10] {
            assert!(passes(&event, 0x100 | colour));
            assert!(passes(&item(Severity::Event, 0), colour));
        }
        assert!(!passes(&event, 0x100));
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
            old_claims: Vec::new(),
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
        })]
        .into();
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
        let list = changes(&state, &turn, me, &names);
        assert_eq!(list.len(), 1, "{list:?}");
        assert_ne!(list[0].text, "Unknown");
    }

    /// Three colony ships landing on one planet make one line (QA 134): a
    /// report is not listed again while one of its name reads the same. Those
    /// that read otherwise stay, and so does another kind's.
    #[test]
    fn the_same_report_is_listed_once() {
        let me = EmpireId(1);
        let state = GameState::new(3, &GalaxyConfig::default());
        let mut names = Names::default();
        for kind in ["Landed", "Other"] {
            names.reports.insert(
                kind.into(),
                Kind {
                    priority: Some(Priority::Green),
                    texts: vec!["Landed at %value1%.".into()],
                    ..Kind::default()
                },
            );
        }
        let told = |kind: &str, n| Report::new(me, kind).value1(Value::Number(n));
        let mut turn = state.clone().advance_turn();
        turn.reports = vec![
            told("Landed", 1),
            told("Landed", 1),
            told("Landed", 2),
            told("Other", 1),
            told("Landed", 1),
        ];
        let texts = |list: Vec<Item>| list.into_iter().map(|i| i.text).collect::<Vec<_>>();
        let want = ["Landed at 1.", "Landed at 2.", "Landed at 1."];
        assert_eq!(texts(changes(&state, &turn, me, &names)), want);
        // A loaded save's reports are posted again the same way.
        let saved = |kind: &str, n: &str| moo3_data::gam::small::SitRepItem {
            kind: kind.into(),
            field_08: 0,
            field_10: 0,
            texts: [String::new(), n.into(), String::new(), String::new()],
            field_last: 0,
        };
        let items = [
            saved("Landed", "1"),
            saved("Landed", "1"),
            saved("Landed", "2"),
            saved("Other", "1"),
        ];
        assert_eq!(texts(from_save(&state, &names, &items, me)), want);
        // What the turn it opens tells comes after, once if saved already.
        let mut state = state;
        let other = Report::new(EmpireId(2), "Other");
        state.reports = vec![told("Landed", 2), told("Landed", 3), other];
        let want = [
            "Landed at 1.",
            "Landed at 2.",
            "Landed at 1.",
            "Landed at 3.",
        ];
        assert_eq!(texts(from_save(&state, &names, &items, me)), want);
        assert_eq!(
            texts(from_save(&state, &names, &[], me)),
            ["Landed at 2.", "Landed at 3."]
        );
    }

    /// Both sides are told of a ground battle, however it ended.
    #[test]
    fn a_ground_battle_tells_both_sides() {
        let me = EmpireId(1);
        let state = GameState::new(3, &GalaxyConfig::default());
        let mut names = Names::default();
        load_names(&mut names, &[], &moo3_data::Strings::default());
        let line = |k: &str, n| {
            let r = Report::new(me, k)
                .value1(Value::Empire(EmpireId(2)))
                .value2(Value::Planet {
                    star: moo3_core::StarId(4),
                    orbit: 0,
                })
                .value3(Value::Number(n));
            write(&state, &names, &r, 0)
        };
        let won = line(kind::GROUND_ATTACK_WON, 99);
        let at = &won.links[0];
        let planet = &won.text[at.at.clone()];
        let front = "Your forces have fought a battle against the Empire 2 empire on";
        let want = format!("{front} {planet}. You have conquered the planet.");
        assert_eq!(won.text, want);
        assert_eq!(
            (won.severity, won.icon.as_str(), won.own),
            (Severity::Event, "Infantry", false)
        );
        assert!(matches!(at.to, Some(Link::Planet { star: 4, .. })));
        let lost = line(kind::GROUND_DEFENCE_LOSS, 2).text;
        let front = format!("Your forces have fought a battle on {planet} against the");
        let end = "invading forces of the Empire 2 empire. You have lost 2 regions.";
        assert_eq!(lost, format!("{front} {end}"));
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
        let list = changes(&state, &turn, me, &names);
        let saved = moo3_data::gam::small::SitRepItem {
            kind: kind::PENDING_MESSAGES.into(),
            field_08: 0,
            field_10: 0,
            texts: Default::default(),
            field_last: 6,
        };
        for list in [list, from_save(&state, &names, &[saved], me)] {
            assert_eq!(list.len(), 1, "{list:?}");
            assert_eq!(list[0].text, "Read the Letters soon.");
            let link = &list[0].links[0];
            assert_eq!(&list[0].text[link.at.clone()], "Letters");
            assert_eq!(link.to, Some(Link::Diplomacy));
            assert_eq!(list[0].links.len(), 1);
            assert_eq!(list[0].severity, Severity::Event);
        }
    }

    /// QA's save of turn 205 has 6 for its new spy, and the original shows
    /// the third text.
    #[test]
    fn a_saved_report_keeps_its_wording() {
        let mut names = Names::default();
        let kind = Kind {
            texts: ["One %value1%", "Two %value1%", "Three %value1%"]
                .map(String::from)
                .to_vec(),
            ..Kind::default()
        };
        names.reports.insert(SPY_BUILT.into(), kind);
        let mut state = GameState::new(3, &GalaxyConfig::default());
        for turn in 0..3 {
            state.turn = turn;
            for (column, want) in [(4, "One"), (5, "Two"), (6, "Three")] {
                let item = moo3_data::gam::small::SitRepItem {
                    kind: SPY_BUILT.into(),
                    field_08: 0,
                    field_10: 0,
                    texts: ["", "Porous", "", ""].map(String::from),
                    field_last: column,
                };
                let got = from_save(&state, &names, &[item], EmpireId(1));
                assert_eq!(got[0].text, format!("{want} Porous"));
            }
        }
        // Not drawn yet, or past the row's texts.
        for column in [0xff, 7, 3] {
            assert_eq!(saved_pick(column, 3), None);
        }
    }

    /// The same news at the same place of the same turn's list: each of the
    /// three texts comes as often, as in the original's saves (an accepted
    /// offer 112, 111 and 133 times), and a list made again reads the same.
    #[test]
    fn which_of_three_texts_a_report_shows_is_chance() {
        let mut names = Names::default();
        let kind = Kind {
            texts: ["One", "Two", "Three"].map(String::from).to_vec(),
            ..Kind::default()
        };
        for k in [kind::ACCEPTED_OFFER, kind::DECLINED_OFFER] {
            names.reports.insert(k.into(), kind.clone());
        }
        let me = EmpireId(1);
        let mut state = GameState::new(3, &GalaxyConfig::default());
        let mut turn = state.clone().advance_turn();
        turn.turn = 100;
        turn.reports = vec![
            Report::new(me, kind::ACCEPTED_OFFER),
            Report::new(me, kind::DECLINED_OFFER),
        ];
        let mut seen = std::collections::BTreeMap::<String, u32>::new();
        let mut alike = 0;
        for seed in 0..900 {
            state.seed = seed;
            let before = moo3_core::rng::draws();
            let told = changes(&state, &turn, me, &names);
            assert_eq!(moo3_core::rng::draws(), before, "no dice of the turn's");
            assert_eq!(told[..2], changes(&state, &turn, me, &names)[..2]);
            *seen.entry(told[0].text.clone()).or_default() += 1;
            alike += u32::from(told[0].text == told[1].text);
        }
        assert_eq!(seen.len(), 3);
        for n in seen.values().chain([&alike]) {
            assert!((240..=360).contains(n), "{seen:?}, {alike} alike");
        }
        // Another number of dice in the turn may give another text.
        state.seed = 1;
        let told: std::collections::BTreeSet<_> = (0..40)
            .map(|draws| {
                turn.hash.draws = draws;
                changes(&state, &turn, me, &names)[0].text.clone()
            })
            .collect();
        assert_eq!(told.len(), 3);
    }

    #[test]
    fn a_saved_report_shows_its_links_names() {
        let shown = |text: &str| {
            let read = read_links(text, &|kind, id, name| {
                assert_eq!(id.is_empty(), kind == "Leaders");
                (name != "Lost").then_some(Link::Leaders)
            });
            let w = read.trimmed();
            let at: Vec<_> = w.links.iter().map(|l| (l.at.start, l.at.end)).collect();
            (w.text, at)
        };
        let urna = shown("<H>#<DEA>7013120+8589934600#Urna III<H>");
        assert_eq!(urna, ("Urna III".into(), vec![(0, 8)]));
        let left = shown("<H>#<Leaders>#MH-261 <H> left");
        assert_eq!(left, ("MH-261 left".into(), vec![(0, 6)]));
        assert_eq!(shown("HUMAN "), ("HUMAN".into(), vec![]));
        let state = GameState::new(3, &GalaxyConfig::default());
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
            &state,
            &names,
            &[
                item("Built", "<H>#<DEA>1+2#Urna III<H>", "Space Port"),
                item("Stolen", "<H>#<Research>Netizens#Netizenship<H>", "HUMAN "),
                item("NoRow", "", ""),
            ],
            EmpireId(1),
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
        // The links stand where their names do; a planet the game does not
        // have leads nowhere.
        let tech = Some(Link::Research("Netizens".into()));
        assert_eq!(
            got[0].links,
            [Span {
                at: 12..23,
                to: tech
            }]
        );
        let planet = &got[1].links[0];
        assert_eq!(
            (&got[1].text[planet.at.clone()], &planet.to),
            ("Urna III", &None)
        );
    }

    /// Turn 204 of the original's KLACKON game: a red report and three
    /// events in a box 402 high. The third event is cut at its foot, and at
    /// the end the last report ends with the box.
    #[test]
    fn the_list_is_cut_at_its_box_and_stops_at_its_last_report() {
        use crate::scroll_bar::{showing, Bar, Fit};
        let rows = stacked(vec![77.0, 112.0, 112.0, 112.0]);
        assert_eq!(rows, [82.0, 117.0, 117.0, 112.0]);
        assert!(stacked(Vec::new()).is_empty());
        let fit = Fit::new(402.0, rows.iter().sum());
        assert!(!fit.fits());
        let top = showing(&rows, Bar::default().above(fit), fit.room);
        assert_eq!(top, [(0, 0.0), (1, 82.0), (2, 199.0), (3, 316.0)]);
        let end = Bar::default().step(1000, fit).above(fit);
        let last = showing(&rows, end, fit.room).pop().unwrap();
        assert_eq!((last.0, last.1 + 112.0), (3, fit.room));
    }

    /// Each value is a link where the original makes one, and leads where
    /// its link does.
    #[test]
    fn values_are_links_where_the_original_makes_them() {
        let state = GameState::new(3, &GalaxyConfig::default());
        let mut names = Names::default();
        let kinds = [
            kind::CONSTRUCTION_COMPLETE,
            kind::MILT_CONSTRUCTION_COMPLETE,
            kind::NEW_COLONY,
            kind::ENTOURAGE_LEADER,
            kind::LEADER_DIED,
            "LeaderKilledT",
            kind::FIRST_CONTACT,
            kind::LOSE_CONTACT,
            kind::THEY_BOMBARDED,
            kind::TECH_COMPLETE,
            kind::EXP_ENTIRE_SYSTEM,
            kind::SENATE_ELECTION_STARTS,
            kind::BILL_PROPOSED,
            kind::BILL_SECONDED,
            kind::BILL_FAIL,
            "LW01SSIT",
            "SpyDeadKilledCapturedE",
            "SpyDeadKilledCaptured",
            SPY_BUILT,
        ];
        for k in kinds {
            let kind = Kind {
                texts: vec!["A %Value1%, b %Value2%.".into()],
                ..Kind::default()
            };
            names.reports.insert(k.into(), kind);
        }
        let planet = Value::Planet {
            star: moo3_core::StarId(2),
            orbit: 4,
        };
        let to_planet = |shows| {
            Some(Link::Planet {
                star: 2,
                orbit: 4,
                shows,
            })
        };
        let tech = Value::Tech("Netizens".into());
        let leader = Value::Leader("Hxee' Tchidala".into());
        let them = Value::Empire(EmpireId(2));
        let leads = |k: &str, a: &Value, b: Option<&Value>| -> Vec<Option<Link>> {
            let mut r = Report::new(EmpireId(1), k).value1(a.clone());
            r.value2 = b.cloned();
            let item = write(&state, &names, &r, 0);
            for l in &item.links {
                let name = &item.text[l.at.clone()];
                assert!(!name.is_empty() && !name.contains([',', '%']), "{name}");
            }
            item.links.into_iter().map(|l| l.to).collect()
        };
        let built = leads(kind::CONSTRUCTION_COMPLETE, &planet, Some(&tech));
        assert_eq!(built, [to_planet(Shows::Infrastructure)]);
        let built = leads(kind::MILT_CONSTRUCTION_COMPLETE, &planet, Some(&tech));
        assert_eq!(built, [to_planet(Shows::Queue(0))]);
        let settled = leads(kind::NEW_COLONY, &planet, None);
        assert_eq!(settled, [to_planet(Shows::Planet)]);
        let hired = leads(kind::ENTOURAGE_LEADER, &leader, None);
        assert_eq!(hired, [Some(Link::Leaders)]);
        assert!(leads(kind::LEADER_DIED, &leader, None).is_empty());
        assert!(leads("LeaderKilledT", &leader, None).is_empty());
        assert_eq!(
            leads(kind::FIRST_CONTACT, &them, None),
            [Some(Link::Diplomacy)]
        );
        assert!(leads(kind::LOSE_CONTACT, &them, None).is_empty());
        let bombed = leads(kind::THEY_BOMBARDED, &them, Some(&planet));
        assert_eq!(bombed, [to_planet(Shows::Planet)]);
        let done = leads(kind::TECH_COMPLETE, &tech, None);
        assert_eq!(done, [Some(Link::Research("Netizens".into()))]);
        let star = Value::Star(moo3_core::StarId(3));
        assert_eq!(
            leads(kind::EXP_ENTIRE_SYSTEM, &star, None),
            [Some(Link::System(3))]
        );
        let title = Value::Text("President".into());
        let vote = leads(kind::SENATE_ELECTION_STARTS, &title, None);
        assert_eq!(vote, [Some(Link::Senate)]);
        let id = moo3_sim::senate::BillId::Law(0);
        let bill = Value::Bill { id, target: None };
        for k in [kind::BILL_PROPOSED, kind::BILL_SECONDED] {
            let to = Some(Link::Bill { id, target: None });
            assert_eq!(leads(k, &bill, None), [to], "{k}");
        }
        for k in [kind::BILL_FAIL, "LW01SSIT"] {
            assert!(leads(k, &bill, None).is_empty(), "{k}");
        }
        assert_eq!(
            leads("SpyDeadKilledCapturedE", &them, None),
            [Some(Link::Diplomacy)]
        );
        let spy = leads(SPY_BUILT, &Value::Spy(7), Some(&them));
        assert_eq!(spy, [Some(Link::Spy(SpyLink::Line(0)))]);
        let spy = leads("SpyDeadKilledCaptured", &Value::Spy(7), Some(&them));
        assert_eq!(spy[0], Some(Link::Spy(SpyLink::Named(7))));
        // The screen gets the names marked.
        let r = Report::new(EmpireId(1), kind::ENTOURAGE_LEADER).value1(leader);
        let item = write(&state, &names, &r, 0);
        assert_eq!(item.text, "A Hxee' Tchidala, b .");
        let marked = crate::screen::linked("Hxee' Tchidala");
        assert_eq!(item.marked(), format!("A {marked}, b ."));
    }

    /// The lines of the original's reports that the audit missed: the port
    /// writes each from its row, and a turn's pick reaches all three texts.
    #[test]
    fn the_audits_lines_are_written() {
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let types = moo3_data::rules::sitrep::load(&install.rules().unwrap()).unwrap();
        let strings = install.strings("English").unwrap();
        let mut names = Names::default();
        load_names(&mut names, &types, &strings);
        names.techs.insert("Netizens".into(), "Netizenship".into());
        let me = EmpireId(1);
        let mut state = GameState::new(3, &GalaxyConfig::default());
        state.galaxy.names = vec!["Alpha".into()];
        let at = || Value::Text("Alpha II".into());
        let report = |k: &str| Report::new(me, k);
        let lines = [
            (
                report(kind::LOST_PLANET_POP_DOWN).value1(at()),
                "Sir, we've lost the planet Alpha II due to the population falling too low.",
            ),
            (
                report(kind::LOST_PLANET_POP_DOWN).value1(at()),
                "The population on planet Alpha II has been dropping steady.",
            ),
            (
                report(kind::SB_DEFEND_LOST).value1(at()),
                "Sir! Our forces on Alpha II have suffered a terrible defeat defending the planet.",
            ),
            (
                report(kind::SB_DEFEND_LOST).value1(at()),
                "Sir! Our forces on Alpha II have been overwhelmed and have lost the battle.",
            ),
            (
                report(kind::SB_DEFEND_LOST).value1(at()),
                "The battle at Alpha II has been lost and our forces have been destroyed.",
            ),
            (
                report(kind::THEY_BOMBARDED)
                    .value1(Value::Text("Trghugu".into()))
                    .value2(at()),
                "Sir! The Trghugu empire has bombarded the planet Alpha II!",
            ),
            (
                report("StealTechT").value1(Value::Tech("Netizens".into())),
                "Spies have stolen the Netizenship technologies from us!",
            ),
            (
                report(kind::ENTOURAGE_LEADER).value1(Value::Leader("Hxee' Tchidala".into())),
                "Having heard tales of your Empire's success, Hxee' Tchidala has offered",
            ),
            (
                report(kind::LOSE_CONTACT).value1(Value::Text("QX-214-ZEID".into())),
                "QX-214-ZEID",
            ),
            (
                report(kind::PENDING_MESSAGES),
                "Sir, we've been contacted by other Empires. You can respond through the \
                 Diplomacy Screen.",
            ),
        ];
        let mut turn = state.clone().advance_turn();
        for (r, line) in lines {
            // The same report over many turns gives its three texts.
            let told: std::collections::BTreeSet<_> = (0..40)
                .map(|t| {
                    turn.turn = t;
                    turn.reports = vec![r.clone()];
                    changes(&state, &turn, me, &names)[0].text.clone()
                })
                .collect();
            assert!(told.iter().any(|t| t.contains(line)), "{line}: {told:?}");
            let differ = names.reports[&r.kind]
                .texts
                .iter()
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(told.len(), differ.len(), "{}", r.kind);
        }
        // A leader who died is named, with no link.
        let r = report(kind::LEADER_DIED).value1(Value::Leader("Hxee' Tchidala".into()));
        let item = write(&state, &names, &r, 0);
        assert_eq!(item.text, "Your leader Hxee' Tchidala has died.");
        assert_eq!((item.severity, item.links.len()), (Severity::Event, 0));
    }

    /// What the original's table has no row for (original bugs 22, 51 and 94)
    /// is told in version 1.3 alone, with the looks of a row like it.
    #[test]
    fn a_newer_game_words_what_the_table_lacks() {
        use moo3_sim::senate::kind as bill;
        let me = EmpireId(1);
        let mut state = GameState::new(3, &GalaxyConfig::default());
        let mut names = Names::default();
        let row = |priority, class, icon: &str, texts: &[&str]| Kind {
            priority: Some(priority),
            class,
            icon: icon.into(),
            texts: texts.iter().map(|t| (*t).to_owned()).collect(),
        };
        for (key, kind) in [
            (
                kind::COLONY_SHIP_LANDED,
                row(Priority::Green, 5, "Ship", &["A colony on %Value1%."]),
            ),
            ("LW01SSIT", row(Priority::Event, 0, "Law", &["A law."])),
            (kind::SOCIAL_MAINT_SCRAP, row(Priority::Red, 5, "Bin", &[])),
        ] {
            names.reports.insert(key.into(), kind);
        }
        let about = Value::Bill {
            id: BillId::Proposal(bill::SANCTIONS),
            target: None,
        };
        let told = [
            Report::new(me, kind::OUTPOST_SHIP_LANDED).value1(Value::Star(moo3_core::StarId(0))),
            Report::new(me, kind::BILL_NOT_SECONDED).value1(about.clone()),
            Report::new(me, "OSPESSRP").value1(about),
            Report::new(me, kind::SOCIAL_MAINT_SCRAP).value1(Value::Star(moo3_core::StarId(0))),
            // One nobody has words for stays out.
            Report::new(me, "Nonsense"),
        ];
        let star = value_text(&state, &names, &Value::Star(moo3_core::StarId(0)));
        let mut turn = state.clone().advance(&[]);
        turn.reports = told.to_vec();
        // The row without a text shows its bare name, as ever.
        let old = changes(&state, &turn, me, &names);
        let old: Vec<_> = old.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(old, [kind::SOCIAL_MAINT_SCRAP]);

        state.edition = moo3_sim::Edition::V1_3;
        let new = changes(&state, &turn, me, &names);
        let looks: Vec<_> = new.iter().map(|i| (i.severity, i.class)).collect();
        use Severity::{Event, Green, Red, Yellow};
        assert_eq!(looks, [(Red, 5), (Event, 0), (Yellow, 0), (Green, 5)]);
        assert_eq!(
            new[3].text,
            format!("Our outpost ship has landed. We now have an outpost on {star}.")
        );
        assert_eq!(
            (new[3].icon.as_str(), new[1].icon.as_str()),
            ("Ship", "Law")
        );
        assert!(new[1].text.contains("half in the Senate's trade"));
        assert!(new
            .iter()
            .all(|i| !i.text.contains('%') && !i.always && !i.own));
        // The bill is gone, so its name leads nowhere; the planet's does.
        let links: Vec<_> = new.iter().map(|i| i.links.len()).collect();
        assert_eq!(links, [1, 0, 0, 1]);
        // What the game's own table says stays.
        let ours =
            Report::new(me, kind::COLONY_SHIP_LANDED).value1(Value::Star(moo3_core::StarId(0)));
        assert_eq!(
            write(&state, &names, &ours, 0).text,
            format!("A colony on {star}.")
        );
        // All of it with every filter off is hidden now.
        assert!(!opens(&new, 0) && opens(&new, ALL_FILTERS));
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
        // none shows its bare name. Those of `NEWER` have none but the
        // scrapped buildings (original-bugs.md 22 and 51); version 1.3
        // gives them words, and takes the looks of rows that are there.
        let rows = |k: &str| names.reports.get(k).map(|k| k.texts.is_empty());
        for k in kind::NEWER {
            let want = (k == kind::SOCIAL_MAINT_SCRAP).then_some(false);
            assert_eq!(rows(k), want, "{k}");
            let r = Report::new(EmpireId(1), k);
            let like = crate::missing_words::report(&r).unwrap().like;
            assert_eq!(rows(like), Some(false), "{like}");
        }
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
