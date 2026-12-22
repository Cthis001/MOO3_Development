//! The combat scheduler (`CombatSchedulerScreen.dat`, plan 6.5): before a
//! turn's space battles are shown, the player picks for each battle they
//! are in how they take part (cede it to the computer, watch it or
//! control it) and their side's mission, from those open to it. The
//! original's screen is `0x47f840` (the space phase); its rows are the
//! `comEntry` layout, and its actions go out as `tCombatSchedulerActions`.
//!
//! The port plays the turn before the screen shows, so a new mission plays
//! the turn again with it (as a battle order does), and the row shows what
//! then came of the battle.

use moo3_core::EmpireId;
use moo3_sim::battle_missions::{Came, Scheduled};
use moo3_sim::GameState;

use crate::main_screen::{ScreenContent, Table};

/// The screen, and the layout of one battle's row on it.
pub const LAYOUT: &str = "schedule";
pub const ENTRY: &str = "comEntry";
/// Where the row's layout puts it, and how big it is.
pub const ENTRY_AT: [f32; 2] = [21.0, 292.0];
pub const ENTRY_SIZE: [f32; 2] = [745.0, 90.0];
/// The rows go in the list's box (`combatBx`): the frame at 11, 6, the
/// list at 2, 63 in it and the box 25 down the list.
pub const LIST_AT: [f32; 2] = [13.0, 94.0];
pub const STEP: f32 = 97.0;
/// As many rows as the box holds.
pub const SHOWN: usize = 4;
/// NEXT PHASE and CEDE CONTROL AND COMMIT ALL REMAINING BATTLES, on the
/// screen.
pub const NEXT_PHASE: ([f32; 2], [f32; 2]) = ([633.0, 557.0], [112.0, 20.0]);
pub const CEDE_ALL: ([f32; 2], [f32; 2]) = ([46.0, 557.0], [275.0, 20.0]);
/// The how-to-take-part and mission radio groups in a row, by where they
/// sit in it, and where their three buttons sit in them.
pub const MODE_GROUP: (f32, f32) = (82.0, 118.0);
pub const ACTION_GROUP: (f32, f32) = (198.0, 133.0);
const BUTTONS_Y: [f32; 3] = [13.0, 38.0, 62.0];
const BUTTON_HIGH: f32 = 16.0;
/// The mission buttons, by name and place in `CmbtActR`.
const ACTION_BUTTONS: [&str; 3] = ["RBtnR001@9,13", "RBtnR002@9,38", "RBtnR003@9,62"];

/// The missions' names (`SCHACT00` to `SCHACT04`), as the English strings
/// have them.
pub const MISSION_TAGS: [(&str, &str); 5] = [
    ("SCHACT00", "Assault Planet"),
    ("SCHACT01", "Intercept Fleet"),
    ("SCHACT02", "Blockade Planet"),
    ("SCHACT03", "Defend Planet"),
    ("SCHACT04", "Hold Position"),
];

/// How the player takes part in a battle, in the order of the row's
/// buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The computer fights it and it is not shown.
    Cede,
    /// It is shown, without orders.
    Watch,
    /// It is shown, and the player leads their side.
    Control,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Cede, Mode::Watch, Mode::Control];
}

/// One battle on the screen, as the player sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub battle: Scheduled,
    /// The player's side, and the main empire of the other.
    pub side: usize,
    pub against: EmpireId,
    /// The missions open to the player's side, in code order: as many as
    /// the row's three buttons.
    pub missions: Vec<u8>,
    pub mode: Mode,
}

impl Row {
    /// The player's mission.
    pub fn mission(&self) -> u8 {
        self.battle.missions[self.side]
    }
}

/// The turn's battles `me` is in, keeping how they take part in those
/// already on the screen. A player cedes a battle to the computer until
/// they say otherwise: the original's row reads the empire's participation
/// from the battle and takes 2, Cede Control, when it has none
/// (`0x4746c0`, drawn by `0x47ff30`).
pub fn rows(schedule: &[Scheduled], me: EmpireId, before: &[Row]) -> Vec<Row> {
    schedule
        .iter()
        .filter_map(|b| {
            let side = b.side_of(me)?;
            let missions: Vec<u8> = (0u8..5)
                .filter(|&m| b.open[side][usize::from(m)])
                .take(ACTION_BUTTONS.len())
                .collect();
            let mode = before
                .iter()
                .find(|r| r.battle.star == b.star && r.against == b.empires[1 - side])
                .map_or(Mode::Cede, |r| r.mode);
            Some(Row {
                battle: b.clone(),
                side,
                against: b.empires[1 - side],
                missions,
                mode,
            })
        })
        .collect()
}

/// What a click on the screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Mode(usize, Mode),
    /// A row's mission button, by its place among the row's missions.
    Mission(usize, usize),
    NextPhase,
    CedeAll,
}

fn inside(p: [f32; 2], (at, size): ([f32; 2], [f32; 2])) -> bool {
    (0..2).all(|i| (at[i]..at[i] + size[i]).contains(&p[i]))
}

/// What is under a point of the screen, with `rows` rows on it.
pub fn click(p: [f32; 2], rows: usize) -> Option<Click> {
    if inside(p, NEXT_PHASE) {
        return Some(Click::NextPhase);
    }
    if inside(p, CEDE_ALL) {
        return Some(Click::CedeAll);
    }
    let [x, y] = [p[0] - LIST_AT[0], p[1] - LIST_AT[1]];
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let row = (y / STEP) as usize;
    let y = y - row as f32 * STEP;
    if row >= rows.min(SHOWN) || y >= ENTRY_SIZE[1] {
        return None;
    }
    let button = BUTTONS_Y
        .iter()
        .position(|&b| (b..b + BUTTON_HIGH).contains(&y))?;
    let within = |(left, wide): (f32, f32)| (left..left + wide).contains(&x);
    if within(MODE_GROUP) {
        Some(Click::Mode(row, Mode::ALL[button]))
    } else if within(ACTION_GROUP) {
        Some(Click::Mission(row, button))
    } else {
        None
    }
}

/// Where row `i` goes, as an origin for the row's layout.
pub fn row_origin(i: usize) -> [f32; 2] {
    [
        LIST_AT[0] - ENTRY_AT[0],
        LIST_AT[1] + STEP * i as f32 - ENTRY_AT[1],
    ]
}

/// The box right of TIME REMAINING (its text is `TimerT`).
pub const TIMER: &str = "rect@740,40";

/// The screen's own words: how many battles, and the time left when the
/// player's options give the scheduler a time limit.
pub fn screen_content(rows: usize, left: Option<u64>) -> ScreenContent {
    let mut c = ScreenContent::default();
    let words = match rows {
        1 => "1 BATTLE".to_owned(),
        n => format!("{n} BATTLES"),
    };
    c.view.texts.insert("NumBttlR".into(), words);
    c.view.texts.insert(TIMER.into(), time_left(left));
    c
}

/// The time left as the original writes it: minutes, a colon and two
/// figures of seconds (`0x4b63c0`); nothing with no time limit.
pub fn time_left(left: Option<u64>) -> String {
    left.map(|s| format!("{}:{:02}", s / 60, s % 60))
        .unwrap_or_default()
}

/// The scheduler's clock (`0x4b63c0`): it starts at the options' time
/// limit, shows each second down to 0:00, and a second after that the
/// screen cedes and commits every battle left. `limit` is in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub limit: u64,
}

impl Clock {
    /// The clock for the options' scheduler setting, -1 being none.
    pub fn of(seconds: i32) -> Option<Clock> {
        u64::try_from(seconds).ok().map(|limit| Clock { limit })
    }

    /// The seconds shown after `elapsed` whole seconds.
    pub fn shown(self, elapsed: u64) -> u64 {
        self.limit.saturating_sub(elapsed)
    }

    /// Whether the time is up after `elapsed` whole seconds: the original
    /// counts down past 0 to -1 before it acts.
    pub fn up(self, elapsed: u64) -> bool {
        elapsed > self.limit
    }
}

/// One row's words, buttons and players. `names` gives an empire's name,
/// `labels` the missions' names and `star` the system's.
pub fn row_content(
    state: &GameState,
    row: &Row,
    labels: &[String; 5],
    star: String,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let name = |id: EmpireId| state.empire(id).map(|e| e.name.clone()).unwrap_or_default();
    let v = &mut c.view;
    v.texts.insert("SysNameR/@0,5".into(), star);
    let mode = Mode::ALL.iter().position(|&m| m == row.mode).unwrap_or(2);
    v.radio.insert("ParModeR".into(), mode);
    for (i, button) in ACTION_BUTTONS.iter().enumerate() {
        let words = row
            .missions
            .get(i)
            .map(|&m| labels[usize::from(m)].clone())
            .unwrap_or_default();
        v.texts.insert(format!("CmbtActR/{button}"), words);
    }
    if let Some(i) = row.missions.iter().position(|&m| m == row.mission()) {
        v.radio.insert("CmbtActR".into(), i);
    }
    let (mine, theirs) = (row.side, 1 - row.side);
    let strength = &row.battle.strength;
    v.texts
        .insert("FriendsR/@105,4".into(), strength[mine].to_string());
    v.texts
        .insert("HostileR/@105,4".into(), strength[theirs].to_string());
    v.texts.insert("AllysBkg/@23,2".into(), String::new());
    let status = match row.battle.came {
        Came::Fought(_) => "BATTLE",
        Came::CalledOff => "NO BATTLE",
        Came::Won(s, _) if s == mine => "PLANET TAKEN",
        Came::Won(..) => "PLANET LOST",
    };
    v.texts.insert("StatusR".into(), status.into());
    v.hide.push("CommitR".into());
    for (side, rect) in [(mine, "AllysRct"), (theirs, "HostlRct")] {
        // The names start on the list's first line (cthis's audit: the
        // empty heading line pushed them down).
        let mut table = Table::new(rect, &[0], &[]);
        table.rows = row.battle.sides[side]
            .iter()
            .map(|&e| vec![name(e)])
            .collect();
        c.tables.push(table);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::StarId;

    #[test]
    fn the_time_limit_counts_down_then_runs_out() {
        assert_eq!(Clock::of(-1), None);
        let c = Clock::of(120).unwrap();
        assert_eq!(time_left(Some(c.shown(0))), "2:00");
        assert_eq!(time_left(Some(c.shown(55))), "1:05");
        assert_eq!(time_left(Some(c.shown(120))), "0:00");
        assert!(!c.up(120));
        assert!(c.up(121));
        assert_eq!(time_left(Some(c.shown(500))), "0:00");
        let shown = screen_content(2, None);
        assert_eq!(shown.view.texts.get(TIMER).map(String::as_str), Some(""));
        let shown = screen_content(2, Some(61));
        assert_eq!(
            shown.view.texts.get(TIMER).map(String::as_str),
            Some("1:01")
        );
    }

    fn battle(open: [bool; 5]) -> Scheduled {
        Scheduled {
            star: StarId(3),
            empires: [EmpireId(1), EmpireId(2)],
            sides: [vec![EmpireId(1)], vec![EmpireId(2), EmpireId(4)]],
            ships: [2, 3],
            strength: [2, 4],
            open: [[false, true, false, true, false], open],
            computer: [3, 1],
            missions: [3, 1],
            came: Came::Fought(Some(0)),
        }
    }

    #[test]
    fn a_row_offers_its_sides_open_missions() {
        let b = battle([true, true, true, false, false]);
        let mine = rows(std::slice::from_ref(&b), EmpireId(4), &[]);
        assert_eq!(mine.len(), 1);
        let r = &mine[0];
        assert_eq!((r.side, r.against, r.mission()), (1, EmpireId(1), 1));
        assert_eq!(r.missions, [0, 1, 2]);
        assert_eq!(r.mode, Mode::Cede);
        // Not in it: no row.
        assert!(rows(std::slice::from_ref(&b), EmpireId(9), &[]).is_empty());
        // The turn played again keeps how the player takes part.
        let mut was = mine.clone();
        was[0].mode = Mode::Control;
        assert_eq!(rows(&[b], EmpireId(4), &was)[0].mode, Mode::Control);
    }

    #[test]
    fn clicks_find_the_buttons() {
        let first = [LIST_AT[0] + 82.0 + 20.0, LIST_AT[1] + 13.0 + 4.0];
        assert_eq!(click(first, 2), Some(Click::Mode(0, Mode::Cede)));
        let second_row_action = [LIST_AT[0] + 198.0 + 30.0, LIST_AT[1] + STEP + 62.0 + 2.0];
        assert_eq!(click(second_row_action, 2), Some(Click::Mission(1, 2)));
        // A third row that is not there, and the space between buttons.
        assert_eq!(click([first[0], first[1] + 2.0 * STEP], 2), None);
        assert_eq!(click([first[0], LIST_AT[1] + 31.0], 2), None);
        assert_eq!(click([640.0, 560.0], 0), Some(Click::NextPhase));
        assert_eq!(click([50.0, 560.0], 0), Some(Click::CedeAll));
    }
}
