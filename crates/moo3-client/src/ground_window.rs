//! The ground battle window (GROUND COMBAT: PHASE 2): what the player's
//! side may use in this turn's battle for a planet, and its battle plan.
//!
//! The original opens `GroundCombat_Phase2_Panel` in the turn's combat
//! step, once the troops are down (`0x442d60`), and takes the orders at
//! READY (`0x441970`). The port asks before the turn ends: when the player
//! sends troops down, or clicks a planet they are already fighting over.
//! READY queues the plan ([`Command::GroundPlan`]) and the weapons
//! ([`Command::GroundWeapons`]). Without them the side draws its own.
//!
//! Once a battle is over the original plays its radio report in the same
//! window (`0x599f00`): the lines fill the pre-battle list one by one,
//! each with its voice. The port opens the window again after the turn,
//! for each ground battle the player fought ([`Window::after`]); READY
//! closes it.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x59ac70: Plays the ground battle's sounds one after another.

use crate::main_screen::{attack_of, planet_name, ScreenContent, Table};
use moo3_core::{EmpireId, StarId};
use moo3_data::rules::ground::{Intensity, PLANS, RACE_COLUMNS};
use moo3_sim::ground::{self, unit};
use moo3_sim::{Command, GameState};

pub const LAYOUT: &str = "GroundCombat_Phase2_Panel";
/// The OVERVIEW tab's panel and where it goes in the window.
pub const OVERVIEW: &str = "GroundCombat_Phase2Overview_Panel";
pub const OVERVIEW_AT: [f32; 2] = [0.0, 416.0];
pub const READY: &str = "ReadyBtR";
/// The map of the planet: the attacker's share of its regions is coloured
/// from the left, the defender's from the right (`0x43fda0`).
pub const MAP: &str = "MercatrR";
pub const MAP_PICTURE: &str = "pic_mercator";

const WEAPONS: &str = "WpnAuthR";
/// The weapon boxes, in [`Command::GroundWeapons`]' order: nuclear,
/// biological and chemical.
const WEAPON_BOXES: [&str; 3] = ["RBtnR001", "RBtnR003", "RBtnR002"];
const COLLATERAL: &str = "ClltDmgR";
/// The battle intensity's radio group has no name of its own.
const INTENSITY: &str = "EUINRect@13,61";
const PLAN: &str = "BttlPlnR";

/// The DETAILS tab's panel, in the overview's place.
pub const DETAILS: &str = "GroundCombat_Phase2Details_Panel";
/// The buttons that change tabs. The open tab's own is not shown.
const TO_DETAILS: &str = "Go2DtlsR";
const TO_OVERVIEW: &str = "Go2OvrvR";
/// The DETAILS tab's list of units, and how many rows it shows.
pub const UNIT_LIST: &str = "DtailRct";
const ROWS: usize = 6;
/// The picked unit's figures, how far they scroll, and by how much a
/// click scrolls them.
pub const FIGURES: &str = "UInfoRct";
const FIGURES_END: f32 = 157.0;
const FIGURES_STEP: f32 = 40.0;
/// How wide the lists' scroll bars are, at their right.
const BAR: f32 = 15.0;
/// The figures' rects (`0x4407b0`), with where each sits in its list; the
/// last three share their names with the pre-battle list.
const LINES: [(&str, f32); 17] = [
    ("TrpTypeR", 3.0),
    ("TrpRaceR", 17.0),
    ("XpLevelR", 32.0),
    ("InitiatR", 47.0),
    ("WeaponsR", 75.0),
    ("AttkStrR", 90.0),
    ("AccuracR", 105.0),
    ("NumAtksR", 119.0),
    ("ArmorTpR", 148.0),
    ("PersArmR", 163.0),
    ("ShieldTR", 178.0),
    ("EvadeVlR", 193.0),
    ("ArmrValR", 208.0),
    ("NumHitPR", 223.0),
    ("GravPrfR", 250.0),
    ("TerrPrfR", 265.0),
    ("BatFPrfR", 280.0),
];

/// Parts not drawn: the timer, and what does not fit the pre-battle list
/// without scrolling.
const HIDDEN: [&str; 3] = ["timerR", REPORT_RECT, "TrnsCntH"];
/// The pre-battle list's notes, which hold the radio report after the
/// battle, over the whole list's room; and the rest of the list, hidden
/// then.
const REPORT_RECT: &str = "MessgesR";
const REPORT_SIZE: [f32; 2] = [182.0, 231.0];
const PRE_BATTLE: [&str; 3] = ["GravPrfH", "TerrPrfH", "BatFPrfH"];
/// About how many of the list's letters fit across it.
const REPORT_CHARS: usize = 34;

/// `words` broken between words into lines of at most `width` letters
/// (a longer word alone on its line), joined by "/p".
fn wrap(words: &str, width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in words.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    lines.push(line);
    lines.join("/p")
}
/// Rects whose words are titles, at the top.
const TITLES: [&str; 7] = [
    WEAPONS, COLLATERAL, "UnitInfo", "PreBttlR", "GravPrfH", "TerrPrfH", "BatFPrfH",
];
/// How far the pre-battle lists move up to fit their panel.
const MOVED: [(&str, [f32; 2]); 4] = [
    ("GravPrfH", [0.0, -27.0]),
    ("TerrPrfH", [0.0, -32.0]),
    ("BatFPrfH", [0.0, -37.0]),
    ("EUINRect@119,0", [12.0, 0.0]),
];

/// Unit types as the overview lists them.
const UNITS: [&str; unit::COUNT] = crate::main_screen::UNIT_NAMES;

/// The window, open for one planet.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub star: usize,
    pub orbit: u8,
    /// The player attacks the planet; otherwise they hold it.
    pub attacking: bool,
    special: [bool; 3],
    collateral: u8,
    plan: u8,
    /// The DETAILS tab is open, not the OVERVIEW.
    details: bool,
    /// The first row its list shows.
    first: usize,
    /// The picked unit's row.
    picked: Option<usize>,
    /// How far the picked unit's figures are scrolled.
    scrolled: f32,
    /// After the battle: its radio report.
    report: Option<Report>,
}

/// A battle's radio report as it plays: its lines' tags and words, one
/// after another, each as long as its voice.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The attacker and the defender.
    pub empires: [EmpireId; 2],
    lines: Vec<(String, String)>,
    /// How many lines have started.
    heard: usize,
    /// Seconds since the report started, and when the line playing ends.
    time: f32,
    until: f32,
}

/// How long a line lasts without a voice to time it (`0x914358`, a
/// second).
pub const SILENT_LINE: f32 = 1.0;

impl Report {
    /// The report of `record` for `viewer`'s side; `None` when the viewer
    /// did not fight in it. Each line's words are its tag's string, or
    /// the tag itself (`0x599f00` falls back on it).
    pub fn new(
        record: &ground::GroundRecord,
        viewer: EmpireId,
        tables: &moo3_data::rules::radio::RadioTables,
        strings: &moo3_data::Strings,
    ) -> Option<Report> {
        let attacker = record.empires.iter().position(|&e| e == viewer)? == 0;
        let tags = moo3_sim::radio::report(record, attacker, tables);
        let lines = tags
            .into_iter()
            .map(|t| {
                let words = strings.get(&t).unwrap_or(&t).to_owned();
                (t, words)
            })
            .collect();
        Some(Report {
            empires: record.empires,
            lines,
            heard: 0,
            time: 0.0,
            until: 0.0,
        })
    }

    /// Move the report on by `dt` seconds. Returns the tags of the lines
    /// that start now, for their voices; `length` gives a voice's length
    /// in seconds, `None` for one that cannot be heard.
    pub fn advance(&mut self, dt: f32, length: impl Fn(&str) -> Option<f32>) -> Vec<String> {
        self.time += dt;
        let mut started = Vec::new();
        while self.heard < self.lines.len() && self.time >= self.until {
            let tag = &self.lines[self.heard].0;
            self.until += length(tag).unwrap_or(SILENT_LINE);
            started.push(tag.clone());
            self.heard += 1;
        }
        started
    }

    /// The words of the lines started so far.
    pub fn heard(&self) -> impl Iterator<Item = &str> {
        self.lines[..self.heard].iter().map(|l| l.1.as_str())
    }

    /// Every line has been heard to its end.
    pub fn over(&self) -> bool {
        self.heard == self.lines.len() && self.time >= self.until
    }
}

/// A row of the DETAILS tab's list: how deep it is in the tree, its words
/// and, for a unit, whose it is and the unit.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    depth: usize,
    words: String,
    unit: Option<(EmpireId, ground::Trooper)>,
}

/// Whether `viewer` has a ground battle to fight this turn for the planet
/// at `orbit` of `star`: as its attacker (`true`), with troops there or
/// ordered down, or as its owner (`false`).
pub fn battle(
    state: &GameState,
    star: usize,
    orbit: u8,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<bool> {
    let p = planet(state, star, orbit)?;
    let owner = p.owner?;
    if owner == viewer {
        let attacked = p.troops.iter().any(|f| f.empire != owner);
        return attacked.then_some(false);
    }
    let here = p.troops.iter().any(|f| f.empire == viewer);
    let landing = landings(star, orbit, queued).next().is_some();
    (here || landing).then_some(true)
}

fn planet(state: &GameState, star: usize, orbit: u8) -> Option<&moo3_sim::system::Planet> {
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    system.planets.iter().find(|p| p.orbit == orbit)
}

fn units(forces: &[&ground::GroundForce]) -> Vec<ground::Trooper> {
    forces
        .iter()
        .flat_map(|f| f.units.iter().copied())
        .collect()
}

/// The task forces ordered to land on the planet.
fn landings(
    star: usize,
    orbit: u8,
    queued: &[Command],
) -> impl Iterator<Item = moo3_core::TaskForceId> + '_ {
    queued
        .iter()
        .filter(|c| matches!(c, Command::LandTroops { .. }))
        .filter_map(attack_of)
        .filter(move |(_, s, o)| s.0 as usize == star && *o == orbit)
        .map(|(id, ..)| id)
}

/// The planet a ground battle order is for.
pub fn ordered(c: &Command) -> Option<(StarId, u8)> {
    match *c {
        Command::GroundPlan { star, orbit, .. } | Command::GroundWeapons { star, orbit, .. } => {
            Some((star, orbit))
        }
        _ => None,
    }
}

impl Window {
    /// Opens on the orders already queued for the planet, or as the
    /// original does: no special weapons, high collateral damage (the
    /// layout's choice) and the first plan. (The original starts on the
    /// plan the side drew, which the port does not know before the turn.)
    pub fn open(
        state: &GameState,
        star: usize,
        orbit: u8,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Option<Window> {
        let attacking = battle(state, star, orbit, viewer, queued)?;
        let mut w = Window {
            star,
            orbit,
            attacking,
            special: [false; 3],
            collateral: ground::HIGH_COLLATERAL,
            plan: 0,
            details: false,
            first: 0,
            picked: None,
            scrolled: 0.0,
            report: None,
        };
        w.plan = *w.plans(state, viewer, queued).first()?;
        let at = (StarId(star as u32), orbit);
        for c in queued.iter().filter(|c| ordered(c) == Some(at)) {
            match *c {
                Command::GroundPlan { plan, .. } => w.plan = plan,
                Command::GroundWeapons {
                    special,
                    collateral,
                    ..
                } => {
                    w.special = special;
                    w.collateral = collateral;
                }
                _ => {}
            }
        }
        Some(w)
    }

    /// The window again after a battle, playing its radio `report`.
    pub fn after(record: &ground::GroundRecord, viewer: EmpireId, report: Report) -> Window {
        let attacking = record.empires[0] == viewer;
        let plan = record.plans[usize::from(!attacking)];
        Window {
            star: record.star.0 as usize,
            orbit: record.orbit,
            attacking,
            special: [false; 3],
            collateral: ground::HIGH_COLLATERAL,
            plan: u8::try_from(plan).unwrap_or(0),
            details: false,
            first: 0,
            picked: None,
            scrolled: 0.0,
            report: Some(report),
        }
    }

    /// The radio report, once the battle is over.
    pub fn report(&self) -> Option<&Report> {
        self.report.as_ref()
    }

    pub fn report_mut(&mut self) -> Option<&mut Report> {
        self.report.as_mut()
    }

    /// The player's forces in the battle: on the planet, and aboard the
    /// task forces ordered to land.
    fn our_forces<'a>(
        &self,
        state: &'a GameState,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Vec<&'a ground::GroundForce> {
        let mut all = self.on_planet(state, viewer);
        if self.attacking {
            for id in landings(self.star, self.orbit, queued) {
                let tf = state.fleets.task_forces.iter().find(|t| t.id == id);
                all.extend(tf.iter().flat_map(|t| &t.troops));
            }
        }
        all
    }

    fn ours(
        &self,
        state: &GameState,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Vec<ground::Trooper> {
        units(&self.our_forces(state, viewer, queued))
    }

    /// The other side's forces, once the two have met on the planet;
    /// before that the player does not know them.
    fn their_forces<'a>(
        &self,
        state: &'a GameState,
        viewer: EmpireId,
    ) -> Option<Vec<&'a ground::GroundForce>> {
        let met = planet(state, self.star, self.orbit)
            .is_some_and(|p| !self.attacking || p.troops.iter().any(|f| f.empire == viewer));
        let them = self.enemy(state).filter(|_| met)?;
        Some(self.on_planet(state, them))
    }

    fn theirs(&self, state: &GameState, viewer: EmpireId) -> Option<Vec<ground::Trooper>> {
        self.their_forces(state, viewer).map(|f| units(&f))
    }

    fn on_planet<'a>(
        &self,
        state: &'a GameState,
        empire: EmpireId,
    ) -> Vec<&'a ground::GroundForce> {
        let forces = planet(state, self.star, self.orbit).map_or(&[][..], |p| &p.troops[..]);
        forces.iter().filter(|f| f.empire == empire).collect()
    }

    /// The other side: the planet's owner, or the empire whose troops
    /// attack the player's planet (the last to land, as the battle has it).
    fn enemy(&self, state: &GameState) -> Option<EmpireId> {
        if let Some(r) = &self.report {
            return Some(r.empires[usize::from(self.attacking)]);
        }
        let p = planet(state, self.star, self.orbit)?;
        if self.attacking {
            return p.owner;
        }
        let mut last = p.troops.iter().rev().map(|f| f.empire);
        last.find(|&e| Some(e) != p.owner)
    }

    /// The attacker and the defender.
    pub fn sides(&self, state: &GameState, viewer: EmpireId) -> [Option<EmpireId>; 2] {
        let them = self.enemy(state);
        if self.attacking {
            [Some(viewer), them]
        } else {
            [them, Some(viewer)]
        }
    }

    /// The plans the side may choose (`0x5997a0`): vertical ones only with
    /// a unit that can make them.
    fn plans(&self, state: &GameState, viewer: EmpireId, queued: &[Command]) -> Vec<u8> {
        let Some(races) = state.races.as_ref() else {
            return Vec::new();
        };
        let units = self.ours(state, viewer, queued);
        let rows: Vec<ground::UnitRows> = units.iter().map(|t| t.rows).collect();
        let gear = ground::gear_of(&ground::equipment(state), viewer);
        let vertical = ground::makeup(&races.ground, &rows, gear.as_ref()).vertical;
        (0..PLANS.len())
            .filter(|&p| ground::plan_allowed(p, self.attacking))
            .filter(|&p| {
                let limits = races.ground.plan_limits.get(p);
                vertical || !limits.is_some_and(|l| l.vertical)
            })
            .filter_map(|p| u8::try_from(p).ok())
            .collect()
    }

    fn siege<'a>(&self, state: &'a GameState) -> Option<&'a ground::Siege> {
        let star = StarId(self.star as u32);
        let mut all = state.ground.sieges.iter();
        all.find(|s| s.star == star && s.orbit == self.orbit)
    }

    /// The attacker's share of the planet's regions, from 0 to 1.
    pub fn attacker_share(&self, state: &GameState, viewer: EmpireId) -> f32 {
        let [attacker, _] = self.sides(state, viewer);
        let system = state.galaxy.systems.get(self.star).and_then(Option::as_ref);
        let planet = system.and_then(|s| s.planets.iter().find(|p| p.orbit == self.orbit));
        let Some(regions) = planet.map(|p| &p.body.regions) else {
            return 0.0;
        };
        let taken = regions.iter().filter(|r| r.holder.is_some());
        let taken = taken.filter(|r| r.holder == attacker);
        taken.count() as f32 / regions.len().max(1) as f32
    }

    /// A click on the window's rect `rect`, inside the panel `group`
    /// ([`group_at`]). A right click steps the plan back. READY gives the
    /// orders, and the window should close.
    pub fn click(
        &mut self,
        (group, rect): (&str, &str),
        right: bool,
        state: &GameState,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Option<[Command; 2]> {
        // After the battle only the tabs change; READY closes the window
        // ([`Window::closes`]).
        if self.report.is_some() {
            if rect == TO_DETAILS || rect == TO_OVERVIEW {
                self.details = rect == TO_DETAILS;
            }
            return None;
        }
        if rect == READY {
            let (star, orbit) = (StarId(self.star as u32), self.orbit);
            return Some([
                Command::GroundPlan {
                    star,
                    orbit,
                    plan: self.plan,
                },
                Command::GroundWeapons {
                    star,
                    orbit,
                    special: self.special,
                    collateral: self.collateral,
                },
            ]);
        }
        if rect == TO_DETAILS || rect == TO_OVERVIEW {
            self.details = rect == TO_DETAILS;
        }
        if rect == PLAN {
            let all = self.plans(state, viewer, queued);
            let i = all.iter().position(|&p| p == self.plan).unwrap_or(0);
            if let Some(&p) = all.get(crate::main_screen::next_offer(i, all.len(), right)) {
                self.plan = p;
            }
        }
        if group == WEAPONS {
            if let Some(i) = WEAPON_BOXES.iter().position(|b| *b == rect) {
                self.special[i] = !self.special[i];
            }
        }
        if group == COLLATERAL {
            // The buttons are numbered from 1, low to high.
            let n = rect.strip_prefix("RBtnR").and_then(|n| n.parse().ok());
            if let Some(n @ 1..=3) = n {
                self.collateral = n - 1;
            }
        }
        None
    }

    /// Whether a click on `rect` closes the window without orders: READY,
    /// once the battle is over.
    pub fn closes(&self, rect: &str) -> bool {
        self.report.is_some() && rect == READY
    }

    /// The open tab's panel.
    pub fn panel(&self) -> &'static str {
        if self.details {
            DETAILS
        } else {
            OVERVIEW
        }
    }

    /// A click at `p` in one of the window's two lists ([`UNIT_LIST`] and
    /// [`FIGURES`]), `p` and `size` from the list's corner: on its scroll
    /// bar, whose halves scroll up and down, or on a unit, to pick it.
    pub fn list_click(
        &mut self,
        list: &str,
        p: [f32; 2],
        size: [f32; 2],
        state: &GameState,
        viewer: EmpireId,
        queued: &[Command],
    ) {
        let down = p[1] >= size[1] / 2.0;
        let bar = p[0] >= size[0] - BAR;
        if list == FIGURES {
            if bar {
                let by = if down { FIGURES_STEP } else { -FIGURES_STEP };
                self.scrolled = (self.scrolled + by).clamp(0.0, FIGURES_END);
            }
            return;
        }
        if !self.details {
            return;
        }
        let rows = self.rows(state, viewer, &moo3_data::Strings::default(), queued);
        if bar {
            let last = rows.len().saturating_sub(ROWS);
            self.first = if down {
                (self.first + ROWS / 2).min(last)
            } else {
                self.first.saturating_sub(ROWS / 2)
            };
            return;
        }
        let row = ((p[1] - crate::main_screen::TOP) / crate::main_screen::LINE).floor();
        if row < 0.0 || row as usize >= ROWS {
            return;
        }
        let row = self.first + row as usize;
        if rows.get(row).is_some_and(|r| r.unit.is_some()) {
            self.picked = Some(row);
            crate::screen::set_pressed(crate::screen::LIST_PICK);
        }
    }

    /// The order of battle: each side's forces and their units
    /// (`0x440ef0`), each named after its type and number.
    fn rows(
        &self,
        state: &GameState,
        viewer: EmpireId,
        strings: &moo3_data::Strings,
        queued: &[Command],
    ) -> Vec<Row> {
        let row = |depth, words: &str| Row {
            depth,
            words: words.to_owned(),
            unit: None,
        };
        let word = |key: &str, plain: &str| strings.get(key).unwrap_or(plain).trim().to_owned();
        let mut out = vec![row(0, &word("GRCORBTL", "ORDER OF BATTLE"))];
        let ours = self.our_forces(state, viewer, queued);
        let theirs = self.their_forces(state, viewer);
        for (title, forces) in [
            (word("GRCOURS_", "OURS:"), Some(ours)),
            (word("GRCTHEIR", "THEIRS:"), theirs),
        ] {
            out.push(row(0, &title));
            let Some(forces) = forces else {
                out.push(row(1, "?"));
                continue;
            };
            for (n, force) in forces.iter().enumerate() {
                let kind = ["Division", "Corps", "Army"].get(usize::from(force.kind));
                let kind = kind.copied().unwrap_or("Force");
                out.push(row(1, &format!("{kind} {}", n + 1)));
                let mut numbers = [0usize; unit::COUNT];
                for u in &force.units {
                    let name = UNITS.get(u.rows.kind).copied().unwrap_or_default();
                    let number = numbers.get_mut(u.rows.kind).map_or(0, |n| {
                        *n += 1;
                        *n
                    });
                    out.push(Row {
                        depth: 2,
                        words: format!("{name} {number}"),
                        unit: Some((force.empire, *u)),
                    });
                }
            }
        }
        out
    }

    /// The DETAILS tab's list.
    fn details(&self, rows: &[Row]) -> Table {
        let mut list = Table::new(UNIT_LIST, &[0, 60, 120], &[]);
        for (i, r) in rows.iter().enumerate().skip(self.first).take(ROWS) {
            let mut cells = vec![String::new(); r.depth];
            if self.picked == Some(i) {
                if let Some(mark) = cells.last_mut() {
                    ">".clone_into(mark);
                }
            }
            cells.push(r.words.clone());
            list.rows.push(cells);
        }
        list
    }

    /// The picked unit's figures (`0x4407b0`), in [`LINES`]' order. The
    /// stats are its own ones, before the battlefield (`0x59e690`).
    fn figures(
        state: &GameState,
        (empire, u): (EmpireId, ground::Trooper),
        strings: &moo3_data::Strings,
    ) -> Option<[String; 17]> {
        use moo3_data::rules::ground::stat as s;
        let races = state.races.as_ref()?;
        let rules = &races.ground;
        let gear = state
            .empire(empire)
            .map(|e| e.tech.gear(&races.research))
            .unwrap_or_default();
        // A row's string or, where it has none, its name in the table.
        let name = |table: &str, row: usize| {
            let row = rules.table(table).and_then(|t| t.rows.get(row));
            row.map_or(String::new(), |r| {
                strings.get(&r.tag).unwrap_or(&r.name).to_owned()
            })
        };
        let n = |stat| ground::base_stat(rules, &u.rows, Some(&gear), stat).to_string();
        let [gravity, terrain, field] =
            favourites(rules.race_modifiers[0].get(u.rows.species)).map(String::from);
        Some([
            name("UnitTypes", u.rows.kind),
            name("SpeciesModifier", u.rows.species),
            name("UnitLevels", u.rows.level),
            n(s::INITIATIVE),
            name("Weapons", gear.weapon),
            n(s::ATTACK_STRENGTH),
            n(s::ACCURACY),
            n(s::ATTACKS),
            name("Armor Material", gear.armor_material),
            name("Armor Level", gear.armor_level),
            name("Combat Shields", gear.shield),
            n(s::EVADE),
            n(s::ARMOR),
            u.hits_left(rules, Some(&gear)).to_string(),
            gravity,
            terrain,
            field,
        ])
    }

    /// What the window shows, then the open tab's panel ([`Window::panel`]).
    /// `races` are the races' names by their place in the race list.
    pub fn content(
        &self,
        state: &GameState,
        viewer: EmpireId,
        races: &[String],
        strings: &moo3_data::Strings,
        queued: &[Command],
    ) -> [ScreenContent; 2] {
        let mut c = ScreenContent::default();
        c.view.hide = HIDDEN.map(String::from).to_vec();
        let (own, other) = if self.details {
            (TO_DETAILS, TO_OVERVIEW)
        } else {
            (TO_OVERVIEW, TO_DETAILS)
        };
        c.view.hide.push(own.into());
        c.view.buttons.insert(other.into(), 0);
        let rows = self.rows(state, viewer, strings, queued);
        let picked = self.picked.and_then(|i| rows.get(i)?.unit);
        let figures = picked.and_then(|u| Window::figures(state, u, strings));
        let figures = figures.unwrap_or_default();
        for ((rect, y), words) in LINES.into_iter().zip(figures) {
            let rect = format!("{rect}@6,{y}");
            c.view.texts.insert(format!("{rect}#2"), words);
            c.view.shift.insert(rect.clone(), [0.0, -self.scrolled]);
            // Only whole lines are drawn.
            if !(0.0..=127.0).contains(&(y - self.scrolled)) {
                c.view.hide.push(rect);
            }
        }
        c.view.top = TITLES.map(String::from).to_vec();
        c.view.top.push(other.into());
        for (rect, by) in MOVED {
            c.view.shift.insert(rect.into(), by);
        }
        let name = |e: Option<EmpireId>| {
            let e = e.and_then(|e| state.empire(e));
            e.map(|e| e.name.clone()).unwrap_or_default()
        };
        let [attacker, defender] = self.sides(state, viewer);
        let rules = state.races.as_ref().map(|r| &r.ground);
        let plan = usize::from(self.plan);
        let t = &mut c.view.texts;
        let system = state.galaxy.systems.get(self.star).and_then(Option::as_ref);
        let index = system.and_then(|s| s.planets.iter().position(|p| p.orbit == self.orbit));
        if let Some(i) = index {
            let label = strings.get("GRCPLNET").unwrap_or("PLANET:").trim_end();
            let name = planet_name(state, self.star, i);
            t.insert("PlntNmeR".into(), format!("{label} {name}"));
            t.insert("PlntNmeR#2".into(), String::new());
        }
        t.insert("AttkingR".into(), name(attacker));
        t.insert("DefdingR".into(), name(defender));
        t.insert("AttackrR#2".into(), name(attacker));
        let race = attacker
            .and_then(|e| state.empire(e))
            .and_then(|e| races.get(usize::from(e.race)));
        t.insert(
            "DomRaceR/EUINRect@119,0".into(),
            race.cloned().unwrap_or_default(),
        );
        // The original falls back on the plan's code where its tag has no
        // string.
        let tag = rules.and_then(|r| r.plan_tags.get(plan));
        let words = tag.and_then(|k| strings.get(k));
        let code = PLANS.get(plan).copied().unwrap_or_default();
        t.insert(PLAN.into(), words.unwrap_or(code).to_owned());
        // What each side's people fight best on (`0x5958d0`, `0x595960`,
        // `0x5959f0`).
        let them = self.enemy(state);
        for (side, at) in [(Some(viewer), "@0,16#2"), (them, "@0,32#2")] {
            let liked = side.map_or([""; 3], |e| preferences(state, e));
            for (rect, word) in ["GravPrfR", "TerrPrfR", "BatFPrfR"].iter().zip(liked) {
                t.insert(format!("{rect}{at}"), word.to_owned());
            }
        }
        // The original counts the turns at the end of the pre-battle list.
        if let Some(n) = self.siege(state).map(|s| s.turns).filter(|&n| n > 0) {
            let title = strings.get("GRCPHSE2").unwrap_or("GROUND COMBAT: PHASE 2");
            t.insert("Header".into(), format!("{title}/pTurns contested: {n}"));
        }
        // After the battle its report takes the pre-battle list's place.
        if let Some(r) = &self.report {
            c.view.hide.retain(|h| h != REPORT_RECT);
            c.view.hide.extend(PRE_BATTLE.map(String::from));
            c.view.sizes.insert(REPORT_RECT.into(), REPORT_SIZE);
            // The list's style does not wrap, so the port breaks the lines
            // itself; lines with no words (`BLANK`) take no room.
            let lines: Vec<String> = r
                .heard()
                .filter(|l| !l.trim().is_empty())
                .map(|l| wrap(l, REPORT_CHARS))
                .collect();
            t.insert(REPORT_RECT.into(), lines.join("/p"));
            t.insert(format!("{REPORT_RECT}#2"), String::new());
        }
        for (b, on) in WEAPON_BOXES.iter().zip(self.special) {
            c.view.checks.insert(format!("{WEAPONS}/{b}"), on);
        }
        let radio = &mut c.view.radio;
        radio.insert(COLLATERAL.into(), usize::from(self.collateral));
        // The plan sets the intensity. One that leaves it open has it
        // rolled, whatever the original's buttons say (its bug 67), so
        // neither lights.
        let intensity = rules.and_then(|r| r.plan_limits.get(plan));
        match intensity.map(|l| l.intensity) {
            Some(Intensity::High) => radio.insert(INTENSITY.into(), 1),
            Some(Intensity::Low) => radio.insert(INTENSITY.into(), 0),
            Some(Intensity::Either) | None => None,
        };
        let mut panel = ScreenContent::default();
        if self.details {
            // The list draws its own heading, which scrolls with it.
            panel.view.hide.push("DtailLst".into());
            panel.tables.push(self.details(&rows));
        } else {
            let list = self.unit_list(state, viewer, strings, queued);
            panel.tables.push(list);
        }
        [c, panel]
    }

    /// How many of each type of unit the two sides have.
    fn unit_list(
        &self,
        state: &GameState,
        viewer: EmpireId,
        strings: &moo3_data::Strings,
        queued: &[Command],
    ) -> Table {
        let word = |key: &str, plain: &str| {
            let w = strings.get(key).unwrap_or(plain);
            w.trim_end_matches([' ', ':']).to_owned()
        };
        let (ours, theirs) = (word("GRCOURS_", "OURS"), word("GRCTHEIR", "THEIRS"));
        let mut list = Table::new("OvrvwRct", &[0, 320, 640], &["", &ours, &theirs]);
        let count = |units: Vec<ground::Trooper>| {
            let mut n = [0usize; unit::COUNT];
            for u in units {
                if let Some(n) = n.get_mut(u.rows.kind) {
                    *n += 1;
                }
            }
            n
        };
        let ours = count(self.ours(state, viewer, queued));
        let theirs = self.theirs(state, viewer).map(count);
        for (i, (kind, a)) in UNITS.iter().zip(ours).enumerate() {
            let b = theirs.map(|n| n[i]);
            if a + b.unwrap_or(0) > 0 {
                let b = b.map_or("?".to_owned(), |b| b.to_string());
                list.rows.push(vec![(*kind).to_owned(), a.to_string(), b]);
            }
        }
        list
    }
}

/// The gravity, terrain and battlefield an empire's race fights best on.
/// Ratings run from 0, the best; the first wins a tie.
fn preferences(state: &GameState, e: EmpireId) -> [&'static str; 3] {
    let row = state.races.as_ref().and_then(|races| {
        let e = state.empire(e)?;
        let species = races.race_for(e.id, e.race)?.race.species;
        let species = usize::try_from(species).ok()?;
        races.ground.race_modifiers[0].get(species)
    });
    favourites(row)
}

/// The gravity, terrain and battlefield a `RaceModifiers` row rates best.
pub(crate) fn favourites(row: Option<&[i64; RACE_COLUMNS.len()]>) -> [&'static str; 3] {
    let Some(row) = row else {
        return [""; 3];
    };
    let best = |cols: std::ops::Range<usize>| cols.min_by_key(|&c| row[c]).unwrap_or(0);
    let field = usize::try_from(row[5]).unwrap_or(0);
    [best(0..5), best(10..13), field].map(|c| RACE_COLUMNS.get(c).copied().unwrap_or_default())
}

/// The weapon or collateral panel around the point `p`, by name.
pub fn group_at(areas: &[crate::screen::Area], p: [f32; 2]) -> &'static str {
    let inside = |n: &str| areas.iter().any(|a| a.name == n && a.contains(p));
    [WEAPONS, COLLATERAL]
        .into_iter()
        .find(|n| inside(n))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A made-up battle between empires 1 and 2 that the attacker won
    /// outright, and report tables whose every cell is its own tag.
    fn reported() -> (ground::GroundRecord, moo3_data::rules::radio::RadioTables) {
        use moo3_data::rules::radio::{RadioTables, Tags};
        let tags = |name: &str, rows: usize, columns: usize| Tags {
            columns,
            rows: (0..rows)
                .map(|r| (0..columns).map(|c| format!("{name}{r}{c}")).collect())
                .collect(),
        };
        let tables = RadioTables {
            intro: tags("I", 6, 2),
            win_lose_draw: tags("W", 6, 3),
            by_unit_type: tags("U", 10, 6),
            by_species: tags("S", 15, 4),
            listener_plan: tags("L", 22, 4),
            opponent_plan: tags("O", 22, 2),
            events: tags("E", 6, 6),
            results: tags("R", 5, 6),
        };
        let record = ground::GroundRecord {
            star: StarId(3),
            orbit: 1,
            empires: [EmpireId(1), EmpireId(2)],
            plans: [2, 25],
            result: ground::CONQUERED,
            tallies: [ground::Tally::default(); 2],
            strength: [50, 0],
            rating: [3, 3],
            battleground: [1, 1],
            species: [0, 1],
            value: 0,
            rng: moo3_core::rng::GameRng::new(5),
        };
        (record, tables)
    }

    #[test]
    fn long_lines_are_broken_between_words() {
        assert_eq!(wrap("We go in, sir.", 36), "We go in, sir.");
        assert_eq!(wrap("one two three four", 9), "one two/pthree/pfour");
        assert_eq!(wrap("unbreakable word", 5), "unbreakable/pword");
    }

    #[test]
    fn a_report_plays_a_line_at_a_time() {
        let (record, tables) = reported();
        // The first line has words; the others show their tags.
        let tags = moo3_sim::radio::report(&record, true, &tables);
        let first = tags[0].clone();
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::strings::StringTable::parse_str(
            "wsRadioShow.txt",
            &format!("\\*{first} We go in, sir."),
        ));
        // Empire 3 was not there.
        assert!(Report::new(&record, EmpireId(3), &tables, &strings).is_none());
        let mut r = Report::new(&record, EmpireId(1), &tables, &strings).unwrap();
        assert_eq!(r.heard().count(), 0);
        // The first line starts at once; its voice lasts two seconds.
        let long = |t: &str| (t == first).then_some(2.0);
        assert_eq!(r.advance(0.0, long), std::slice::from_ref(&first));
        assert_eq!(r.heard().collect::<Vec<_>>(), ["We go in, sir."]);
        assert!(r.advance(1.9, long).is_empty());
        // Then the next; a line with no voice lasts a second.
        let next = r.advance(0.1, long);
        assert_eq!(next.len(), 1);
        assert_eq!(next, [tags[1].clone()]);
        assert_eq!(r.heard().nth(1), Some(tags[1].as_str()));
        // Seven lines: four more by six seconds, the last at seven, and
        // over a second later.
        assert_eq!(r.advance(4.0, long).len(), 4);
        assert_eq!(r.advance(1.0, long).len(), 1);
        assert!(!r.over());
        assert!(r.advance(1.0, long).is_empty() && r.over());
        // The attacker's conquest ends the report.
        assert!(r.heard().last().unwrap().starts_with("R4"));
    }

    #[test]
    fn after_the_battle_the_window_shows_its_report() {
        let (record, tables) = reported();
        let strings = moo3_data::Strings::default();
        let me = EmpireId(2);
        let mut r = Report::new(&record, me, &tables, &strings).unwrap();
        r.advance(0.0, |_| None);
        r.advance(1.0, |_| None);
        let mut w = Window::after(&record, me, r);
        assert!(!w.attacking);
        assert_eq!(usize::from(w.plan), 25);
        let setups = [0, 1].map(|i| moo3_sim::EmpireSetup {
            name: format!("E{i}"),
            controller: moo3_sim::Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let state = GameState::with_empires(5, &Default::default(), &setups);
        assert_eq!(w.sides(&state, me), [Some(EmpireId(1)), Some(me)]);
        let [c, _] = w.content(&state, me, &[], &strings, &[]);
        // The defender's two lines so far, in the pre-battle list's place.
        let tags = moo3_sim::radio::report(&record, false, &tables);
        let shown = |t: &str| wrap(t, REPORT_CHARS);
        let both = format!("{}/p{}", shown(&tags[0]), shown(&tags[1]));
        assert_eq!(c.view.texts[REPORT_RECT], both);
        assert_eq!(w.report().map(|r| r.heard().count()), Some(2));
        assert!(!c.view.hide.iter().any(|h| h == REPORT_RECT));
        assert!(c.view.hide.iter().any(|h| h == "GravPrfH"));
        // Only the tabs answer; READY closes it without orders.
        assert_eq!(w.click(("", PLAN), false, &state, me, &[]), None);
        assert_eq!(usize::from(w.plan), 25);
        assert!(w.closes(READY) && !w.closes(PLAN));
    }

    #[test]
    fn the_window_orders_a_landings_weapons_and_plan() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (me, them) = (EmpireId(1), EmpireId(2));
        let star = state.empire(them).unwrap().home.unwrap();
        let at = star.0 as usize;
        let planets = &state.galaxy.systems[at].as_ref().unwrap().planets;
        let orbit = planets
            .iter()
            .find(|p| p.owner == Some(them))
            .unwrap()
            .orbit;
        let soldier = ground::Trooper {
            rows: ground::UnitRows {
                kind: unit::INFANTRY,
                ..Default::default()
            },
            ..Default::default()
        };
        let force = |empire, n| ground::GroundForce {
            empire,
            units: vec![soldier; n],
            breaking: false,
            kind: 0,
            fought: false,
            name: String::new(),
        };
        let fleets = &mut state.fleets.task_forces;
        let tf = fleets.iter_mut().find(|t| t.owner == me).unwrap();
        tf.star = star;
        tf.troops = vec![force(me, 3)];
        let task_force = tf.id;
        // No battle before the landing is ordered.
        assert_eq!(Window::open(&state, at, orbit, me, &[]), None);
        assert_eq!(battle(&state, at, orbit, them, &[]), None);
        let queued = vec![Command::LandTroops {
            task_force,
            star,
            orbit,
        }];
        let mut w = Window::open(&state, at, orbit, me, &queued).unwrap();
        assert!(w.attacking);
        assert_eq!(w.sides(&state, me), [Some(me), Some(them)]);
        // Infantry cannot drop from orbit, so plan 3 is left out.
        let plans = w.plans(&state, me, &queued);
        assert!(plans.len() == 20 && !plans.contains(&3));
        let strings = moo3_data::Strings::default();
        let [c, o] = w.content(&state, me, &[], &strings, &queued);
        assert_eq!(c.view.radio["ClltDmgR"], 2);
        assert!(!c.view.checks["WpnAuthR/RBtnR001"]);
        assert!(!c.view.texts["GravPrfR@0,32#2"].is_empty());
        // Our units only: theirs are not known yet.
        assert_eq!(o.tables[0].rows, [["Infantry", "3", "?"]]);
        assert_eq!(w.attacker_share(&state, me), 0.0);
        let mut press = |group, rect| w.click((group, rect), false, &state, me, &queued);
        assert_eq!(press("WpnAuthR", "RBtnR002"), None);
        assert_eq!(press("ClltDmgR", "RBtnR001"), None);
        assert_eq!(press("", "BttlPlnR"), None);
        let orders = press("", READY).unwrap();
        assert_eq!(
            orders,
            [
                Command::GroundPlan {
                    star,
                    orbit,
                    plan: 4
                },
                Command::GroundWeapons {
                    star,
                    orbit,
                    special: [false, false, true],
                    collateral: 0
                }
            ]
        );
        // Opened again, it shows what was ordered.
        let mut all = queued.clone();
        all.extend(orders);
        assert_eq!(Window::open(&state, at, orbit, me, &all).unwrap(), w);
        // Once our troops are down there, the owner has a battle too.
        let planets = &mut state.galaxy.systems[at].as_mut().unwrap().planets;
        let p = planets.iter_mut().find(|p| p.orbit == orbit).unwrap();
        p.troops = vec![force(them, 1), force(me, 2)];
        let d = Window::open(&state, at, orbit, them, &[]).unwrap();
        assert!(!d.attacking);
        assert_eq!(d.sides(&state, them), [Some(me), Some(them)]);
        assert_eq!(d.plan, 25);
        let [_, o] = w.content(&state, me, &[], &strings, &[]);
        assert_eq!(o.tables[0].rows, [["Infantry", "2", "1"]]);
        // The DETAILS tab lists the units one by one and gives the picked
        // one's figures.
        let mut d = d;
        assert_eq!(d.panel(), OVERVIEW);
        let pressed = d.click(("", "Go2DtlsR"), false, &state, them, &[]);
        assert_eq!((pressed, d.panel()), (None, DETAILS));
        let [c, o] = d.content(&state, them, &[], &strings, &[]);
        let words = |t: &Table| -> Vec<String> {
            let last = |r: &Vec<String>| r.last().unwrap().clone();
            t.rows.iter().map(last).collect()
        };
        assert_eq!(
            words(&o.tables[0]),
            [
                "ORDER OF BATTLE",
                "OURS:",
                "Division 1",
                "Infantry 1",
                "THEIRS:",
                "Division 1"
            ]
        );
        assert_eq!(c.view.texts["TrpTypeR@6,3#2"], "");
        let size = [263.0, 129.0];
        let at = |d: &mut Window, list, p| d.list_click(list, p, size, &state, them, &[]);
        // A force cannot be picked; a unit can.
        at(&mut d, UNIT_LIST, [50.0, 45.0]);
        assert_eq!(d.picked, None);
        at(&mut d, UNIT_LIST, [50.0, 63.0]);
        assert_eq!(d.picked, Some(3));
        let [c, _] = d.content(&state, them, &[], &strings, &[]);
        assert!(!c.view.texts["TrpTypeR@6,3#2"].is_empty());
        assert!(!c.view.texts["NumHitPR@6,223#2"].is_empty());
        assert!(c.view.hide.contains(&"BatFPrfR@6,280".to_owned()));
        // Both lists scroll to their ends.
        for _ in 0..5 {
            at(&mut d, UNIT_LIST, [255.0, 120.0]);
            at(&mut d, FIGURES, [255.0, 120.0]);
        }
        let [c, o] = d.content(&state, them, &[], &strings, &[]);
        assert_eq!(words(&o.tables[0]).last().unwrap(), "Infantry 2");
        assert!(!c.view.hide.contains(&"BatFPrfR@6,280".to_owned()));
        assert!(c.view.hide.contains(&"TrpTypeR@6,3".to_owned()));
    }
}
