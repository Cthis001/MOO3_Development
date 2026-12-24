//! The ground battle window (GROUND COMBAT: PHASE 2): what the player's
//! side may use in this turn's battle for a planet, and its battle plan.
//!
//! The original opens `GroundCombat_Phase2_Panel` in the turn's combat
//! step, once the troops are down, for a battle the player leads
//! (`0x442d60`; [`crate::invasion`]), and takes the orders at READY
//! (`0x441970`): the plan ([`Command::GroundPlan`]) and the weapons
//! ([`Command::GroundWeapons`]). The port has played the turn by then, with
//! the side's own drawn orders, and plays it again with these.
//!
//! Once the battle is over the original plays its radio report in the same
//! window (`0x599f00`): the lines fill the pre-battle list one by one,
//! each with its voice ([`Window::fought`]). DONE closes it.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x59ac70: Plays the ground battle's sounds one after another.

use crate::main_screen::{planet_name, ScreenContent, Table};
use crate::mixer::Cue;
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
pub const PLAN: &str = "BttlPlnR";

/// The DETAILS tab's panel, in the overview's place.
pub const DETAILS: &str = "GroundCombat_Phase2Details_Panel";
/// The buttons that change tabs. The open tab's own is not shown.
const TO_DETAILS: &str = "Go2DtlsR";
const TO_OVERVIEW: &str = "Go2OvrvR";
/// The DETAILS tab's list of units, and how many rows it shows.
pub const UNIT_LIST: &str = "DtailRct";
const ROWS: usize = 6;
/// The OVERVIEW tab's list, and its heading and each line of it, with where
/// their layouts have them and how high they are.
pub const OVERVIEW_LIST: &str = "OvrvwRct";
const OVERVIEW_HEADER: (&str, [f32; 2], f32) =
    ("GroundCombat_Phase2Overview_Header", [48.0, 37.0], 28.0);
const OVERVIEW_LINE: (&str, [f32; 2], f32) =
    ("GroundCombat_Phase2Overview_Template", [100.0, 100.0], 17.0);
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
    /// The rows whose own are folded away, by their place in the whole
    /// tree.
    folded: std::collections::BTreeSet<usize>,
    /// The first row the OVERVIEW tab's list shows.
    first_kind: usize,
    /// The picked unit, by its place in the whole tree.
    picked: Option<usize>,
    /// How far the picked unit's figures are scrolled.
    scrolled: f32,
    /// After the battle: its radio report.
    report: Option<Report>,
    /// READY has given the orders, and the turn is being played again.
    sent: bool,
    /// The battle, as the turn was played last.
    battle: ground::GroundRecord,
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

/// Whether `viewer` fights on the ground of the planet at `orbit` of
/// `star`: with troops there, or as its owner against another's.
pub fn battle(state: &GameState, star: usize, orbit: u8, viewer: EmpireId) -> bool {
    planet(state, star, orbit).is_some_and(|p| {
        let there = |mine: bool| p.troops.iter().any(|f| (f.empire == viewer) == mine);
        p.owner.is_some_and(|o| there(o != viewer))
    })
}

fn planet(state: &GameState, star: usize, orbit: u8) -> Option<&moo3_sim::system::Planet> {
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    system.planets.iter().find(|p| p.orbit == orbit)
}

/// A battle plan's name. The original falls back on the plan's code where
/// its tag has no string.
fn plan_words(state: &GameState, plan: u8, strings: &moo3_data::Strings) -> String {
    let plan = usize::from(plan);
    let rules = state.races.as_ref().map(|r| &r.ground);
    let tag = rules.and_then(|r| r.plan_tags.get(plan));
    let code = PLANS.get(plan).copied().unwrap_or_default();
    let words = tag.and_then(|k| strings.get(k));
    words.unwrap_or(code).to_owned()
}

fn units(forces: &[&ground::GroundForce]) -> Vec<ground::Trooper> {
    forces
        .iter()
        .flat_map(|f| f.units.iter().copied())
        .collect()
}

impl Window {
    /// Opens for `viewer` to lead their side of `battle`, as the original
    /// does: no special weapons, high collateral damage (the layout's
    /// choice) and the plan the side drew.
    pub fn open(battle: &ground::GroundRecord, viewer: EmpireId) -> Window {
        let attacking = battle.empires[0] == viewer;
        let plan = battle.plans[usize::from(!attacking)];
        Window {
            star: battle.star.0 as usize,
            orbit: battle.orbit,
            attacking,
            special: [false; 3],
            collateral: ground::HIGH_COLLATERAL,
            plan: u8::try_from(plan).unwrap_or(0),
            details: false,
            first: 0,
            folded: Default::default(),
            first_kind: 0,
            picked: None,
            scrolled: 0.0,
            report: None,
            sent: false,
            battle: battle.clone(),
        }
    }

    /// The battle has been fought as ordered (`battle`, as it came out):
    /// its radio `report` plays, over the OVERVIEW tab.
    pub fn fought(&mut self, battle: &ground::GroundRecord, report: Report) {
        self.battle = battle.clone();
        self.details = false;
        self.picked = None;
        self.folded.clear();
        self.report = Some(report);
    }

    /// Whether READY has been pressed.
    pub fn sent(&self) -> bool {
        self.sent
    }

    /// The battle's noise, over and over until its report is done
    /// (`0x441970`): of the special weapons allowed one, with one of the
    /// two plain sounds at half its volume, or a plain one alone. `roll`
    /// picks them.
    pub fn noise(&self, roll: usize) -> Cue {
        let plain = ["CombatAll", "CombatLaser"][roll % 2];
        let special = ["CombatNuclear", "CombatChemical", "CombatBio"];
        let special = special.into_iter().zip(self.special);
        let allowed: Vec<_> = special.filter(|s| s.1).map(|s| s.0).collect();
        Cue::Play(match allowed.len() {
            0 => vec![(plain, 1.0, true)],
            n => vec![(allowed[roll / 2 % n], 1.0, true), (plain, 0.5, true)],
        })
    }

    /// The attacker and the defender.
    pub fn sides(&self) -> [EmpireId; 2] {
        self.battle.empires
    }

    fn viewer(&self) -> EmpireId {
        self.battle.empires[usize::from(!self.attacking)]
    }

    fn enemy(&self) -> EmpireId {
        self.battle.empires[usize::from(self.attacking)]
    }

    /// The radio report, once the battle is over.
    pub fn report(&self) -> Option<&Report> {
        self.report.as_ref()
    }

    pub fn report_mut(&mut self) -> Option<&mut Report> {
        self.report.as_mut()
    }

    /// An empire's forces in the battle; the owner's militia are one.
    fn forces(&self, empire: EmpireId) -> Vec<&ground::GroundForce> {
        let all = self.battle.forces.iter();
        all.filter(|f| f.empire == empire).collect()
    }

    /// The plans the side may choose (`0x5997a0`): vertical ones only with
    /// a unit that can make them.
    fn plans(&self, state: &GameState) -> Vec<u8> {
        let Some(races) = state.races.as_ref() else {
            return Vec::new();
        };
        let viewer = self.viewer();
        let units = units(&self.forces(viewer));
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

    /// The attacker's share of the planet's regions, from 0 to 1: before
    /// the battle, or after it once it is over.
    pub fn attacker_share(&self, state: &GameState) -> f32 {
        let attacker = self.battle.empires[0];
        let now = planet(state, self.star, self.orbit).filter(|_| self.report.is_some());
        let holders: Vec<Option<EmpireId>> = match now {
            Some(p) => p
                .body
                .regions
                .iter()
                .map(|r| r.holder.or(p.owner))
                .collect(),
            None => self.battle.holders.iter().copied().map(Some).collect(),
        };
        let taken = holders.iter().filter(|&&h| h == Some(attacker)).count();
        taken as f32 / holders.len().max(1) as f32
    }

    /// A click on the window's rect `rect`, inside the panel `group`
    /// ([`group_at`]). READY gives the orders, and the battle should be
    /// fought with them. The plan box has a list ([`Window::plan_list`]).
    pub fn click(&mut self, (group, rect): (&str, &str)) -> Option<[Command; 2]> {
        // After the battle DONE closes the window ([`Window::closes`]).
        if self.sent || self.report.is_some() {
            return None;
        }
        if rect == READY {
            self.sent = true;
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

    /// The battle plan box's list and the line it shows; none once the
    /// orders are in.
    pub fn plan_list(
        &self,
        state: &GameState,
        strings: &moo3_data::Strings,
    ) -> Option<(Vec<String>, usize)> {
        if self.sent || self.report.is_some() {
            return None;
        }
        let all = self.plans(state);
        let picked = all.iter().position(|&p| p == self.plan).unwrap_or(0);
        let words = all.iter().map(|&p| plan_words(state, p, strings));
        Some((words.collect(), picked))
    }

    /// Line `line` of the battle plan box's list is picked.
    pub fn pick_plan(&mut self, state: &GameState, line: usize) {
        if let Some(&p) = self.plans(state).get(line) {
            self.plan = p;
        }
    }

    /// Whether a click on `rect` closes the window: DONE,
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
    pub fn list_click(&mut self, list: &str, p: [f32; 2], size: [f32; 2]) {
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
            if bar {
                let last = unit::COUNT.saturating_sub(ROWS - 1);
                self.first_kind = if down {
                    (self.first_kind + ROWS / 2).min(last)
                } else {
                    self.first_kind.saturating_sub(ROWS / 2)
                };
            }
            return;
        }
        let rows = self.shown(self.rows(&moo3_data::Strings::default()));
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
        let Some((i, row)) = rows.get(self.first + row as usize) else {
            return;
        };
        if row.unit.is_some() {
            self.picked = Some(*i);
            crate::screen::set_pressed(crate::screen::LIST_PICK);
        } else if !self.folded.remove(i) {
            // A heading folds what is under it away, or out again
            // (`0x440e70`).
            self.folded.insert(*i);
            let left = self.shown(self.rows(&moo3_data::Strings::default())).len();
            self.first = self.first.min(left.saturating_sub(ROWS));
        }
    }

    /// The rows of the whole tree that no fold hides, each with its place in
    /// it.
    fn shown(&self, rows: Vec<Row>) -> Vec<(usize, Row)> {
        let mut under: Option<usize> = None;
        let mut out = Vec::new();
        for (i, r) in rows.into_iter().enumerate() {
            if under.is_some_and(|depth| r.depth > depth) {
                continue;
            }
            under = self.folded.contains(&i).then_some(r.depth);
            out.push((i, r));
        }
        out
    }

    /// The order of battle: each side's forces and their units
    /// (`0x440ef0`), each named after its type and number.
    fn rows(&self, strings: &moo3_data::Strings) -> Vec<Row> {
        let row = |depth, words: &str| Row {
            depth,
            words: words.to_owned(),
            unit: None,
        };
        let word = |key: &str, plain: &str| strings.get(key).unwrap_or(plain).trim().to_owned();
        let mut out = vec![row(0, &word("GRCORBTL", "ORDER OF BATTLE"))];
        for (title, side) in [
            (word("GRCOURS_", "OURS:"), self.viewer()),
            (word("GRCTHEIR", "THEIRS:"), self.enemy()),
        ] {
            let forces = self.forces(side);
            out.push(row(1, &title));
            for (n, force) in forces.iter().enumerate() {
                let kind = ["Division", "Corps", "Army"].get(usize::from(force.kind));
                let kind = kind.copied().unwrap_or("Force");
                let named = Some(&force.name).filter(|n| !n.is_empty()).cloned();
                let name = named.unwrap_or_else(|| format!("{kind} {}", n + 1));
                out.push(row(2, &name));
                let mut numbers = [0usize; unit::COUNT];
                for u in &force.units {
                    let name = UNITS.get(u.rows.kind).copied().unwrap_or_default();
                    let number = numbers.get_mut(u.rows.kind).map_or(0, |n| {
                        *n += 1;
                        *n
                    });
                    out.push(Row {
                        depth: 3,
                        words: format!("{name} {number}"),
                        unit: Some((force.empire, *u)),
                    });
                }
            }
        }
        out
    }

    /// The DETAILS tab's list.
    fn details(&self, rows: &[(usize, Row)]) -> Table {
        let mut list = Table::new(UNIT_LIST, &[0, 60, 120], &[]);
        for (i, r) in rows.iter().skip(self.first).take(ROWS) {
            let mut cells = vec![String::new(); r.depth.saturating_sub(1)];
            if self.picked == Some(*i) {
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
        races: &[String],
        strings: &moo3_data::Strings,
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
        let rows = self.rows(strings);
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
        let name = |e| crate::scheduler::empire_name(state, e);
        let [attacker, defender] = self.battle.empires;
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
        let race = state
            .empire(attacker)
            .and_then(|e| races.get(usize::from(e.race)));
        t.insert(
            "DomRaceR/EUINRect@119,0".into(),
            race.cloned().unwrap_or_default(),
        );
        t.insert(PLAN.into(), plan_words(state, plan as u8, strings));
        // What each side's people fight best on (`0x5958d0`, `0x595960`,
        // `0x5959f0`).
        for (side, at) in [(self.viewer(), "@0,16#2"), (self.enemy(), "@0,32#2")] {
            let liked = preferences(state, side);
            for (rect, word) in ["GravPrfR", "TerrPrfR", "BatFPrfR"].iter().zip(liked) {
                t.insert(format!("{rect}{at}"), word.to_owned());
            }
        }
        // The original counts the turns at the end of the pre-battle list.
        let n = self.battle.turns;
        if n > 0 {
            let title = strings.get("GRCPHSE2").unwrap_or("GROUND COMBAT: PHASE 2");
            t.insert("Header".into(), format!("{title}/pTurns contested: {n}"));
        }
        // After the battle its report takes the pre-battle list's place.
        if let Some(r) = &self.report {
            c.view.hide.retain(|h| h != REPORT_RECT);
            // Neither tab opens any more, and READY says DONE.
            c.view
                .hide
                .extend([TO_DETAILS, TO_OVERVIEW].map(String::from));
            let word = |key: &str, plain: &str| strings.get(key).unwrap_or(plain).trim().to_owned();
            t.insert(READY.into(), word("CMNDONE", "DONE"));
            t.insert("PreBttlR".into(), word("GRCBTLIF", "BATTLE INFORMATION:"));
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
            panel.tables.push(self.details(&self.shown(rows)));
        }
        [c, panel]
    }

    /// What the OVERVIEW tab's list shows (`0x441480`): its heading and a
    /// line for every type of unit, how many each side came with and what
    /// they are worth together. Each is a layout, where to draw it from the
    /// list's corner, and its words.
    pub fn overview(&self) -> Vec<(&'static str, [f32; 2], ScreenContent)> {
        if self.details {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut y = 0.0;
        let mut add = |(layout, at, high): (&'static str, [f32; 2], f32), c| {
            // Only whole lines are drawn.
            if y + high <= 129.0 {
                out.push((layout, [-at[0], y - at[1]], c));
            }
            y += high;
        };
        if self.first_kind == 0 {
            add(OVERVIEW_HEADER, ScreenContent::default());
        }
        let ours = usize::from(!self.attacking);
        let armies = [ours, 1 - ours].map(|i| self.battle.before[i].kinds);
        for (kind, name) in UNITS.iter().enumerate().skip(self.first_kind) {
            let mut c = ScreenContent::default();
            let [ours, theirs] = armies.map(|a| format!("{}/{}", a[kind].0, a[kind].1));
            let words = [
                ("UnitTypR", (*name).to_owned()),
                ("OurUnitR", ours),
                ("ThrUnitR", theirs),
            ];
            c.view.texts.extend(words.map(|(r, w)| (r.to_owned(), w)));
            add(OVERVIEW_LINE, c);
        }
        out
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
            forces: Vec::new(),
            holders: Vec::new(),
            turns: 2,
            before: Default::default(),
            after: Default::default(),
            ordered: [true; 2],
            person: true,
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
        let mut w = Window::open(&record, me);
        w.details = true;
        w.fought(&record, r);
        assert!(!w.attacking && !w.details);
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
        let [c, _] = w.content(&state, &[], &strings);
        assert_eq!(c.view.texts[READY], "DONE");
        assert!(c.view.texts["Header"].ends_with("Turns contested: 2"));
        // The defender's two lines so far, in the pre-battle list's place.
        let tags = moo3_sim::radio::report(&record, false, &tables);
        let shown = |t: &str| wrap(t, REPORT_CHARS);
        let both = format!("{}/p{}", shown(&tags[0]), shown(&tags[1]));
        assert_eq!(c.view.texts[REPORT_RECT], both);
        assert_eq!(w.report().map(|r| r.heard().count()), Some(2));
        assert!(!c.view.hide.iter().any(|h| h == REPORT_RECT));
        assert!(c.view.hide.iter().any(|h| h == "GravPrfH"));
        // Only READY answers now, and closes it.
        assert_eq!(w.plan_list(&state, &strings), None);
        assert_eq!(usize::from(w.plan), 25);
        assert!(w.closes(READY) && !w.closes(PLAN));
    }

    #[test]
    fn the_window_orders_a_battles_weapons_and_plan() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (me, them) = (EmpireId(1), EmpireId(2));
        let star = state.empire(them).unwrap().home.unwrap();
        let system = state.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let theirs = system.planets.iter().find(|p| p.owner == Some(them));
        let orbit = theirs.unwrap().orbit;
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
            formed: None,
            fought: false,
            name: String::new(),
        };
        let mut record = reported().0;
        record.star = star;
        record.orbit = orbit;
        record.forces = vec![force(them, 1), force(me, 2)];
        record.holders = vec![them, them, me, them];
        record.before[0].kinds[unit::INFANTRY] = (2, 18);
        record.before[1].kinds[unit::INFANTRY] = (1, 9);
        // Each side opens on the plan it drew.
        let mut w = Window::open(&record, me);
        assert!(w.attacking);
        assert_eq!(w.plan, 2);
        assert_eq!(w.attacker_share(&state), 0.25);
        // Infantry cannot drop from orbit, so plan 3 is left out.
        let plans = w.plans(&state);
        assert!(plans.len() == 20 && !plans.contains(&3));
        let strings = moo3_data::Strings::default();
        let [c, o] = w.content(&state, &[], &strings);
        assert_eq!(c.view.radio["ClltDmgR"], 2);
        assert!(!c.view.checks["WpnAuthR/RBtnR001"]);
        assert!(!c.view.texts["GravPrfR@0,32#2"].is_empty());
        assert!(o.tables.is_empty());
        let over = w.overview();
        assert_eq!((over.len(), over[0].1), (6, [-48.0, -37.0]));
        assert_eq!(over[1].1, [-100.0, 28.0 - 100.0]);
        assert_eq!(over[1].2.view.texts["OurUnitR"], "2/18");
        assert_eq!(over[1].2.view.texts["ThrUnitR"], "1/9");
        // It scrolls to the last type.
        for _ in 0..5 {
            w.list_click(OVERVIEW_LIST, [255.0, 120.0], [263.0, 129.0]);
        }
        let last = w.overview().pop().unwrap();
        assert_eq!(last.2.view.texts["UnitTypR"], UNITS[unit::COUNT - 1]);
        // The plan box lists the plans the side may choose.
        let (lines, now) = w.plan_list(&state, &strings).unwrap();
        assert!(lines.len() > now + 1 && lines.iter().all(|l| !l.is_empty()));
        w.pick_plan(&state, now + 1);
        assert_eq!(w.plan_list(&state, &strings).unwrap().1, now + 1);
        let mut press = |group, rect| w.click((group, rect));
        assert_eq!(press("WpnAuthR", "RBtnR002"), None);
        assert_eq!(press("ClltDmgR", "RBtnR001"), None);
        assert_eq!(
            press("", READY).unwrap(),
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
        // The DETAILS tab lists the units one by one and gives the picked
        // one's figures.
        let mut d = Window::open(&record, them);
        assert!(!d.attacking);
        assert_eq!((d.plan, d.panel()), (25, OVERVIEW));
        let pressed = d.click(("", "Go2DtlsR"));
        assert_eq!((pressed, d.panel()), (None, DETAILS));
        let [c, o] = d.content(&state, &[], &strings);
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
        let at = |d: &mut Window, list, p| d.list_click(list, p, size);
        // A force cannot be picked; a unit can.
        at(&mut d, UNIT_LIST, [50.0, 45.0]);
        assert_eq!((d.picked, d.folded.len()), (None, 1));
        at(&mut d, UNIT_LIST, [50.0, 45.0]);
        at(&mut d, UNIT_LIST, [50.0, 63.0]);
        assert_eq!(d.picked, Some(3));
        let [c, _] = d.content(&state, &[], &strings);
        assert!(!c.view.texts["TrpTypeR@6,3#2"].is_empty());
        assert!(!c.view.texts["NumHitPR@6,223#2"].is_empty());
        assert!(c.view.hide.contains(&"BatFPrfR@6,280".to_owned()));
        // A heading folds away what is under it, and the pick stays.
        at(&mut d, UNIT_LIST, [50.0, 27.0]);
        let [c, o] = d.content(&state, &[], &strings);
        assert_eq!(words(&o.tables[0])[1..3], ["OURS:", "THEIRS:"]);
        assert!(!c.view.texts["TrpTypeR@6,3#2"].is_empty());
        at(&mut d, UNIT_LIST, [50.0, 27.0]);
        // Both lists scroll to their ends.
        for _ in 0..5 {
            at(&mut d, UNIT_LIST, [255.0, 120.0]);
            at(&mut d, FIGURES, [255.0, 120.0]);
        }
        let [c, o] = d.content(&state, &[], &strings);
        assert_eq!(words(&o.tables[0]).last().unwrap(), "Infantry 2");
        assert!(!c.view.hide.contains(&"BatFPrfR@6,280".to_owned()));
        assert!(c.view.hide.contains(&"TrpTypeR@6,3".to_owned()));
    }
}
