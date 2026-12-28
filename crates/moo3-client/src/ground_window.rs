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
//! window (`0x599f00`): where the battle was fought and then the report's
//! lines, each with its voice, take the pre-battle list's place, and the
//! side's own account of the battle follows ([`Window::information`]).
//! DONE closes it.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x59ac70: Plays the ground battle's sounds one after another.

use crate::main_screen::{planet_name, ScreenContent, Table};
use crate::mixer::Cue;
use crate::screen;
use crate::scroll_bar::{Bar, Fit};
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
/// from the left, the defender's from the right, and shows only where the
/// picture has a line (`0x43fda0`).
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
const OVERVIEW_THUMB: &str = "OvrvwShk";
const OVERVIEW_ROOM: f32 = 129.0;
/// The picked unit's figures, how far they scroll, and by how much a
/// click scrolls them.
pub const FIGURES: &str = "UInfoRct";
const FIGURES_THUMB: &str = "UInfoShk";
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

/// Parts not drawn: the timer.
const HIDDEN: &str = "timerR";

/// After the battle, the pre-battle list's box and the list in it, which
/// [`Window::information`]'s rows replace.
pub const REPORT_BOX: &str = "PreBInfT";
const REPORT_LIST: &str = "BInfoLst";
/// Its first row, where the battle was fought, and how high that is.
const THEATER: (&str, f32) = ("GroundCombat_Phase2BattleReport_First", 90.0);
/// Each other row, the rect its words are in and how much higher than them
/// a row is (`0x43ff70`).
const TOLD: &str = "GroundCombat_Phase2BattleInfo_Template";
const TOLD_RECT: &str = "BInfoTmp";
const TOLD_GAP: f32 = 10.0;

/// The unit types the OVERVIEW tab and the account give a line of their own,
/// with their strings; the ones after count together as support (the end of
/// `0x596a40`).
const FIGHTERS: [(&str, &str); 7] = [
    ("GCUTInfn", "Infantry"),
    ("GCUTSpcM", "Marine"),
    ("GCUTMobl", "Mobile"),
    ("GCUTArmr", "Armor"),
    ("GCUTBatl", "Battleoids"),
    ("GCUTMili", "Militia "),
    ("GCUTSupp", "Support"),
];

/// The names of [`FIGHTERS`].
fn fighters(strings: &moo3_data::Strings) -> [String; FIGHTERS.len()] {
    // Other files have strings of the same names.
    let table = strings.table("wsGroundCombat.txt");
    FIGHTERS.map(|(key, plain)| {
        let own = table.and_then(|t| t.get(key));
        own.unwrap_or(plain).to_owned()
    })
}

/// How many of each of [`FIGHTERS`] an army has, and what they are worth.
fn by_fighter(army: &ground::Army) -> [(usize, i64); FIGHTERS.len()] {
    let mut out = [(0, 0); FIGHTERS.len()];
    for (kind, (n, worth)) in army.kinds.into_iter().enumerate() {
        let to = &mut out[kind.min(FIGHTERS.len() - 1)];
        *to = (to.0 + n, to.1 + worth);
    }
    out
}

/// The name of a column of [`RACE_COLUMNS`].
fn column(n: usize) -> &'static str {
    RACE_COLUMNS.get(n).copied().unwrap_or_default()
}

/// The words for `key` with `mark` in them replaced.
fn filled(
    strings: &moo3_data::Strings,
    (key, plain): (&str, &str),
    mark: &str,
    by: &str,
) -> String {
    strings.get(key).unwrap_or(plain).replace(mark, by)
}

/// A side's own account of the battle (`0x5978a0`), told once the radio
/// report is over. Its words are in the program, not the string files.
fn account(
    record: &ground::GroundRecord,
    attacker: bool,
    plans: [&str; 2],
    strings: &moo3_data::Strings,
) -> Vec<String> {
    let (me, them) = if attacker { (0, 1) } else { (1, 0) };
    // The plan of a side that never had one is told for its result.
    let result = |side: usize| match record.plans[side] {
        0 | moo3_data::rules::ground::ATTACK_PLANS => plans[side],
        _ => "Succeeded",
    };
    // The first weapon in play that is not nuclear takes the label's place
    // (original bug 190).
    let mut weapons = "Special weapons: ".to_owned();
    let mut told = false;
    let names = ["Nuclear ", "Biological ", "Chemical "];
    for (i, name) in names.into_iter().enumerate() {
        if !record.special[me][i] {
            continue;
        }
        match (told, i) {
            (true, _) => weapons.push_str(&format!(", {name}")),
            (false, 0) => weapons.push_str(name),
            (false, _) => name.clone_into(&mut weapons),
        }
        told = true;
    }
    if !told {
        weapons.push_str("None");
    }
    let names = fighters(strings);
    let left = |side: usize| {
        let of = by_fighter(&record.after[side]);
        let each = names.iter().zip(of);
        each.map(|(name, (n, _))| format!("  {name}: {n}\n"))
            .collect::<String>()
    };
    let [mine, theirs] = [me, them].map(|i| record.tallies[i]);
    vec![
        format!("Ground units in Battle: {}", record.before[me].units),
        format!("Survivors: {}", record.after[me].units),
        format!("Tactics: {}  result: {}", plans[me], result(me)),
        format!("EnemyTactics: {}  result: {}", plans[them], result(them)),
        weapons,
        format!("Battleground: {}", column(record.field)),
        format!(
            "Shots fired: {} Hits on enemy: {} Hits deflected by enemy: {}",
            mine.fired, theirs.wounded, theirs.stopped
        ),
        format!(
            "Enemy Shots fired: {} Hits deflected by us: {} Hits damaging us: {}",
            theirs.fired, mine.stopped, mine.wounded
        ),
        format!("Our forces: {}", left(me)),
        format!("Their forces: {}", left(them)),
    ]
}

/// A row of the list that tells of the battle: its layout, its words, and
/// the rect that is to be as high as them; without one the row is as high
/// as `high`.
pub struct Told {
    pub layout: &'static str,
    pub content: ScreenContent,
    high: f32,
    words: Option<String>,
}

impl Told {
    /// Makes the row as high as its words ask for, and gives back how high
    /// that is.
    pub fn grow(
        &mut self,
        layout: &moo3_data::layout::Layout,
        paint: &mut dyn screen::Painter,
    ) -> f32 {
        if let Some(words) = &self.words {
            let tall = screen::asked_height(layout, TOLD_RECT, words, paint);
            let sizes = &mut self.content.view.sizes;
            sizes.insert(TOLD_RECT.into(), [181.0, tall]);
            self.high = tall + TOLD_GAP;
        }
        self.high
    }
}

/// How the list that tells of the battle fits its box: `tall` high, in the
/// box's `room`. Its bar and the wheel go by it from then on.
pub fn told_fit(tall: f32, room: f32) -> Fit {
    let fit = Fit::new(room, tall).on_track(room - 29.0);
    screen::drew_list(REPORT_LIST, fit);
    fit
}

/// How the OVERVIEW tab's list fits its box.
pub fn overview_fit() -> Fit {
    let tall = OVERVIEW_HEADER.2 + FIGHTERS.len() as f32 * OVERVIEW_LINE.2;
    Fit::new(OVERVIEW_ROOM, tall).on_track(OVERVIEW_ROOM - 29.0)
}

/// Rects whose words are titles, at the top.
const TITLES: [&str; 7] = [
    WEAPONS, COLLATERAL, "UnitInfo", "PreBttlR", "GravPrfH", "TerrPrfH", "BatFPrfH",
];
/// Those the layout sets in from the top, and by how much.
const TITLES_IN: [(&str, f32); 2] = [("UnitInfo", 10.0), ("PreBttlR", 15.0)];
/// Unit types as the DETAILS tab lists them.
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
    /// The battle intensity lit: high, or low.
    high: bool,
    /// The DETAILS tab is open, not the OVERVIEW.
    details: bool,
    /// The first row its list shows.
    first: usize,
    /// The rows whose own are folded away, by their place in the whole
    /// tree.
    folded: std::collections::BTreeSet<usize>,
    /// The OVERVIEW tab's list's scroll bar.
    kinds: Bar,
    /// The scroll bar of the list before the battle.
    notes: Bar,
    /// The picked unit, by its place in the whole tree.
    picked: Option<usize>,
    /// How far the picked unit's figures are scrolled.
    scrolled: f32,
    /// After the battle: its radio report.
    report: Option<Report>,
    /// READY has given the orders, and the turn is being played again.
    sent: bool,
    /// Another player has yet to give theirs, in a network game.
    waits: bool,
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
    /// The viewer's own account of the battle, which follows the report.
    account: Vec<String>,
    /// The list's scroll bar.
    bar: Bar,
    /// Seconds since the report started, and when the line playing ends.
    time: f32,
    until: f32,
    /// How long the whole report lasts, once it has started.
    length: f32,
}

/// How long a line lasts without a voice to time it (`0x914358`, a
/// second).
pub const SILENT_LINE: f32 = 1.0;

impl Report {
    /// The report of `record` for `viewer`'s side; `None` when the viewer
    /// did not fight in it. Each line's words are its tag's string, or
    /// the tag itself (`0x599f00` falls back on it). `plans` names the two
    /// sides' battle plans.
    pub fn new(
        record: &ground::GroundRecord,
        viewer: EmpireId,
        plans: [&str; 2],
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
            account: account(record, attacker, plans, strings),
            bar: Bar::default(),
            time: 0.0,
            until: 0.0,
            length: 0.0,
        })
    }

    /// Move the report on by `dt` seconds. Returns the tags of the lines
    /// that start now, for their voices; `length` gives a voice's length
    /// in seconds, `None` for one that cannot be heard. The list goes to
    /// its end with each, and with the account.
    pub fn advance(&mut self, dt: f32, length: impl Fn(&str) -> Option<f32>) -> Vec<String> {
        let was_over = self.over();
        if self.heard == 0 {
            let each = self.lines.iter().map(|l| length(&l.0));
            self.length = each.map(|l| l.unwrap_or(SILENT_LINE)).sum();
        }
        self.time += dt;
        let mut started = Vec::new();
        while self.heard < self.lines.len() && self.time >= self.until {
            let tag = &self.lines[self.heard].0;
            self.until += length(tag).unwrap_or(SILENT_LINE);
            started.push(tag.clone());
            self.heard += 1;
        }
        if !started.is_empty() || self.over() != was_over {
            self.bar = Bar::END;
        }
        started
    }

    /// The words of the lines started so far.
    pub fn heard(&self) -> impl Iterator<Item = &str> {
        self.lines[..self.heard].iter().map(|l| l.1.as_str())
    }

    /// The lines the list has: those heard and, after the last, the
    /// account's.
    fn told(&self) -> impl Iterator<Item = &str> {
        let account = if self.over() { &self.account[..] } else { &[] };
        self.heard().chain(account.iter().map(String::as_str))
    }

    /// How far the report has got, from 0 to 1.
    fn part(&self) -> f32 {
        if self.over() {
            1.0
        } else {
            (self.time / self.length.max(f32::EPSILON)).clamp(0.0, 1.0)
        }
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
pub fn plan_words(state: &GameState, plan: u8, strings: &moo3_data::Strings) -> String {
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
            high: false,
            details: false,
            first: 0,
            folded: Default::default(),
            kinds: Bar::default(),
            notes: Bar::default(),
            picked: None,
            scrolled: 0.0,
            report: None,
            sent: false,
            waits: false,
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

    /// READY's orders have gone to a network game: the window says DONE
    /// while the battle waits for the other player (`0x441970`).
    pub fn wait(&mut self) {
        self.waits = true;
        self.details = false;
        self.picked = None;
    }

    /// The battle has been fought, or waits for the other player alone.
    fn ordered(&self) -> bool {
        self.waits || self.report.is_some()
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

    /// Whose window it is.
    pub fn viewer(&self) -> EmpireId {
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

    /// Whose equipment a unit fights with: its own empire's, but for the
    /// planet's militia, who have the attacker's (original bug 198).
    fn arms_of(&self, (empire, u): (EmpireId, ground::Trooper)) -> EmpireId {
        if u.rows.kind == unit::MILITIA {
            self.battle.empires[0]
        } else {
            empire
        }
    }

    /// The plans the side may choose (`0x5997a0`): vertical ones only with
    /// a unit that can make them.
    fn plans(&self, state: &GameState) -> Vec<u8> {
        let Some(races) = state.races.as_ref() else {
            return Vec::new();
        };
        let viewer = self.viewer();
        let units = units(&self.forces(viewer));
        let all = ground::equipment(state);
        let gear = |t: &ground::Trooper| {
            let bearer = self.arms_of((viewer, *t));
            all.iter().find(|(e, _)| *e == bearer).map(|(_, g)| g)
        };
        let rows: Vec<_> = units.iter().map(|t| (t.rows, gear(t))).collect();
        let vertical = ground::makeup(&races.ground, &rows).vertical;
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
    /// the battle, and as its report plays more and more as after it.
    pub fn attacker_share(&self, state: &GameState) -> f32 {
        let attacker = Some(self.battle.empires[0]);
        let share = |holders: &[Option<EmpireId>]| {
            let taken = holders.iter().filter(|&&h| h == attacker).count();
            taken as f32 / holders.len().max(1) as f32
        };
        let before: Vec<_> = self.battle.holders.iter().copied().map(Some).collect();
        let before = share(&before);
        let now = planet(state, self.star, self.orbit);
        let Some((p, r)) = now.zip(self.report.as_ref()) else {
            return before;
        };
        let after = p.body.regions.iter().map(|r| r.holder.or(p.owner));
        let after = share(&after.collect::<Vec<_>>());
        before + (after - before) * r.part()
    }

    /// The units each side has on the OVERVIEW tab, the attacker first: what
    /// it came with, and as the report plays more and more what is left of
    /// it, every type cut to a whole number (`0x595670`, `0x5957a0`).
    fn standing(&self) -> [[(usize, i64); FIGHTERS.len()]; 2] {
        let part = self.report.as_ref().map_or(0.0, |r| f64::from(r.part()));
        let go = |was: i64, is: i64| ((is - was) as f64 * part + was as f64) as i64;
        [0, 1].map(|i| {
            let (mut army, after) = (self.battle.before[i], &self.battle.after[i]);
            for (was, is) in army.kinds.iter_mut().zip(&after.kinds) {
                was.0 = usize::try_from(go(was.0 as i64, is.0 as i64)).unwrap_or(0);
                was.1 = go(was.1, is.1);
            }
            by_fighter(&army)
        })
    }

    /// What of the window moves as the report plays: whether to draw it
    /// again. The map is drawn to the pixel, some 300 across.
    pub fn moving(&self, state: &GameState) -> impl PartialEq {
        (self.standing(), (self.attacker_share(state) * 303.0) as u32)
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
        let Some(&p) = self.plans(state).get(line) else {
            return;
        };
        self.plan = p;
        // A plan that leaves the intensity open leaves the light where it
        // is (`0x440690`), though the battle rolls it (original bug 67).
        let limits = state.races.as_ref().map(|r| &r.ground.plan_limits);
        match limits.and_then(|l| l.get(usize::from(p)).map(|l| l.intensity)) {
            Some(Intensity::High) => self.high = true,
            Some(Intensity::Low) => self.high = false,
            Some(Intensity::Either) | None => {}
        }
    }

    /// Whether a click on `rect` closes the window: DONE,
    /// once the battle is over, or in a network game as soon as READY has
    /// been pressed (`0x441970` makes it DONE there and then), for the
    /// other player may take their time.
    pub fn closes(&self, rect: &str) -> bool {
        self.ordered() && rect == READY
    }

    /// The open tab's panel.
    pub fn panel(&self) -> &'static str {
        if self.details {
            DETAILS
        } else {
            OVERVIEW
        }
    }

    /// The scroll bar of the list that tells of the battle, or of the one
    /// before it.
    fn list_bar(&mut self) -> &mut Bar {
        self.report.as_mut().map_or(&mut self.notes, |r| &mut r.bar)
    }

    /// The mouse wheel, as `far` presses of an arrow: the list that tells of
    /// the battle, or the one before it.
    pub fn wheel(&mut self, far: isize) {
        let bar = self.list_bar();
        *bar = screen::scroll_step(REPORT_LIST, *bar, far);
    }

    /// A click at `p` in one of the window's lists ([`UNIT_LIST`],
    /// [`OVERVIEW_LIST`], [`FIGURES`] and [`REPORT_BOX`]), `p` and `size` from the list's corner: on its scroll
    /// bar, whose halves scroll up and down, or on a unit, to pick it.
    pub fn list_click(&mut self, list: &str, p: [f32; 2], size: [f32; 2]) {
        let down = p[1] >= size[1] / 2.0;
        let bar = p[0] >= size[0] - BAR;
        if list == REPORT_BOX {
            if bar {
                let bar = self.list_bar();
                *bar = screen::bar_pressed(p[1], REPORT_LIST, *bar);
            }
            return;
        }
        if list == FIGURES {
            // Nothing is in it after the battle.
            if bar && self.report.is_none() {
                let by = if down { FIGURES_STEP } else { -FIGURES_STEP };
                self.scrolled = (self.scrolled + by).clamp(0.0, FIGURES_END);
            }
            return;
        }
        if !self.details {
            if bar {
                self.kinds = self.kinds.press(p[1], overview_fit());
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

    /// The lines the DETAILS list shows, from the corner of its box: each
    /// is picked, or folds, as the button is let go (`0x440ef0`). None with
    /// the other tab open.
    pub fn detail_lines(&self, size: [f32; 2]) -> Vec<[[f32; 2]; 2]> {
        use crate::main_screen::{LINE, TOP};
        if !self.details {
            return Vec::new();
        }
        let rows = self.shown(self.rows(&moo3_data::Strings::default()));
        let shown = rows.len().saturating_sub(self.first).min(ROWS);
        let line = |k: usize| [[0.0, TOP + LINE * k as f32], [size[0] - BAR, LINE]];
        (0..shown).map(line).collect()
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
        &self,
        state: &GameState,
        (empire, u): (EmpireId, ground::Trooper),
        strings: &moo3_data::Strings,
    ) -> Option<[String; 17]> {
        use moo3_data::rules::ground::stat as s;
        let races = state.races.as_ref()?;
        let rules = &races.ground;
        let gear = state
            .empire(self.arms_of((empire, u)))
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
    pub fn content(&self, state: &GameState, strings: &moo3_data::Strings) -> [ScreenContent; 2] {
        let mut c = ScreenContent::default();
        c.view.hide.push(HIDDEN.into());
        let (own, other) = if self.details {
            (TO_DETAILS, TO_OVERVIEW)
        } else {
            (TO_OVERVIEW, TO_DETAILS)
        };
        c.view.hide.push(own.into());
        c.view.buttons.insert(other.into(), 0);
        let rows = self.rows(strings);
        let picked = self.picked.and_then(|i| rows.get(i)?.unit);
        let figures = picked.and_then(|u| self.figures(state, u, strings));
        let figures = figures.unwrap_or_default();
        for ((rect, y), words) in LINES.into_iter().zip(figures) {
            let rect = format!("{rect}@6,{y}");
            c.view.texts.insert(format!("{rect}#2"), words);
            c.view.shift.insert(rect.clone(), [0.0, -self.scrolled]);
            // Only whole lines are drawn, and none after the battle
            // (`0x441970` empties the list).
            let seen = (0.0..=127.0).contains(&(y - self.scrolled));
            if !seen || self.ordered() {
                c.view.hide.push(rect);
            }
        }
        c.view.top = TITLES.map(String::from).to_vec();
        for (rect, down) in TITLES_IN {
            c.view.nudge.insert(rect.into(), [0.0, down]);
        }
        let name = |e| crate::scheduler::empire_name(state, e);
        let [attacker, defender] = self.battle.empires;
        let t = &mut c.view.texts;
        let system = state.galaxy.systems.get(self.star).and_then(Option::as_ref);
        let index = system.and_then(|s| s.planets.iter().position(|p| p.orbit == self.orbit));
        if let Some(i) = index {
            t.insert("PlntNmeR#2".into(), planet_name(state, self.star, i));
        }
        t.insert("AttkingR".into(), name(attacker));
        t.insert("DefdingR".into(), name(defender));
        t.insert("AttackrR#2".into(), name(attacker));
        let race = state.empire(attacker).and_then(|e| {
            let race = state.races.as_ref()?.race_for(attacker, e.race)?.race;
            let word = crate::system_screen::race_word(strings, race.species, race.race);
            Some(word.unwrap_or_else(|| race.name.clone()))
        });
        t.insert("DomRaceR/EUINRect@119,0".into(), race.unwrap_or_default());
        t.insert(PLAN.into(), plan_words(state, self.plan, strings));
        // What each side's people fight best on (`0x5958d0`, `0x595960`,
        // `0x5959f0`).
        for (side, at) in [(self.viewer(), "@0,16#2"), (self.enemy(), "@0,32#2")] {
            let liked = preferences(state, side);
            for (rect, word) in ["GravPrfR", "TerrPrfR", "BatFPrfR"].iter().zip(liked) {
                t.insert(format!("{rect}{at}"), word.to_owned());
            }
        }
        // Nothing is ever noted; the turns fought over it end the list
        // (`0x599ef0`).
        t.insert("MessgesR#2".into(), String::new());
        t.insert("TrnsCntH#2".into(), self.battle.turns.to_string());
        // After the battle what tells of it takes the pre-battle list's
        // place ([`Window::information`]).
        if self.ordered() {
            // Neither tab opens any more, and READY says DONE.
            c.view
                .hide
                .extend([TO_DETAILS, TO_OVERVIEW, REPORT_LIST].map(String::from));
            let word = |key: &str, plain: &str| strings.get(key).unwrap_or(plain).trim().to_owned();
            t.insert(READY.into(), word("CMNDONE", "DONE"));
            t.insert("PreBttlR".into(), word("GRCBTLIF", "BATTLE INFORMATION:"));
            c.view.still.push(FIGURES_THUMB.into());
        } else {
            // The list before the battle scrolls in its box.
            c.view.scroll.insert(REPORT_LIST.into(), self.notes);
        }
        for (b, on) in WEAPON_BOXES.iter().zip(self.special) {
            c.view.checks.insert(format!("{WEAPONS}/{b}"), on);
        }
        let radio = &mut c.view.radio;
        radio.insert(COLLATERAL.into(), usize::from(self.collateral));
        radio.insert(INTENSITY.into(), usize::from(self.high));
        let mut panel = ScreenContent::default();
        if self.details {
            // The list draws its own heading, which scrolls with it.
            panel.view.hide.push("DtailLst".into());
            panel.tables.push(self.details(&self.shown(rows)));
        } else {
            let thumb = self.kinds.thumb(overview_fit());
            panel.view.thumbs.insert(OVERVIEW_THUMB.into(), thumb);
        }
        [c, panel]
    }

    /// What the OVERVIEW tab's list shows (`0x441480`): its heading and a
    /// line for every type of unit, how many each side came with and what
    /// they are worth together. Each is a layout, where to draw it from the
    /// list's corner, and its words; the list's box cuts what sticks out.
    pub fn overview(
        &self,
        strings: &moo3_data::Strings,
    ) -> Vec<(&'static str, [f32; 2], ScreenContent)> {
        if self.details {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut y = -self.kinds.above(overview_fit());
        let mut add = |(layout, at, high): (&'static str, [f32; 2], f32), c| {
            if y < OVERVIEW_ROOM && y + high > 0.0 {
                out.push((layout, [-at[0], y - at[1]], c));
            }
            y += high;
        };
        add(OVERVIEW_HEADER, ScreenContent::default());
        let ours = usize::from(!self.attacking);
        let [ours, theirs] = [ours, 1 - ours].map(|i| self.standing()[i]);
        for (kind, name) in fighters(strings).into_iter().enumerate() {
            let mut c = ScreenContent::default();
            let worth = |(n, worth): (usize, i64)| format!("{n}/{worth}");
            let words = [
                ("UnitTypR", name),
                ("OurUnitR", worth(ours[kind])),
                ("ThrUnitR", worth(theirs[kind])),
            ];
            c.view.texts.extend(words.map(|(r, w)| (r.to_owned(), w)));
            add(OVERVIEW_LINE, c);
        }
        out
    }

    /// The rows that tell of the battle once it is over, and their list's
    /// scroll bar (`0x43ff70`): where it was fought and who went first, each
    /// line heard, and then the side's account.
    pub fn information(
        &self,
        state: &GameState,
        strings: &moo3_data::Strings,
    ) -> Option<(Vec<Told>, Bar)> {
        let report = self.report.as_ref()?;
        let b = &self.battle;
        let (first, key) = if b.attacker_first {
            (b.empires[0], ("GRCINIAT", "Attacker - %empireName%"))
        } else {
            (b.empires[1], ("GRCINIDF", "Defender - %empireName%"))
        };
        let name = crate::scheduler::empire_name(state, first);
        // The region is numbered from 0 here, unlike on a planet's own
        // screen (original bug 191).
        let region = b.region.to_string();
        let mut content = ScreenContent::default();
        let told = [
            (
                "ThtrBatR#2",
                filled(
                    strings,
                    ("GRCREGTH", "Region %regionIdx%"),
                    "%regionIdx%",
                    &region,
                ),
            ),
            ("DomTerrR#2", column(b.terrain).to_owned()),
            ("FldTypeR#2", column(b.field).to_owned()),
            ("InitiveR#2", filled(strings, key, "%empireName%", &name)),
        ];
        let told = told.map(|(rect, words)| (rect.to_owned(), words));
        content.view.texts.extend(told);
        let mut rows = vec![Told {
            layout: THEATER.0,
            content,
            high: THEATER.1,
            words: None,
        }];
        rows.extend(report.told().map(|line| {
            // The new lines in the account's words show as spaces.
            let words = line.replace('\n', " ");
            let mut content = ScreenContent::default();
            content.view.texts.insert(TOLD_RECT.into(), words.clone());
            content.view.top.push(TOLD_RECT.into());
            Told {
                layout: TOLD,
                content,
                high: 0.0,
                words: Some(words),
            }
        }));
        Some((rows, report.bar))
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

/// The two coloured parts of the map, the attacker's `share` of it from the
/// left and the defender's the rest, as where each starts and how wide it is
/// (`0x43fda0`). They lie under the map's picture, a black cover that lets
/// them through where it has a line.
pub fn map_parts(wide: f32, share: f32) -> [(f32, f32); 2] {
    let taken = (wide * share).trunc();
    [(0.0, taken), (taken, wide - taken)]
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
            region: 0,
            terrain: 10,
            field: 7,
            attacker_first: true,
            special: Default::default(),
            species: [0, 1],
            value: 0,
            rng: moo3_core::rng::GameRng::new(5),
        };
        (record, tables)
    }

    const NAMED: [&str; 2] = ["Attacker Trap", "Defender Rush"];

    /// Each side's account (`0x5978a0`), with the original's words.
    #[test]
    fn a_side_gives_its_own_account_of_the_battle() {
        let (mut record, _) = reported();
        record.special = [[false, true, true], [true, false, true]];
        record.before[0].units = 32;
        record.after[0].units = 30;
        record.after[0].kinds[unit::MOBILE] = (21, 458);
        record.after[0].kinds[unit::PSYOPS] = (4, 8);
        record.after[0].kinds[unit::COUNT - 1] = (5, 9);
        let tally = |fired, missed, stopped, wounded| ground::Tally {
            fired,
            missed,
            stopped,
            wounded,
            killed: 0,
        };
        record.tallies = [tally(50, 4, 3, 2), tally(9, 20, 10, 20)];
        let strings = moo3_data::Strings::default();
        let ours = account(&record, true, NAMED, &strings);
        assert_eq!(
            ours,
            [
                "Ground units in Battle: 32",
                "Survivors: 30",
                "Tactics: Attacker Trap  result: Succeeded",
                "EnemyTactics: Defender Rush  result: Succeeded",
                "Biological , Chemical ",
                "Battleground: Surface",
                "Shots fired: 50 Hits on enemy: 20 Hits deflected by enemy: 10",
                "Enemy Shots fired: 9 Hits deflected by us: 3 Hits damaging us: 2",
                "Our forces:   Infantry: 0\n  Marine: 0\n  Mobile: 21\n  Armor: 0\n  \
                 Battleoids: 0\n  Militia : 0\n  Support: 9\n",
                "Their forces:   Infantry: 0\n  Marine: 0\n  Mobile: 0\n  Armor: 0\n  \
                 Battleoids: 0\n  Militia : 0\n  Support: 0\n",
            ]
        );
        let theirs = account(&record, false, NAMED, &strings);
        assert_eq!(theirs[2], "Tactics: Defender Rush  result: Succeeded");
        assert_eq!(theirs[4], "Special weapons: Nuclear , Chemical ");
        assert!(theirs[6].starts_with("Shots fired: 9 Hits on enemy: 2 "));
        record.special = Default::default();
        let none = account(&record, true, NAMED, &strings);
        assert_eq!(none[4], "Special weapons: None");
    }

    #[test]
    fn the_map_shows_whose_share_of_the_planet_is_whose() {
        // Two regions of five taken; part pixels go to the defender.
        assert_eq!(map_parts(303.0, 0.4), [(0.0, 121.0), (121.0, 182.0)]);
        assert_eq!(map_parts(303.0, 0.0), [(0.0, 0.0), (0.0, 303.0)]);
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
        assert!(Report::new(&record, EmpireId(3), NAMED, &tables, &strings).is_none());
        let mut r = Report::new(&record, EmpireId(1), NAMED, &tables, &strings).unwrap();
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

    /// Militia have the attacker's equipment on the DETAILS tab too.
    #[test]
    fn militia_show_the_attackers_equipment() {
        let (record, _) = reported();
        let [attacker, defender] = record.empires;
        let w = Window::open(&record, defender);
        let of = |kind| {
            let mut t = ground::Trooper::default();
            t.rows.kind = kind;
            w.arms_of((defender, t))
        };
        assert_eq!(of(unit::MILITIA), attacker);
        assert_eq!(of(unit::INFANTRY), defender);
    }

    /// QA's battle at Pinell IV: 22 mobile units worth 480 against 7 militia
    /// worth 70, of which 21 worth 456 and none are left.
    #[test]
    fn the_units_and_the_map_count_down_as_the_report_plays() {
        let (mut record, tables) = reported();
        record.before[0].kinds[unit::MOBILE] = (22, 480);
        record.after[0].kinds[unit::MOBILE] = (21, 456);
        record.before[1].kinds[unit::MILITIA] = (7, 70);
        // The planet is not in this galaxy, so the map stays as it was.
        record.holders = vec![EmpireId(2), EmpireId(1)];
        let state = GameState::new(5, &Default::default());
        let strings = moo3_data::Strings::default();
        let me = EmpireId(1);
        let mut w = Window::open(&record, me);
        let shown = |w: &Window| {
            let [ours, theirs] = w.standing();
            (ours[unit::MOBILE], theirs[unit::MILITIA])
        };
        assert_eq!(shown(&w), ((22, 480), (7, 70)));
        let r = Report::new(&record, me, NAMED, &tables, &strings).unwrap();
        // The first line lasts four seconds and the other six one each.
        let first = r.lines[0].0.clone();
        let long = |t: &str| (t == first).then_some(4.0);
        w.fought(&record, r);
        let play = |w: &mut Window, dt| {
            w.report_mut().unwrap().advance(dt, long);
        };
        play(&mut w, 0.0);
        let start = w.moving(&state);
        assert_eq!(shown(&w), ((22, 480), (7, 70)));
        // Halfway each is cut to a whole number.
        play(&mut w, 5.0);
        assert_eq!(shown(&w), ((21, 468), (3, 35)));
        assert!(w.moving(&state) != start);
        assert_eq!(w.overview(&strings).len(), 7);
        play(&mut w, 5.0);
        assert!(w.report().unwrap().over());
        assert_eq!(shown(&w), ((21, 456), (0, 0)));
        assert_eq!(w.attacker_share(&state), 0.5);
    }

    #[test]
    fn after_the_battle_the_window_shows_its_report() {
        let (record, tables) = reported();
        let strings = moo3_data::Strings::default();
        let me = EmpireId(2);
        let mut r = Report::new(&record, me, NAMED, &tables, &strings).unwrap();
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
        let [c, _] = w.content(&state, &strings);
        assert_eq!(c.view.texts[READY], "DONE");
        assert!(!c.view.scroll.contains_key(REPORT_LIST));
        // Where it was fought, and the defender's two lines so far.
        let tags = moo3_sim::radio::report(&record, false, &tables);
        let (rows, bar) = w.information(&state, &strings).unwrap();
        let told = |rows: &[Told]| -> Vec<String> {
            rows.iter().filter_map(|r| r.words.clone()).collect()
        };
        assert_eq!(told(&rows), tags[..2]);
        assert_eq!(bar, Bar::END);
        let first = &rows[0].content.view.texts;
        assert_eq!(first["ThtrBatR#2"], "Region 0");
        assert_eq!(first["DomTerrR#2"], "Plain");
        assert_eq!(first["FldTypeR#2"], "Surface");
        assert!(first["InitiveR#2"].starts_with("Attacker - "));
        assert_eq!(w.report().map(|r| r.heard().count()), Some(2));
        assert!(c.view.hide.iter().any(|h| h == REPORT_LIST));
        // The list goes to its end with each line; the wheel moves it, and
        // so does its bar.
        let fit = told_fit(400.0, 140.0);
        w.wheel(-1);
        let up = w.information(&state, &strings).unwrap().1;
        assert!(up.above(fit) < 260.0);
        w.list_click(REPORT_BOX, [190.0, 135.0], [197.0, 140.0]);
        let down = w.information(&state, &strings).unwrap().1;
        assert_eq!(down.above(fit), 260.0);
        w.wheel(-1);
        // The account follows once the last line has been heard.
        w.report_mut().unwrap().advance(99.0, |_| None);
        let (rows, bar) = w.information(&state, &strings).unwrap();
        let lines = told(&rows);
        assert_eq!((lines.len(), bar), (tags.len() + 10, Bar::END));
        assert_eq!(lines[tags.len()], "Ground units in Battle: 0");
        assert!(!lines.last().unwrap().contains('\n'));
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
        let [c, o] = w.content(&state, &strings);
        assert_eq!(c.view.radio["ClltDmgR"], 2);
        assert!(!c.view.checks["WpnAuthR/RBtnR001"]);
        assert!(!c.view.texts["GravPrfR@0,32#2"].is_empty());
        // Nothing is noted, and the turns fought so far end the list.
        assert_eq!(c.view.texts["MessgesR#2"], "");
        assert_eq!(c.view.texts["TrnsCntH#2"], "2");
        assert_eq!(c.view.scroll[REPORT_LIST], Bar::default());
        assert!(o.tables.is_empty());
        // Low is lit at first, whatever the plan drawn.
        assert_eq!(c.view.radio[INTENSITY], 0);
        // Its heading and six lines, the sixth cut by the list's foot.
        let over = w.overview(&strings);
        assert_eq!((over.len(), over[0].1), (7, [-48.0, -37.0]));
        assert_eq!(over[1].1, [-100.0, 28.0 - 100.0]);
        assert_eq!(over[1].2.view.texts["OurUnitR"], "2/18");
        assert_eq!(over[1].2.view.texts["ThrUnitR"], "1/9");
        assert_eq!(over[2].2.view.texts["UnitTypR"], "Marine");
        assert_eq!(over[6].2.view.texts["UnitTypR"], "Militia ");
        // It scrolls to the last line, in which the rest count together.
        for _ in 0..5 {
            w.list_click(OVERVIEW_LIST, [255.0, 120.0], [263.0, 129.0]);
        }
        let last = w.overview(&strings).pop().unwrap();
        assert_eq!(last.2.view.texts["UnitTypR"], "Support");
        assert_eq!(last.1[1], 129.0 - 17.0 - 100.0);
        // The plan box lists the plans the side may choose.
        let (lines, now) = w.plan_list(&state, &strings).unwrap();
        assert!(lines.len() > now + 1 && lines.iter().all(|l| !l.is_empty()));
        w.pick_plan(&state, now + 1);
        assert_eq!(w.plan_list(&state, &strings).unwrap().1, now + 1);
        // One fought at high intensity lights High, one at low Low, and one
        // that leaves it open neither.
        let limits = state.races.as_ref().unwrap().ground.plan_limits.clone();
        let mut lit = 0;
        for (i, p) in w.plans(&state).into_iter().enumerate() {
            match limits[usize::from(p)].intensity {
                Intensity::High => lit = 1,
                Intensity::Low => lit = 0,
                Intensity::Either => {}
            }
            w.pick_plan(&state, i);
            let [c, _] = w.content(&state, &strings);
            assert_eq!(c.view.radio[INTENSITY], lit, "plan {p}");
        }
        w.pick_plan(&state, now + 1);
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
        let [c, o] = d.content(&state, &strings);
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
        // Its six lines wait for the button to be let go, not the bar.
        let lines = d.detail_lines(size);
        assert_eq!((lines.len(), lines[5]), (6, [[0.0, 94.0], [248.0, 18.0]]));
        assert!(w.detail_lines(size).is_empty(), "the other tab");
        // A force cannot be picked; a unit can.
        at(&mut d, UNIT_LIST, [50.0, 45.0]);
        assert_eq!((d.picked, d.folded.len()), (None, 1));
        at(&mut d, UNIT_LIST, [50.0, 45.0]);
        at(&mut d, UNIT_LIST, [50.0, 63.0]);
        assert_eq!(d.picked, Some(3));
        let [c, _] = d.content(&state, &strings);
        assert!(!c.view.texts["TrpTypeR@6,3#2"].is_empty());
        assert!(!c.view.texts["NumHitPR@6,223#2"].is_empty());
        assert!(c.view.hide.contains(&"BatFPrfR@6,280".to_owned()));
        // A heading folds away what is under it, and the pick stays.
        at(&mut d, UNIT_LIST, [50.0, 27.0]);
        let [c, o] = d.content(&state, &strings);
        assert_eq!(words(&o.tables[0])[1..3], ["OURS:", "THEIRS:"]);
        assert!(!c.view.texts["TrpTypeR@6,3#2"].is_empty());
        at(&mut d, UNIT_LIST, [50.0, 27.0]);
        // Both lists scroll to their ends.
        for _ in 0..5 {
            at(&mut d, UNIT_LIST, [255.0, 120.0]);
            at(&mut d, FIGURES, [255.0, 120.0]);
        }
        let [c, o] = d.content(&state, &strings);
        assert_eq!(words(&o.tables[0]).last().unwrap(), "Infantry 2");
        assert!(!c.view.hide.contains(&"BatFPrfR@6,280".to_owned()));
        assert!(c.view.hide.contains(&"TrpTypeR@6,3".to_owned()));
    }
}
