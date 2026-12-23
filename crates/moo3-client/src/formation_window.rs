//! The ground force screen (GROUND FORCES, ASSEMBLY): the player picks the
//! kind of force and which of the empire's waiting units go in it.
//!
//! The original's `ArmyScreen` opens from a planet's military panel, where
//! ACCEPT puts the force on the planet, and from CREATE GROUND TRANSPORT,
//! where it goes aboard ships (`0x4b4540`, `0x4b2df0`). The rules a force
//! must keep are [`ground::formation_rules`], and AUTO-BUILD is
//! [`ground::fill_formation`], which the computer's empires use too.

use crate::main_screen::{next_offer, queued_units, transport_order, ScreenContent, Table};
use crate::screen::Area;
use moo3_core::{EmpireId, StarId};
use moo3_data::rules::ground::{stat, GroundRules};
use moo3_data::Strings;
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
/// The lists of the force's units and of the units waiting.
const FORCE: &str = "FormsRct";
const WAITING: &str = "shpAvail";

const ACCEPT: &str = "CnfrmRct";
const CANCEL: &str = "CncelRct";
const AUTO_BUILD: &str = "AutoBldR";
const ADD: &str = "AddShipR";
const REMOVE: &str = "ClrSUnit";
const CLEAR: &str = "ClrAUnit";

/// Not drawn: the force's name, which the port does not keep, and the
/// unit's picture.
const HIDDEN: [&str; 3] = ["tskFName", "EUINRect@16,150", "IconPicR"];
const TITLES: [&str; 3] = ["CbtValsR", "PrfValsR", "@10,207"];

/// How far figures move right, clear of their labels: the count of units,
/// then the picked unit's.
const MOVED: [(&str, f32); 11] = [
    ("@83,1", 10.0),
    ("@52,0", 18.0),
    ("@88,0", 16.0),
    ("@43,0", 18.0),
    ("@32,0", 18.0),
    ("@46,0", 20.0),
    ("@75,0", 24.0),
    ("@51,0", 18.0),
    ("@41,0", 18.0),
    ("@67,0", 22.0),
    ("@86,0", 30.0),
];

/// The drop-down menus. A click steps each one on and a right click back.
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
    /// Aboard the free ships at the star.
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

/// Units the lists show as one line: alike in all a player can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Like {
    kind: usize,
    species: usize,
    level: usize,
    regroup: u8,
}

impl Like {
    fn of(t: &Trooper) -> Like {
        Like {
            kind: t.rows.kind,
            species: t.rows.species,
            level: t.rows.level,
            regroup: t.regroup,
        }
    }
}

/// What a click on the screen does to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Stay,
    Close,
    /// ACCEPT: give the order and close.
    Order(Command),
}

/// The screen, open for one star.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub star: usize,
    pub goes: Goes,
    formation: Formation,
    /// The force's units, by their places in the empire's pool.
    units: Vec<u32>,
    shown: Shown,
    species: Option<usize>,
    /// The line last clicked.
    picked: Option<Like>,
}

/// What the screen reads of the game.
#[derive(Clone, Copy)]
pub struct Game<'a> {
    pub state: &'a GameState,
    pub viewer: EmpireId,
    pub queued: &'a [Command],
}

impl<'a> Game<'a> {
    fn pool(&self) -> &'a [Option<Trooper>] {
        let e = self.state.empire(self.viewer);
        e.map_or(&[], |e| &e.troop_pool[..])
    }

    fn rules(&self) -> Option<&'a GroundRules> {
        self.state.races.as_deref().map(|r| &r.ground)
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
            shown: Shown::All,
            species: None,
            picked: None,
        };
        w.fill(game);
        w
    }

    fn fill(&mut self, game: Game<'_>) {
        let Some(rules) = game.rules() else {
            return;
        };
        let taken = queued_units(game.queued);
        self.units = ground::fill_formation(rules, game.pool(), &taken, self.formation);
    }

    /// The waiting units that are in neither this force nor one ordered
    /// already, as the menus narrow them.
    fn waiting(&self, game: Game<'_>) -> Vec<u32> {
        let taken = queued_units(game.queued);
        let pool = (0u32..).zip(game.pool());
        pool.filter_map(|(i, t)| Some((i, t.as_ref()?)))
            .filter(|(i, _)| !taken.contains(i) && !self.units.contains(i))
            .filter(|(_, t)| match self.shown {
                Shown::All => t.regroup == 0,
                Shown::Kind(k) => t.regroup == 0 && t.rows.kind == k,
                Shown::Delayed => t.regroup > 0,
            })
            .filter(|(_, t)| self.species.is_none_or(|s| s == t.rows.species))
            .map(|(i, _)| i)
            .collect()
    }

    /// Units as the lists show them: a line for those alike, with the
    /// best of each type first.
    fn lines(game: Game<'_>, units: &[u32]) -> Vec<(Like, Vec<u32>)> {
        let mut out: Vec<(Like, Vec<u32>)> = Vec::new();
        for &i in units {
            let Some(like) = game.unit(i).map(Like::of) else {
                continue;
            };
            match out.iter_mut().find(|(l, _)| *l == like) {
                Some((_, all)) => all.push(i),
                None => out.push((like, vec![i])),
            }
        }
        out.sort_by_key(|(l, _)| (l.kind, std::cmp::Reverse(l.level), *l));
        out
    }

    /// Adds one waiting unit like `like`.
    fn add(&mut self, game: Game<'_>, like: Like) {
        let found = self.waiting(game).into_iter().find(|&i| {
            let t = game.unit(i);
            t.is_some_and(|t| t.regroup == 0 && Like::of(t) == like)
        });
        self.units.extend(found);
    }

    /// Takes one unit like `like` out of the force.
    fn remove(&mut self, game: Game<'_>, like: Like) {
        let is = |i: &u32| game.unit(*i).is_some_and(|t| Like::of(t) == like);
        if let Some(at) = self.units.iter().position(is) {
            self.units.remove(at);
        }
    }

    fn step(&mut self, game: Game<'_>, menu: Menu, back: bool) {
        let rows = game.rules().map_or(0, |r| r.levels().len());
        let f = &mut self.formation;
        match menu {
            Menu::Kind => f.kind = next_offer(f.kind, ground::FORMATION_TYPES, back),
            Menu::Level => f.level = next_offer(f.level, 3, back),
            Menu::Quality => f.quality = next_offer(f.quality, rows.min(6), back),
            Menu::ShownKind => {
                let kinds = ground::unit::COUNT;
                let now = match self.shown {
                    Shown::All => 0,
                    Shown::Kind(k) => k + 1,
                    Shown::Delayed => kinds + 1,
                };
                self.shown = match next_offer(now, kinds + 2, back) {
                    0 => Shown::All,
                    k if k <= kinds => Shown::Kind(k - 1),
                    _ => Shown::Delayed,
                };
            }
            Menu::ShownSpecies => {
                let waiting = game.pool().iter().flatten();
                let mut all: Vec<usize> = waiting.map(|t| t.rows.species).collect();
                all.sort_unstable();
                all.dedup();
                let now = self.species.and_then(|s| all.iter().position(|&a| a == s));
                let next = next_offer(now.map_or(0, |i| i + 1), all.len() + 1, back);
                self.species = next.checked_sub(1).and_then(|i| all.get(i).copied());
            }
        }
    }

    /// The order ACCEPT gives, once the force keeps every rule.
    fn order(&self, game: Game<'_>) -> Option<Command> {
        let rules = self.rules(game, &Strings::default());
        if self.units.is_empty() || !rules.iter().all(|r| r.1) {
            return None;
        }
        let level = u8::try_from(self.formation.level).ok()?;
        match self.goes {
            Goes::Planet(orbit) => Some(Command::GarrisonTroops {
                star: StarId(u32::try_from(self.star).ok()?),
                orbit,
                units: self.units.clone(),
                level,
            }),
            Goes::Transport => self.transport(game, level),
        }
    }

    fn transport(&self, game: Game<'_>, level: u8) -> Option<Command> {
        transport_order(
            game.state,
            self.star,
            game.viewer,
            game.queued,
            &self.units,
            level,
        )
    }

    /// The rules in the game's words, and whether the force keeps each.
    fn rules(&self, game: Game<'_>, strings: &Strings) -> Vec<(String, bool)> {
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
        let checked = ground::formation_rules(rules, game.pool(), &self.units, f);
        let mut out: Vec<(String, bool)> = words
            .iter()
            .zip(checked)
            .map(|((key, plain), r)| {
                let w = word(key, plain)
                    .replace("%size%", &r.size.to_string())
                    .replace("%type%", &kind)
                    .replace("%qual%", &quality);
                (w, r.kept)
            })
            .collect();
        if self.goes == Goes::Transport {
            // The original asks this on the task force screen that follows.
            let plain = "Must have enough troop pods to carry the army";
            let carried = !self.units.is_empty() && self.transport(game, 0).is_some();
            out.push((word("TFRule18", plain), carried));
        }
        out
    }

    /// A click at `p` on the screen's `areas`.
    pub fn click(&mut self, game: Game<'_>, areas: &[Area], p: [f32; 2], right: bool) -> Answer {
        let at = |name: &str| areas.iter().find(|a| a.name == name);
        for (rect, in_force) in [(FORCE, true), (WAITING, false)] {
            let Some(area) = at(rect).filter(|a| a.contains(p)) else {
                continue;
            };
            let units = if in_force {
                self.units.clone()
            } else {
                self.waiting(game)
            };
            let lines = Self::lines(game, &units);
            let table = self.list(game, rect, &lines, &Strings::default());
            let row = table.row_at(area.at[1], p[1]).filter(|&r| r < fits(area));
            if let Some((like, _)) = row.and_then(|r| lines.get(r)) {
                self.picked = Some(*like);
                // A right click moves the unit at once, as the original's
                // double click does.
                match (right, in_force) {
                    (true, true) => self.remove(game, *like),
                    (true, false) => self.add(game, *like),
                    _ => {}
                }
            }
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
            self.step(game, *menu, right);
            return Answer::Stay;
        }
        match hit.name.as_str() {
            CANCEL => return Answer::Close,
            ACCEPT => return self.order(game).map_or(Answer::Stay, Answer::Order),
            AUTO_BUILD => self.fill(game),
            CLEAR => self.units.clear(),
            ADD => {
                if let Some(like) = self.picked {
                    self.add(game, like);
                }
            }
            REMOVE => {
                if let Some(like) = self.picked {
                    self.remove(game, like);
                }
            }
            _ => {}
        }
        Answer::Stay
    }

    fn list(
        &self,
        game: Game<'_>,
        rect: &'static str,
        lines: &[(Like, Vec<u32>)],
        strings: &Strings,
    ) -> Table {
        let mut t = Table::new(rect, &[0, 120, 630], &[]);
        let Some(rules) = game.rules() else {
            return t;
        };
        for (like, all) in lines {
            // The type and species as the original writes them
            // (`0x4b39f0`), and the turns a delayed unit still waits.
            let kind = row_name(rules, strings, "UnitTypes", like.kind);
            let species = row_name(rules, strings, "SpeciesModifier", like.species);
            let mark = if self.picked == Some(*like) { "> " } else { "" };
            let mut name = format!("{mark}{kind} ({species})");
            if like.regroup > 0 {
                name.push_str(&format!(" ({})", like.regroup));
            }
            let level = row_name(rules, strings, "UnitLevels", like.level);
            t.rows.push(vec![format!("{} x", all.len()), name, level]);
        }
        t
    }

    /// What the screen shows.
    pub fn content(&self, game: Game<'_>, strings: &Strings) -> ScreenContent {
        let mut c = ScreenContent::default();
        c.view.hide = HIDDEN.map(String::from).to_vec();
        c.view.top = TITLES.map(String::from).to_vec();
        for (rect, by) in MOVED {
            c.view.shift.insert(rect.into(), [by, 0.0]);
        }
        let Some(rules) = game.rules() else {
            return c;
        };
        let word = |key: &str, plain: &str| strings.get(key).unwrap_or(plain).trim().to_owned();
        let f = self.formation;
        let sizes = [
            ("GCSzDvsn", "Division"),
            ("GCSzCorp", "Corps"),
            ("GCSzArmy", "Army"),
        ];
        let chosen = [
            row_name(rules, strings, "UnitTypes", f.kind),
            sizes.get(f.level).map_or(String::new(), |s| word(s.0, s.1)),
            row_name(rules, strings, "UnitLevels", f.quality),
            match self.shown {
                Shown::All => word("TFALLRSV", "All Reserves"),
                Shown::Kind(k) => row_name(rules, strings, "UnitTypes", k),
                Shown::Delayed => word("TFDLAYBX", "Delay Box"),
            },
            self.species.map_or(word("ARMALLSP", "All Species"), |s| {
                row_name(rules, strings, "SpeciesModifier", s)
            }),
        ];
        let t = &mut c.view.texts;
        for ((_, panel, rect, [x, y]), words) in MENUS.iter().zip(chosen) {
            t.insert(format!("{panel}/{rect}@{x},{y}"), words);
        }
        let kept = self.rules(game, strings);
        // Each rule after its number (`TFRULEFM`, "Rule 1: "), as the
        // original's (cthis's screenshot).
        let numbered = kept.len() > 1;
        c.view.clip.extend(RULES.map(String::from));
        for (i, rect) in RULES.iter().enumerate() {
            let (mut words, kept) = kept.get(i).cloned().unwrap_or_default();
            if numbered && !words.is_empty() {
                let label = strings
                    .get("TFRULEFM")
                    .unwrap_or("Rule %ruleNum%: ")
                    .replace("%ruleNum%", &(i + 1).to_string());
                words = format!("{label}{words}");
            }
            t.insert((*rect).into(), words);
            if !kept {
                c.view.red.push((*rect).into());
            }
        }
        t.insert("NumUnitR/@83,1".into(), self.units.len().to_string());
        self.figures(game, strings, t);
        let force = Self::lines(game, &self.units);
        let waiting = Self::lines(game, &self.waiting(game));
        c.tables = vec![
            self.list(game, FORCE, &force, strings),
            self.list(game, WAITING, &waiting, strings),
        ];
        c
    }

    /// The picked unit's figures (`0x4b4d30`).
    fn figures(&self, game: Game<'_>, strings: &Strings, texts: &mut BTreeMap<String, String>) {
        let picked = self.picked.and_then(|like| {
            let mut all = game.pool().iter().flatten();
            all.find(|t| Like::of(t) == like)
        });
        unit_figures(game.state, game.viewer, picked, strings, texts);
    }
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

/// How many lines of a list its rect has room for.
fn fits(area: &Area) -> usize {
    use crate::main_screen::{LINE, TOP};
    ((area.size[1] - TOP) / LINE).floor() as usize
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
        };
        let mut all = vec![
            area(ORDERS, [0.0, 0.0], [200.0, 100.0], false),
            area(RESERVES, [300.0, 0.0], [200.0, 100.0], false),
            area(FORCE, [0.0, 200.0], [240.0, 200.0], false),
            area(WAITING, [300.0, 200.0], [240.0, 200.0], false),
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
        let game = Game {
            state: &state,
            viewer: me,
            queued: &[],
        };
        let all = areas();
        let strings = Strings::default();
        let mut w = Window::open(game, star, Goes::Planet(2));
        // It opens on a division, filled.
        assert!(!w.units.is_empty() && w.units.len() < corps);
        let press = |w: &mut Window, p, right| w.click(game, &all, p, right);
        // A corps needs more: the minimum is broken until it is built.
        press(&mut w, [67.0, 61.0], false);
        assert_eq!(w.formation.level, 1);
        let c = w.content(game, &strings);
        assert!(c.view.red.contains(&"TFRules0".to_owned()));
        assert_eq!(press(&mut w, middle(ACCEPT), false), Answer::Stay);
        press(&mut w, middle(AUTO_BUILD), false);
        // All the infantry; the armor joins only while there is room.
        assert_eq!(w.units.len(), corps);
        let c = w.content(game, &strings);
        assert!(!c.view.red.contains(&"TFRules0".to_owned()));
        assert_eq!(c.tables[0].rows.len(), 1);
        assert_eq!(c.tables[0].rows[0][0], format!("{corps} x"));
        // Out goes one infantry, in goes the armor.
        press(&mut w, [10.0, 210.0], true);
        press(&mut w, [310.0, 228.0], false);
        assert!(w.picked.is_some_and(|p| p.kind == unit::ARMOR));
        let c = w.content(game, &strings);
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
        w.step(game, Menu::ShownKind, true);
        assert_eq!(w.shown, Shown::Delayed);
        let c = w.content(game, &strings);
        assert!(c.tables[1].rows[0][1].ends_with("(3)"));
        assert_eq!(w.click(game, &all, [310.0, 210.0], true), Answer::Stay);
        assert_eq!(w.units.len(), 1);
        assert_eq!(w.click(game, &all, middle(CANCEL), false), Answer::Close);
    }

    #[test]
    fn a_transport_needs_ships_that_can_carry_the_force() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let star = state.empire(me).unwrap().home.unwrap().0 as usize;
        state.empires[1].troop_pool = vec![Some(soldier(unit::INFANTRY, 0)); 4];
        let game = Game {
            state: &state,
            viewer: me,
            queued: &[],
        };
        // No ships are free at the start.
        let mut w = Window::open(game, star, Goes::Transport);
        assert!(!w.units.is_empty());
        let rules = w.rules(game, &Strings::default());
        let kept: Vec<bool> = rules.iter().map(|r| r.1).collect();
        assert_eq!(kept, [true, true, true, true, false]);
        let accept = w.click(game, &areas(), middle(ACCEPT), false);
        assert_eq!(accept, Answer::Stay);
    }
}
