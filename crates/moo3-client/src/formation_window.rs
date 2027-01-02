//! The ground force screen (GROUND FORCES, ASSEMBLY): the player picks the
//! kind of force and which of the empire's waiting units go in it.
//!
//! The original's `ArmyScreen` opens from a planet's military panel, where
//! ACCEPT puts the force on the planet, and from CREATE GROUND TRANSPORT,
//! where it goes aboard ships (`0x4b4540`, `0x4b2df0`). The rules a force
//! must keep are [`ground::formation_rules`], and AUTO-BUILD is
//! [`ground::fill_formation`], which the computer's empires use too.

use crate::dropdown::{Dropdown, Item};
use crate::main_screen::{queued_units, ScreenContent};
use crate::planet_screen::unit_icon;
use crate::screen::{self, Area, View};
use crate::scroll_bar::{showing, Bar, Fit};
use crate::setup::{Key, TextField};
use crate::task_force_window::MAX_NAME;
use moo3_core::{EmpireId, StarId};
use moo3_data::rules::ground::{stat, GroundRules};
use moo3_data::Strings;
use moo3_sim::command::Army;
use moo3_sim::ground::{self, Formation, Trooper};
use moo3_sim::{Command, GameState};
use std::collections::BTreeMap;

pub const LAYOUT: &str = "armyBase";
/// Where its top-left corner goes.
pub const AT: [f32; 2] = [2.0, 22.0];

/// The button that opens it for a planet, and the layout it is in: the
/// military panel of the original's planet screen, which the port does
/// not have. The port puts it beside the planet's build list.
pub const OPEN_LAYOUT: &str = "Military_Info";
pub const OPEN: &str = "Go2GFrcR";
/// How far the button moves from its place in its own panel.
pub const OPEN_AT: [f32; 2] = [100.0, 70.0];

const ORDERS: &str = "dsnOrds";
const RESERVES: &str = "ReservsR";
const RULES: [&str; 5] = ["TFRules0", "TFRules1", "TFRules2", "TFRules3", "TFRules4"];

/// A list of units (`0x4b39f0`): the box it scrolls in, where its lines
/// start in it and how high its window is, how far across its scroll bar
/// is, and the bar's thumb.
struct List {
    rect: &'static str,
    at: [f32; 2],
    high: f32,
    /// How high its bar's track is.
    track: f32,
    bar: f32,
    thumb: &'static str,
    /// The most units it lists of one quality.
    most: usize,
}

impl List {
    fn fits(&self) -> (f32, f32) {
        (self.high, self.track)
    }
}

/// The lists of the force's units and of the units waiting.
const FORCE: usize = 0;
const WAITING: usize = 1;
const LISTS: [List; 2] = [
    List {
        rect: "FormsRct",
        at: [0.0, 0.0],
        high: 215.0,
        track: 186.0,
        bar: 226.0,
        thumb: "SH000000",
        most: usize::MAX,
    },
    List {
        rect: "shpAvail",
        at: [2.0, 2.0],
        high: 276.0,
        track: 249.0,
        bar: 203.0,
        thumb: "SclrHook",
        most: 19,
    },
];
/// A quality's heading and a unit's line: their layouts and heights.
const HEADING: (&str, f32) = ("availGrt", 49.0);
const UNIT: (&str, f32) = ("textUnit", 16.0);
const UNIT_SIZE: [f32; 2] = [201.0, 16.0];
/// What lights the picked unit's line.
pub const LIT: &str = "c4white_semi";

/// The box the force's name is typed in.
const NAME: &str = "tskFName";
const NAME_WORDS: &str = "editBox";

const ACCEPT: &str = "CnfrmRct";
const CANCEL: &str = "CncelRct";
const AUTO_BUILD: &str = "AutoBldR";
const ADD: &str = "AddShipR";
const REMOVE: &str = "ClrSUnit";
const CLEAR: &str = "ClrAUnit";

const TITLES: [&str; 3] = ["CbtValsR", "PrfValsR", "@10,207"];

/// How far figures move right, clear of their labels: the count of units,
/// then the picked unit's.
const MOVED: [(&str, f32); 10] = [
    ("@83,1", 10.0),
    ("@52,0", 18.0),
    ("@43,0", 18.0),
    ("@32,0", 18.0),
    ("@46,0", 20.0),
    ("@75,0", 24.0),
    ("@51,0", 18.0),
    ("@41,0", 18.0),
    ("@67,0", 22.0),
    ("@86,0", 30.0),
];

/// The drop-down menus. A click opens one's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Kind,
    Level,
    Quality,
    ShownKind,
    ShownSpecies,
}

/// Each menu: its panel, its rect and its place in the panel.
const MENUS: [(Menu, &str, &str, [f32; 2]); 5] = [
    (Menu::Kind, ORDERS, "dropDown", [62.0, 30.0]),
    (Menu::Level, ORDERS, "dropDown", [62.0, 56.0]),
    (Menu::Quality, ORDERS, "dropDown", [62.0, 83.0]),
    (Menu::ShownKind, RESERVES, "dropDown", [39.0, 21.0]),
    (Menu::ShownSpecies, RESERVES, "dropDwn2", [39.0, 40.0]),
];

/// Where the force goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    /// On the player's planet at this orbit.
    Planet(u8),
    /// Aboard ships, picked next on the SHIP TASK FORCE screen.
    Transport,
}

/// Which waiting units the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    All,
    Kind(usize),
    /// The "delay box": units that cannot join a force yet.
    Delayed,
}

/// A line of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The heading of a quality (`UnitLevels` row).
    Quality(usize),
    /// A unit, by its place in the empire's pool.
    Unit(u32),
}

impl Line {
    fn layout(self) -> (&'static str, f32) {
        match self {
            Line::Quality(_) => HEADING,
            Line::Unit(_) => UNIT,
        }
    }
}

/// How high each line is, and how the list fits a window `room` high with
/// a bar whose track is `track` high.
fn heights(lines: &[Line], (room, track): (f32, f32)) -> (Vec<f32>, Fit) {
    let each: Vec<f32> = lines.iter().map(|l| l.layout().1).collect();
    let tall = each.iter().sum();
    (each, Fit::new(room, tall).on_track(track))
}

/// Writes the rules in their rects: each one's number (`TFRULEFM`, "Rule
/// 1: ") in the first text, and its words in the second, which are red
/// while the rule is broken (cthis's pictures of the original).
pub(crate) fn rule_words(
    rules: &[(String, bool)],
    strings: &Strings,
    texts: &mut std::collections::BTreeMap<String, String>,
    red: &mut Vec<String>,
) {
    let label = strings.get("TFRULEFM").unwrap_or("Rule %ruleNum%: ");
    for (i, rect) in RULES.iter().enumerate() {
        let (words, kept) = rules.get(i).cloned().unwrap_or_default();
        let number = if words.is_empty() {
            String::new()
        } else {
            label.replace("%ruleNum%", &(i + 1).to_string())
        };
        texts.insert((*rect).into(), number);
        if !words.is_empty() && !kept {
            red.push(format!("{rect}#2"));
        }
        texts.insert(format!("{rect}#2"), words);
    }
}

/// A line laid out: its layout, where that goes on the screen, and what
/// it shows.
pub struct Piece {
    pub layout: &'static str,
    pub at: [f32; 2],
    pub view: View,
    /// The picked unit's line, lit over this size (`LISTSLCT`).
    pub lit: Option<[f32; 2]>,
    /// The top and the foot of the box that cuts it, for a list's line.
    pub cut: Option<[f32; 2]>,
}

/// What a click on the screen does to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Stay,
    Close,
    /// ACCEPT: give the order and close.
    Order(Command),
    /// ACCEPT for a force that goes aboard ships: the SHIP TASK FORCE screen
    /// opens for it (`0x44d9b0`).
    Board(Army),
}

/// The screen, open for one star.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub star: usize,
    pub goes: Goes,
    formation: Formation,
    /// The force's units, by their places in the empire's pool, in the
    /// order they joined it.
    units: Vec<u32>,
    /// The units taken out of the force by hand, in the order they left:
    /// they are the last of the reserves.
    returned: Vec<u32>,
    shown: Shown,
    species: Option<usize>,
    /// The unit last clicked, by its place in the pool.
    picked: Option<u32>,
    /// The force's name, and whether the keys go to it.
    name: TextField,
    typing: bool,
    menu: Option<Menu>,
    /// Where each list's bar is.
    bars: [Bar; 2],
}

/// What the screen reads of the game.
#[derive(Clone, Copy)]
pub struct Game<'a> {
    /// With the forces this turn's orders form
    /// ([`crate::session::Session::view`]).
    pub state: &'a GameState,
    pub viewer: EmpireId,
    /// Orders given that `state` does not show yet.
    pub queued: &'a [Command],
    pub strings: &'a Strings,
}

impl<'a> Game<'a> {
    fn pool(&self) -> &'a [Option<Trooper>] {
        let e = self.state.empire(self.viewer);
        e.map_or(&[], |e| &e.troop_pool[..])
    }

    fn rules(&self) -> Option<&'a GroundRules> {
        self.state.races.as_deref().map(|r| &r.ground)
    }

    pub(crate) fn word(&self, key: &str, plain: &str) -> String {
        self.strings.get(key).unwrap_or(plain).trim().to_owned()
    }

    fn unit(&self, i: u32) -> Option<&'a Trooper> {
        self.pool().get(i as usize)?.as_ref()
    }
}

/// The name of a row of one of the ground tables, in the game's words.
pub(crate) fn row_name(rules: &GroundRules, strings: &Strings, table: &str, row: usize) -> String {
    let row = rules.table(table).and_then(|t| t.rows.get(row));
    row.map(|r| strings.get(r.tag.trim()).unwrap_or(&r.name).trim())
        .unwrap_or_default()
        .to_owned()
}

impl Window {
    /// Opens as the original does (`0x590ab0`): on a division of infantry
    /// of any quality, filled if the waiting units allow it.
    pub fn open(game: Game<'_>, star: usize, goes: Goes) -> Window {
        let mut w = Window {
            star,
            goes,
            formation: Formation::default(),
            units: Vec::new(),
            returned: Vec::new(),
            shown: Shown::All,
            species: None,
            picked: None,
            name: TextField::new(MAX_NAME),
            typing: false,
            menu: None,
            bars: Default::default(),
        };
        w.rename(game);
        w.fill(game);
        w
    }

    /// AUTO-BUILD (`0x592840`), from the pool as it lies.
    fn fill(&mut self, game: Game<'_>) {
        self.returned.clear();
        let Some(rules) = game.rules() else {
            return;
        };
        let taken = queued_units(game.queued);
        self.units = ground::fill_formation(rules, game.pool(), &taken, self.formation);
    }

    /// The waiting units that are in neither this force nor one ordered
    /// already, as the menus narrow them: in the pool's order, then those
    /// taken out of the force. No list has militia in it (`0x591ea0`,
    /// `0x592250`).
    fn waiting(&self, game: Game<'_>) -> Vec<u32> {
        let taken = queued_units(game.queued);
        let pool = (0u32..).zip(game.pool());
        let mut all: Vec<u32> = pool
            .filter_map(|(i, t)| Some((i, t.as_ref()?)))
            .filter(|(_, t)| t.rows.kind != ground::unit::MILITIA)
            .filter(|(i, _)| !taken.contains(i) && !self.units.contains(i))
            .filter(|(_, t)| match self.shown {
                Shown::All => t.regroup == 0,
                Shown::Kind(k) => t.regroup == 0 && t.rows.kind == k,
                Shown::Delayed => t.regroup > 0,
            })
            .filter(|(_, t)| self.species.is_none_or(|s| s == t.rows.species))
            .map(|(i, _)| i)
            .collect();
        // (Those that never left the pool have no place here, so they stay
        // first, in order.)
        all.sort_by_key(|i| self.returned.iter().position(|r| r == i));
        all
    }

    /// The name the force starts with, and gets again with another type or
    /// size, whatever was typed (`0x590ef0`): one more than the forces the
    /// empire has now, so two can share a number, then its type and size.
    fn rename(&mut self, game: Game<'_>) {
        let number = ground::forces_of(game.state, game.viewer) + 1;
        let word = |menu| {
            let (all, now) = self.choices(game, menu);
            all.into_iter().nth(now).unwrap_or_default()
        };
        let (kind, size) = (word(Menu::Kind), word(Menu::Level));
        let name = format!("{number} {kind} {size}");
        self.name = TextField::holding(&name, MAX_NAME);
    }

    /// The name's box, for the mouse.
    pub fn typed_name(&mut self) -> &mut TextField {
        &mut self.name
    }

    /// Whether the force's name is being typed.
    pub fn typing(&self) -> bool {
        self.typing
    }

    /// A press beside the window ends it, the name kept as typed.
    pub fn stop_typing(&mut self) {
        self.typing = false;
    }

    /// Whether one of its lists is open: it takes the next click, wherever
    /// that is.
    pub fn list_down(&self) -> bool {
        self.menu.is_some()
    }

    /// A key while it is; Enter ends it. Escape is the screen's own.
    pub fn key(&mut self, key: &Key) {
        self.typing = self.name.key(key);
    }

    /// A list's lines: under each quality that has units, those units in
    /// the list's own order (`0x591ea0`), not the pool's.
    fn lines(&self, game: Game<'_>, list: usize) -> Vec<Line> {
        let units = if list == FORCE {
            self.units.clone()
        } else {
            self.waiting(game)
        };
        let level = |i: &u32| game.unit(*i).map(|t| t.rows.level);
        let mut out = Vec::new();
        let levels = units.iter().filter_map(level).max().map_or(0, |l| l + 1);
        for quality in 0..levels {
            let of = units.iter().filter(|i| level(i) == Some(quality));
            let of: Vec<Line> = of.take(LISTS[list].most).map(|&i| Line::Unit(i)).collect();
            if !of.is_empty() {
                out.push(Line::Quality(quality));
                out.extend(of);
            }
        }
        out
    }

    /// Adds a waiting unit at the end of the force (`0x591070`).
    fn add(&mut self, game: Game<'_>, unit: u32) {
        let ready = game.unit(unit).is_some_and(|t| t.regroup == 0);
        if ready && self.waiting(game).contains(&unit) {
            self.units.push(unit);
            self.returned.retain(|&i| i != unit);
        }
    }

    /// Takes a unit out of the force, to the end of the reserves
    /// (`0x5910e0`).
    fn remove(&mut self, unit: u32) {
        if let Some(i) = self.units.iter().position(|&i| i == unit) {
            self.units.remove(i);
            self.returned.push(unit);
        }
    }

    /// CLEAR (`0x591160`): every unit waits again, in the pool's order.
    fn clear(&mut self) {
        self.units.clear();
        self.returned.clear();
    }

    /// The unit types the reserves' menu lists: all but militia, whose line
    /// the original hides (`0x4b4540`).
    fn reserve_kinds() -> impl Iterator<Item = usize> {
        (0..ground::unit::COUNT).filter(|&k| k != ground::unit::MILITIA)
    }

    /// The mouse wheel turned `by` presses of an arrow at `p`: its list scrolls.
    pub fn wheel(&mut self, game: Game<'_>, areas: &[Area], p: [f32; 2], by: isize) {
        let on = |l: &List| areas.iter().any(|a| a.name == l.rect && a.contains(p));
        if let Some(i) = LISTS.iter().position(on) {
            let (_, fit) = heights(&self.lines(game, i), LISTS[i].fits());
            self.bars[i] = self.bars[i].step(by, fit);
        }
    }

    /// The species of the waiting units, as the menu lists them.
    fn species_here(game: Game<'_>) -> Vec<usize> {
        let waiting = game.pool().iter().flatten();
        let mut all: Vec<usize> = waiting.map(|t| t.rows.species).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// A menu's lines, and the one its box shows.
    fn choices(&self, game: Game<'_>, menu: Menu) -> (Vec<String>, usize) {
        let Some(rules) = game.rules() else {
            return (Vec::new(), 0);
        };
        let named = |table, row| row_name(rules, game.strings, table, row);
        let f = self.formation;
        match menu {
            Menu::Kind => {
                let kinds = 0..ground::FORMATION_TYPES;
                (kinds.map(|k| named("UnitTypes", k)).collect(), f.kind)
            }
            Menu::Level => ((0..3).map(|l| level_word(game, l)).collect(), f.level),
            Menu::Quality => {
                let rows = 0..rules.levels().len().min(6);
                (rows.map(|q| named("UnitLevels", q)).collect(), f.quality)
            }
            Menu::ShownKind => {
                let mut all = vec![game.word("TFALLRSV", "All Reserves")];
                all.extend(Window::reserve_kinds().map(|k| named("UnitTypes", k)));
                let last = all.len();
                all.push(game.word("TFDLAYBX", "Delay Box"));
                let now = match self.shown {
                    Shown::All => 0,
                    Shown::Kind(k) => Window::reserve_kinds()
                        .position(|a| a == k)
                        .map_or(0, |i| i + 1),
                    Shown::Delayed => last,
                };
                (all, now)
            }
            Menu::ShownSpecies => {
                let here = Window::species_here(game);
                let mut all = vec![game.word("ARMALLSP", "All Species")];
                all.extend(here.iter().map(|&s| named("SpeciesModifier", s)));
                let now = self.species.and_then(|s| here.iter().position(|&a| a == s));
                (all, now.map_or(0, |i| i + 1))
            }
        }
    }

    /// The open menu's list, if any.
    pub fn menu(&self, game: Game<'_>, areas: &[Area]) -> Option<Dropdown> {
        let (menu, panel, rect, [x, y]) = MENUS.into_iter().find(|m| Some(m.0) == self.menu)?;
        let panel = areas.iter().find(|a| a.name == panel)?.at;
        let at = [panel[0] + x, panel[1] + y];
        let size = areas.iter().find(|a| a.name == rect && a.at == at)?.size;
        let (items, picked) = self.choices(game, menu);
        let items = items.into_iter().map(Item::from).collect();
        Some(Dropdown::open(at, size, items, picked))
    }

    fn choose(&mut self, game: Game<'_>, menu: Menu, i: usize) {
        let f = &mut self.formation;
        match menu {
            Menu::Kind => f.kind = i,
            Menu::Level => f.level = i,
            Menu::Quality => f.quality = i,
            Menu::ShownKind => {
                self.shown = match i.checked_sub(1) {
                    None => Shown::All,
                    Some(i) => Window::reserve_kinds()
                        .nth(i)
                        .map_or(Shown::Delayed, Shown::Kind),
                };
            }
            Menu::ShownSpecies => {
                let here = Window::species_here(game);
                self.species = i.checked_sub(1).and_then(|i| here.get(i).copied());
            }
        }
        if matches!(menu, Menu::Kind | Menu::Level) {
            self.rename(game);
        }
    }

    /// What ACCEPT gives, once the force keeps every rule: the order for a
    /// planet, or the army for the SHIP TASK FORCE screen.
    fn accept(&self, game: Game<'_>) -> Option<Answer> {
        let rules = self.rules(game);
        if self.units.is_empty() || !rules.iter().all(|r| r.1) {
            return None;
        }
        let level = u8::try_from(self.formation.level).ok()?;
        let (units, name) = (self.units.clone(), self.name.text.clone());
        Some(match self.goes {
            Goes::Planet(orbit) => Answer::Order(Command::GarrisonTroops {
                star: StarId(u32::try_from(self.star).ok()?),
                orbit,
                units,
                level,
                name,
            }),
            Goes::Transport => Answer::Board(Army { units, level, name }),
        })
    }

    /// The rules in the game's words, and whether the force keeps each.
    fn rules(&self, game: Game<'_>) -> Vec<(String, bool)> {
        let strings = game.strings;
        let Some(rules) = game.rules() else {
            return Vec::new();
        };
        let f = self.formation;
        let word = |key: &str, plain: &str| strings.get(key).unwrap_or(plain).to_owned();
        let taken = queued_units(game.queued);
        let reach = ground::formation_reach(rules, game.pool(), &taken);
        let reach = reach.get(f.kind).and_then(|r| r.get(f.quality));
        if !reach.is_some_and(|&r| usize::from(r) > f.level) {
            let plain = "this formation cannot be built from current reserves";
            return vec![(word("ARMCANNT", plain), false)];
        }
        let kind = row_name(rules, strings, "UnitTypes", f.kind);
        let quality = row_name(rules, strings, "UnitLevels", f.quality);
        let words = [
            (
                "ARMMINQT",
                "a minimum of %size% %type% with quality %qual% or higher",
            ),
            ("ARMMAXSZ", "a maximum of %size% combat units"),
            ("ARMMAXOT", "a maximum of %size% units that are not %type%"),
            ("ARMMAXSP", "a maximum of %size% support units"),
        ];
        // In version 1.3 the core is of the force's own type, as the words say
        // (original bug 69).
        let own_type = !game.state.edition.is_original();
        let checked = ground::formation_rules(rules, game.pool(), &self.units, f, own_type);
        words
            .iter()
            .zip(checked)
            .map(|((key, plain), r)| {
                let w = word(key, plain)
                    .replace("%size%", &r.size.to_string())
                    .replace("%type%", &kind)
                    .replace("%qual%", &quality);
                (w, r.kept)
            })
            .collect()
    }

    /// Whether a right press at `p` does anything: on a unit of the lists
    /// (`0x4b3160`), or to close an open menu.
    pub fn takes_right(&self, areas: &[Area], p: [f32; 2]) -> bool {
        let mut lists = LISTS.iter();
        self.menu.is_some()
            || lists.any(|list| {
                let mut on = areas.iter().filter(|a| a.name == list.rect);
                on.any(|a| a.contains(p) && p[0] < a.at[0] + list.bar)
            })
    }

    /// A click at `p` on the screen's `areas`, with the `right` button or
    /// `double`: either moves a unit at once.
    pub fn click(
        &mut self,
        game: Game<'_>,
        areas: &[Area],
        p: [f32; 2],
        double: bool,
        right: bool,
    ) -> Answer {
        let moves = double || right;
        if self.menu.is_some() {
            // Any click closes the list; one on a line picks it.
            let line = self.menu(game, areas).and_then(|l| l.line_at(p));
            screen::set_pressed(crate::dropdown::CLOSE);
            if let (Some(menu), Some(i)) = (self.menu.take(), line) {
                self.choose(game, menu, i);
            }
            return Answer::Stay;
        }
        let at = |name: &str| areas.iter().find(|a| a.name == name);
        self.typing = false;
        for (i, list) in LISTS.iter().enumerate() {
            let Some(area) = at(list.rect).filter(|a| a.contains(p)) else {
                continue;
            };
            let lines = self.lines(game, i);
            let (tall, fit) = heights(&lines, list.fits());
            let y = p[1] - area.at[1] - list.at[1];
            if p[0] >= area.at[0] + list.bar {
                self.bars[i] = self.bars[i].press(y, fit);
                return Answer::Stay;
            }
            for (k, top) in showing(&tall, self.bars[i].above(fit), fit.room) {
                if let (Line::Unit(unit), true) = (lines[k], (top..top + tall[k]).contains(&y)) {
                    self.picked = Some(unit);
                    match (moves, i) {
                        (true, FORCE) => self.remove(unit),
                        (true, _) => self.add(game, unit),
                        _ => {}
                    }
                }
            }
            return Answer::Stay;
        }
        if at(NAME).is_some_and(|a| a.contains(p)) {
            self.typing = true;
            return Answer::Stay;
        }
        let Some(hit) = crate::screen::hit(areas, p) else {
            return Answer::Stay;
        };
        let menu = MENUS.iter().find(|(_, panel, rect, place)| {
            let panel = at(panel).map_or([0.0; 2], |a| a.at);
            hit.name == *rect && hit.at == [panel[0] + place[0], panel[1] + place[1]]
        });
        if let Some((menu, ..)) = menu {
            // The box takes the left button alone.
            if !right {
                self.menu = Some(*menu);
            }
            return Answer::Stay;
        }
        match hit.name.as_str() {
            CANCEL => return Answer::Close,
            ACCEPT => return self.accept(game).unwrap_or(Answer::Stay),
            AUTO_BUILD => self.fill(game),
            CLEAR => self.clear(),
            ADD => {
                if let Some(unit) = self.picked {
                    self.add(game, unit);
                }
            }
            REMOVE => {
                if let Some(unit) = self.picked {
                    self.remove(unit);
                }
            }
            _ => {}
        }
        Answer::Stay
    }

    /// A unit's line (`0x4b39f0`): its type and species, or only its species
    /// among waiting units of one type, and the turns a delayed one waits.
    fn unit_words(&self, game: Game<'_>, list: usize, unit: &Trooper) -> String {
        let Some(rules) = game.rules() else {
            return String::new();
        };
        let named = |table, row| row_name(rules, game.strings, table, row);
        let kind = named("UnitTypes", unit.rows.kind);
        let species = named("SpeciesModifier", unit.rows.species);
        let mut words = match self.shown {
            Shown::Kind(_) if list == WAITING => species,
            _ => format!("{kind} ({species})"),
        };
        if unit.regroup > 0 {
            words.push_str(&format!(" ({})", unit.regroup));
        }
        words
    }

    /// The lines the two lists show, laid out on the screen's `areas`.
    pub fn pieces(&self, game: Game<'_>, areas: &[Area]) -> Vec<Piece> {
        let mut out = Vec::new();
        for (i, list) in LISTS.iter().enumerate() {
            let Some(area) = areas.iter().find(|a| a.name == list.rect) else {
                continue;
            };
            let lines = self.lines(game, i);
            let (tall, fit) = heights(&lines, list.fits());
            let top = area.at[1] + list.at[1];
            for (k, down) in showing(&tall, self.bars[i].above(fit), fit.room) {
                let mut view = View::default();
                let mut lit = None;
                match lines[k] {
                    Line::Quality(q) => {
                        let rules = game.rules();
                        let named = |r| row_name(r, game.strings, "UnitLevels", q);
                        let words = rules.map_or(String::new(), named);
                        view.texts.insert("wtBorder/@32,7".into(), words);
                        let badge = format!("MilExp0{}", q.min(5) + 1);
                        view.pictures.insert("unitIcon".into(), badge);
                    }
                    Line::Unit(u) => {
                        let words = game.unit(u).map(|t| self.unit_words(game, i, t));
                        view.texts
                            .insert("unitName".into(), words.unwrap_or_default());
                        lit = (self.picked == Some(u)).then_some(UNIT_SIZE);
                    }
                }
                out.push(Piece {
                    layout: lines[k].layout().0,
                    at: [area.at[0] + list.at[0], top + down],
                    view,
                    lit,
                    cut: Some([top, top + fit.room]),
                });
            }
        }
        out
    }

    /// What the screen shows, but for the lines of its lists.
    pub fn content(&self, game: Game<'_>) -> ScreenContent {
        let strings = game.strings;
        let mut c = ScreenContent::default();
        c.view.top = TITLES.map(String::from).to_vec();
        for (rect, by) in MOVED {
            c.view.shift.insert(rect.into(), [by, 0.0]);
        }
        let Some(rules) = game.rules() else {
            return c;
        };
        let t = &mut c.view.texts;
        for (menu, panel, rect, [x, y]) in MENUS {
            let (all, now) = self.choices(game, menu);
            let words = all.into_iter().nth(now).unwrap_or_default();
            t.insert(format!("{panel}/{rect}@{x},{y}"), words);
        }
        let kept = self.rules(game);
        rule_words(&kept, strings, t, &mut c.view.red);
        t.insert("NumUnitR/@83,1".into(), self.units.len().to_string());
        t.insert(NAME_WORDS.into(), self.name.shown(self.typing));
        // The picked unit's picture, over its type.
        let picked = self.picked.and_then(|i| game.unit(i));
        unit_figures(game.state, game.viewer, picked, strings, t);
        let kind = |u: &Trooper| row_name(rules, strings, "UnitTypes", u.rows.kind);
        t.insert("IconPicR/@0,83".into(), picked.map_or(String::new(), kind));
        if let Some(u) = picked {
            let icon = unit_icon(u.rows.species, u.rows.kind);
            c.view.pictures.insert("IconPicR/EUINRect".into(), icon);
        }
        for (i, list) in LISTS.iter().enumerate() {
            let lines = self.lines(game, i);
            let (_, fit) = heights(&lines, list.fits());
            self.bars[i].show_thumb(list.thumb, fit, &mut c.view);
        }
        if self.accept(game).is_none() {
            c.view.buttons.insert(ACCEPT.into(), 3);
        }
        c
    }
}

/// A force's size, by its level.
fn level_word(game: Game<'_>, level: usize) -> String {
    let sizes = [
        ("GCSzDvsn", "Division"),
        ("GCSzCorp", "Corps"),
        ("GCSzArmy", "Army"),
    ];
    let word = sizes.get(level);
    word.map_or(String::new(), |s| game.word(s.0, s.1))
}

/// A ground unit's Combat Values, Preferences and Equipment, which this
/// window and the planet screen's MILITARY INFO lay out alike; blank with
/// no unit.
pub(crate) fn unit_figures(
    state: &GameState,
    owner: EmpireId,
    unit: Option<&Trooper>,
    strings: &Strings,
    texts: &mut BTreeMap<String, String>,
) {
    let Some(rules) = state.races.as_deref().map(|r| &r.ground) else {
        return;
    };
    let figures = [
        ("@2,17/@52,0", stat::INITIATIVE),
        ("@2,31/@52,0", stat::ATTACKS),
        ("@2,44/@52,0", stat::EVADE),
        ("@2,58/@88,0", stat::ATTACK_STRENGTH),
        ("@2,72/@43,0", stat::ARMOR),
        ("@2,86/@32,0", stat::HITS),
    ];
    let gear = ground::gear_of(&ground::equipment(state), owner);
    let value = |s| unit.map(|t| ground::base_stat(rules, &t.rows, gear.as_ref(), s));
    for (rect, s) in figures {
        let words = value(s).map_or(String::new(), |v| v.to_string());
        texts.insert(rect.into(), words);
    }
    // What its species fights best on, by the table its type uses.
    let row = unit.zip(value(stat::RACE_TABLE)).and_then(|(t, table)| {
        let table = rules.race_modifiers.get(usize::try_from(table).ok()?)?;
        table.get(t.rows.species)
    });
    let [gravity, terrain, field] = crate::ground_window::favourites(row);
    let liked = [
        ("@1,16/@46,0", gravity),
        ("@1,30/@75,0", field),
        ("@1,44/@46,0", terrain),
    ];
    for (rect, words) in liked {
        texts.insert(rect.into(), words.into());
    }
    // Its empire's equipment, the same for every unit.
    let gear = gear.unwrap_or_default();
    let carried = [
        ("@1,17/@51,0", "Weapons", gear.weapon),
        ("@1,31/@41,0", "Combat Shields", gear.shield),
        ("@1,45/@67,0", "Armor Level", gear.armor_level),
        ("@1,59/@86,0", "Armor Material", gear.armor_material),
    ];
    for (rect, table, row) in carried {
        let words = unit.map(|_| row_name(rules, strings, table, row));
        texts.insert(rect.into(), words.unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use ground::{unit, UnitRows};

    fn soldier(kind: usize, level: usize) -> Trooper {
        Trooper {
            rows: UnitRows {
                kind,
                level,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// The screen's controls, at made-up places of their own.
    fn areas() -> Vec<Area> {
        let area = |name: &str, at, size, clickable| Area {
            name: name.into(),
            at,
            size,
            opens: None,
            clickable,
            label: String::new(),
            press: "",
            rollover: None,
            local: at,
            lights: false,
            repeats: false,
            track: None,
            waits: false,
        };
        let mut all = vec![
            area(ORDERS, [0.0, 0.0], [200.0, 100.0], false),
            area(RESERVES, [300.0, 0.0], [200.0, 100.0], false),
            area(LISTS[FORCE].rect, [0.0, 200.0], [241.0, 215.0], false),
            area(LISTS[WAITING].rect, [300.0, 200.0], [219.0, 280.0], false),
            area(NAME, [0.0, 150.0], [124.0, 20.0], false),
        ];
        let buttons = [ACCEPT, CANCEL, AUTO_BUILD, ADD, REMOVE, CLEAR];
        for (i, b) in buttons.iter().enumerate() {
            all.push(area(b, [600.0, 20.0 * i as f32], [50.0, 15.0], true));
        }
        for (_, panel, rect, [x, y]) in MENUS {
            let left = if panel == ORDERS { 0.0 } else { 300.0 };
            all.push(area(rect, [left + x, y], [50.0, 15.0], true));
        }
        all
    }

    fn middle(name: &str) -> [f32; 2] {
        let all = areas();
        let a = all.iter().find(|a| a.name == name).unwrap();
        [a.at[0] + 5.0, a.at[1] + 5.0]
    }

    /// A game with made-up ground tables, so that no install is needed: the
    /// eleven unit types are named `T0` to `T10`, those from psy-ops on
    /// support, and a division is `division` units.
    fn made_up_game(division: i64) -> GameState {
        use moo3_data::rules::ground::{FormationSize, GroundRow, GroundTable};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let g = moo3_data::RuleSet::from_dir(&dir).unwrap();
        let mut rules = moo3_sim::RaceRules::new(&g.game_rules().unwrap(), 2);
        let table = |name: &str, letter: &str, rows: usize| GroundTable {
            name: name.into(),
            rows: (0..rows)
                .map(|i| {
                    let mut row = GroundRow {
                        name: format!("{letter}{i}"),
                        ..Default::default()
                    };
                    if i >= unit::PSYOPS {
                        row.stats[stat::CLASS] = 10.0;
                    }
                    row
                })
                .collect(),
        };
        std::sync::Arc::get_mut(&mut rules).unwrap().ground = GroundRules {
            tables: vec![
                table("UnitTypes", "T", unit::COUNT),
                table("UnitLevels", "L", 6),
                table("SpeciesModifier", "S", 2),
            ],
            formations: (0..6)
                .map(|q| FormationSize {
                    level: format!("L{q}"),
                    division,
                    corps: 2 * division,
                    army: 3 * division,
                })
                .collect(),
            ..Default::default()
        };
        let config = moo3_sim::GalaxyConfig {
            star_count: 10,
            races: Some(rules),
            ..Default::default()
        };
        let setup = moo3_sim::EmpireSetup {
            name: "E0".into(),
            controller: moo3_sim::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        GameState::with_empires(5, &config, &[setup])
    }

    fn units_of(lines: &[Line]) -> Vec<u32> {
        let unit = |l: &Line| match l {
            Line::Unit(u) => Some(*u),
            Line::Quality(_) => None,
        };
        lines.iter().filter_map(unit).collect()
    }

    /// The reserves' types leave militia out (`0x4b4540`), each line shows
    /// its own type, and no list has a militia unit (`0x591ea0`,
    /// `0x592250`).
    #[test]
    fn the_reserves_menu_has_no_militia() {
        // No division can be made, so every unit waits.
        let mut state = made_up_game(100);
        state.empires[1].troop_pool = (0..unit::COUNT).map(|k| Some(soldier(k, 0))).collect();
        state.empires[1].troop_pool.extend([
            Some(Trooper {
                regroup: 3,
                ..soldier(unit::MILITIA, 0)
            }),
            Some(Trooper {
                regroup: 3,
                ..soldier(unit::HACKER, 0)
            }),
        ]);
        let strings = Strings::default();
        let game = Game {
            state: &state,
            viewer: EmpireId(1),
            queued: &[],
            strings: &strings,
        };
        let mut w = Window::open(game, 0, Goes::Planet(0));
        assert!(w.units.is_empty());
        let (all, now) = w.choices(game, Menu::ShownKind);
        let expected = [
            "All Reserves",
            "T0",
            "T1",
            "T2",
            "T3",
            "T4",
            "T6",
            "T7",
            "T8",
            "T9",
            "T10",
            "Delay Box",
        ];
        assert_eq!((&all[..], now), (&expected.map(String::from)[..], 0));
        for (i, name) in expected.iter().enumerate() {
            w.choose(game, Menu::ShownKind, i);
            assert_eq!(w.choices(game, Menu::ShownKind).1, i, "{name}");
            let shown = units_of(&w.lines(game, WAITING));
            let right: Vec<u32> = match name.strip_prefix('T') {
                Some(kind) => vec![kind.parse().unwrap()],
                None if i == 0 => vec![0, 1, 2, 3, 4, 6, 7, 8, 9, 10],
                None => vec![12],
            };
            assert_eq!(shown, right, "{name}");
        }
    }

    /// The force lists its units as they joined it (`0x591070`), and a unit
    /// taken out goes to the end of the reserves (`0x5910e0`) until
    /// AUTO-BUILD or CLEAR reads the pool again (`0x592420`).
    #[test]
    fn the_lists_keep_the_order_units_moved_in() {
        let mut state = made_up_game(2);
        let (centre, infantry) = (unit::COMMAND_CENTER, unit::INFANTRY);
        let kinds = [centre, infantry, unit::ARMOR, infantry, unit::ARMOR];
        state.empires[1].troop_pool = kinds.map(|k| Some(soldier(k, 0))).to_vec();
        let strings = Strings::default();
        let game = Game {
            state: &state,
            viewer: EmpireId(1),
            queued: &[],
            strings: &strings,
        };
        let mut w = Window::open(game, 0, Goes::Planet(0));
        let lists = |w: &Window| [FORCE, WAITING].map(|l| units_of(&w.lines(game, l)));
        // Infantry, infantry, then the command center, first in the pool.
        assert_eq!(lists(&w), [vec![1, 3, 0], vec![2, 4]]);
        // One out and in again is the force's last.
        w.remove(1);
        assert_eq!(lists(&w), [vec![3, 0], vec![2, 4, 1]]);
        w.add(game, 1);
        assert_eq!(lists(&w), [vec![3, 0, 1], vec![2, 4]]);
        // Units taken out wait in the order they left. One that is not in
        // the force stays where it is.
        w.remove(3);
        w.remove(0);
        w.remove(2);
        assert_eq!(lists(&w), [vec![1], vec![2, 4, 3, 0]]);
        // AUTO-BUILD and CLEAR start from the pool's order.
        let all = areas();
        w.click(game, &all, middle(AUTO_BUILD), false, false);
        assert_eq!(lists(&w), [vec![1, 3, 0], vec![2, 4]]);
        w.remove(1);
        w.click(game, &all, middle(CLEAR), false, false);
        assert_eq!(lists(&w), [vec![], vec![0, 1, 2, 3, 4]]);
    }

    /// An infantry division needs two infantry at its core. The original takes
    /// a unit of another type for one of them (original bug 69), 1.3 does not.
    #[test]
    fn in_1_3_the_core_is_of_the_forces_own_type() {
        let strings = Strings::default();
        for edition in moo3_sim::Edition::ALL {
            let mut state = made_up_game(4);
            state.edition = edition;
            let kinds = [unit::INFANTRY, unit::INFANTRY, unit::ARMOR];
            state.empires[1].troop_pool = kinds.map(|k| Some(soldier(k, 0))).to_vec();
            let game = Game {
                state: &state,
                viewer: EmpireId(1),
                queued: &[],
                strings: &strings,
            };
            let mut w = Window::open(game, 0, Goes::Planet(0));
            let kept = |w: &Window| w.rules(game).iter().map(|r| r.1).collect::<Vec<_>>();
            // What AUTO-BUILD makes is right in both.
            assert_eq!((w.units.clone(), kept(&w)), (vec![0, 1, 2], vec![true; 4]));
            assert!(w.accept(game).is_some());
            w.remove(1);
            let old = edition.is_original();
            assert_eq!(kept(&w), [old, true, true, true], "{edition:?}");
            assert_eq!(w.accept(game).is_some(), old, "{edition:?}");
            let red = w.content(game).view.red;
            assert_eq!(red.contains(&"TFRules0#2".to_owned()), !old);
        }
    }

    #[test]
    fn the_screen_forms_a_force_for_a_planet() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let star = state.empire(me).unwrap().home.unwrap().0 as usize;
        let corps = {
            let rules = &state.races.as_ref().unwrap().ground;
            ground::formation_size(rules, 0, 1) as usize
        };
        let pool = &mut state.empires[1].troop_pool;
        *pool = vec![Some(soldier(unit::INFANTRY, 0)); corps];
        pool.push(Some(soldier(unit::ARMOR, 1)));
        pool.push(Some(Trooper {
            regroup: 3,
            ..soldier(unit::INFANTRY, 0)
        }));
        let strings = Strings::default();
        let game = Game {
            state: &state,
            viewer: me,
            queued: &[],
            strings: &strings,
        };
        let all = areas();
        let mut w = Window::open(game, star, Goes::Planet(2));
        // It opens on a division, filled.
        assert!(!w.units.is_empty() && w.units.len() < corps);
        assert!(w.name.text.ends_with(" Division"), "{}", w.name.text);
        let press = |w: &mut Window, p, right| w.click(game, &all, p, false, right);
        // TYPE opens its list, with the left button alone; a click off it
        // closes it, nothing picked.
        press(&mut w, [67.0, 35.0], true);
        assert!(w.menu(game, &all).is_none());
        press(&mut w, [67.0, 35.0], false);
        let list = w.menu(game, &all).unwrap();
        assert_eq!((list.at, list.items.len()), ([62.0, 45.0], 5));
        press(&mut w, [400.0, 300.0], false);
        assert!(w.menu(game, &all).is_none() && w.formation.kind == 0);
        // The name takes the keys once it is clicked.
        press(&mut w, middle(NAME), false);
        // The name it starts with is longer than typing makes one, so
        // nothing goes in until there is room.
        w.key(&Key::Text("s".into()));
        assert!(w.typing() && w.name.text.ends_with(" Division"));
        while w.name.text.chars().count() > MAX_NAME - 2 {
            w.key(&Key::Backspace);
        }
        w.key(&Key::Text("xyz".into()));
        assert_eq!(w.name.text.chars().count(), MAX_NAME);
        assert!(w.name.text.ends_with("xy"), "{}", w.name.text);
        // A corps needs more: the minimum is broken until it is built, and
        // the name starts again.
        press(&mut w, [67.0, 61.0], false);
        press(&mut w, [67.0, 71.0 + 15.0 + 5.0], false);
        assert_eq!(w.formation.level, 1);
        assert!(!w.typing() && w.name.text.ends_with(" Corps"));
        let c = w.content(game);
        assert!(c.view.red.contains(&"TFRules0#2".to_owned()));
        assert_eq!(c.view.buttons.get(ACCEPT), Some(&3));
        assert_eq!(press(&mut w, middle(ACCEPT), false), Answer::Stay);
        press(&mut w, middle(AUTO_BUILD), false);
        // All the infantry; the armor joins only while there is room.
        assert_eq!(w.units.len(), corps);
        let c = w.content(game);
        assert!(!c.view.red.contains(&"TFRules0#2".to_owned()));
        // A heading, then a line a unit.
        let lines = w.lines(game, FORCE);
        assert_eq!(lines[..2], [Line::Quality(0), Line::Unit(0)]);
        assert_eq!(lines.len(), corps + 1);
        let pieces = w.pieces(game, &all);
        assert_eq!((pieces[0].at, pieces[1].at), ([0.0, 200.0], [0.0, 249.0]));
        // Out goes one infantry, in goes the armor.
        press(&mut w, [10.0, 255.0], true);
        assert_eq!(w.units.len(), corps - 1);
        // (The recruits' heading and unit come before the trained one's.)
        press(&mut w, [310.0, 202.0 + 49.0 + 16.0 + 49.0 + 5.0], false);
        assert_eq!(w.picked, Some(corps as u32));
        let c = w.content(game);
        assert_eq!(c.view.pictures["IconPicR/EUINRect"], "HumTnk");
        assert!(w.pieces(game, &all).iter().any(|p| p.lit.is_some()));
        assert!(!c.view.texts["@2,86/@32,0"].is_empty());
        assert!(!c.view.texts["@1,17/@51,0"].is_empty());
        press(&mut w, middle(ADD), false);
        assert_eq!(w.units.len(), corps);
        assert!(w.units.contains(&(corps as u32)));
        let Answer::Order(order) = press(&mut w, middle(ACCEPT), false) else {
            panic!("no order");
        };
        let expected = Command::GarrisonTroops {
            star: StarId(star as u32),
            orbit: 2,
            units: w.units.clone(),
            level: 1,
            name: w.name.text.clone(),
        };
        assert_eq!(order, expected);
        // The units ordered away are not offered again, and the delay box
        // holds the one still regrouping.
        let queued = vec![order];
        let game = Game {
            queued: &queued,
            ..game
        };
        let mut w = Window::open(game, star, Goes::Planet(2));
        // (The one infantry left is half a division of two recruits.)
        assert_eq!((w.units.len(), w.waiting(game).len()), (1, 0));
        let last = w.choices(game, Menu::ShownKind).0.len() - 1;
        w.choose(game, Menu::ShownKind, last);
        assert_eq!(w.shown, Shown::Delayed);
        let pieces = w.pieces(game, &all);
        assert!(pieces.last().unwrap().view.texts["unitName"].ends_with("(3)"));
        let unit = [310.0, 256.0];
        assert_eq!(w.click(game, &all, unit, true, false), Answer::Stay);
        assert_eq!(w.units.len(), 1);
        let cancel = middle(CANCEL);
        assert_eq!(w.click(game, &all, cancel, false, false), Answer::Close);
    }

    #[test]
    fn a_force_for_a_transport_goes_on_to_the_task_force_screen() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let star = state.empire(me).unwrap().home.unwrap().0 as usize;
        state.empires[1].troop_pool = vec![Some(soldier(unit::INFANTRY, 0)); 4];
        let strings = Strings::default();
        let game = Game {
            state: &state,
            viewer: me,
            queued: &[],
            strings: &strings,
        };
        // Whether ships can carry it is the next screen's to say.
        let mut w = Window::open(game, star, Goes::Transport);
        assert!(!w.units.is_empty());
        let kept: Vec<bool> = w.rules(game).iter().map(|r| r.1).collect();
        assert_eq!(kept, [true; 4]);
        let accept = w.click(game, &areas(), middle(ACCEPT), false, false);
        let army = Army {
            units: w.units.clone(),
            level: 0,
            name: w.name.text.clone(),
        };
        assert_eq!(accept, Answer::Board(army));
    }

    #[test]
    fn a_list_scrolls_by_pixels_and_cuts_its_lines() {
        let mut lines = vec![Line::Quality(0)];
        lines.extend((0..9).map(Line::Unit));
        // 49 for the heading and nine of 16.
        let (tall, fit) = heights(&lines, (120.0, 90.0));
        assert_eq!((fit.tall, tall[0], tall[9]), (193.0, 49.0, 16.0));
        // Five of the 34 pixels its thumb can go: 11 of the 73 below.
        let bar = Bar::default().step(1, fit);
        assert_eq!(bar.above(fit), 11.0);
        let shown = showing(&tall, bar.above(fit), fit.room);
        assert_eq!((shown[0], shown.last()), ((0, -11.0), Some(&(6, 118.0))));
        assert!(heights(&lines[..2], (120.0, 90.0)).1.fits());
    }
}
