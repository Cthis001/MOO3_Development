//! The combat scheduler (`CombatSchedulerScreen.dat`, plan 6.5): before a
//! turn's space battles are shown, the player picks for each battle they
//! are in how they take part (cede it to the computer, watch it or
//! control it) and their side's mission, from those open to it. The
//! original's screen is `0x47f840` (the space phase); its rows are the
//! `comEntry` layout, and its actions go out as `tCombatSchedulerActions`.
//!
//! The port plays the turn before the screen shows, so a new mission plays
//! the turn again with it (as a battle order does). A row says nothing of
//! what came of its battle until it is committed: a ceded one is finished
//! at once, one to watch or control when its battle view closes. A finished
//! row is the `resEntry` of the `combatResults` layout (`0x482a80`).

use std::collections::BTreeSet;

use moo3_core::{EmpireId, StarId};
use moo3_net::Meeting;
use moo3_sim::battle::BattleRecord;
use moo3_sim::battle_missions::Scheduled;
use moo3_sim::empire::Controller;
use moo3_sim::galaxy::StarKind;
use moo3_sim::{Edition, GameState};

use crate::main_screen::ScreenContent;
use crate::screen::View;

/// The screen, and the layout of one battle's row on it.
pub const LAYOUT: &str = "schedule";
pub const ENTRY: &str = "comEntry";
/// The layout of a finished battle's row (`resEntry`, placed as the other).
pub const RESULT: &str = "combatResults";
/// What shows round the row picked: the rows' size.
pub const OUTLINE: &str = "outline";
const OUTLINE_AT: [f32; 2] = [16.0, 375.0];
/// Where the row's layout puts it, and how big it is.
pub const ENTRY_AT: [f32; 2] = [21.0, 292.0];
pub const ENTRY_SIZE: [f32; 2] = [745.0, 90.0];
/// The rows go in the middle of the list's box (`combatBx`, 759 wide): the
/// frame at 11, 6, the list at 2, 63 in it and the box 25 down the list.
pub const LIST_AT: [f32; 2] = [20.0, 94.0];
pub const STEP: f32 = 97.0;
/// That box: the pointer is on the list anywhere in it.
pub const LIST_BOX: [[f32; 2]; 2] = [[13.0, 94.0], [759.0, 393.0]];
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
/// A row's COMMIT, in the row.
pub const COMMIT: ([f32; 2], [f32; 2]) = ([659.0, 65.0], [79.0, 20.0]);
/// The arrows of the list's scroll bar, on the screen.
pub const LIST_UP: ([f32; 2], [f32; 2]) = ([772.0, 69.0], [15.0, 15.0]);
pub const LIST_DOWN: ([f32; 2], [f32; 2]) = ([772.0, 483.0], [15.0, 15.0]);
/// The list's scroll bar, and those of a row's friends and enemies, as
/// their thumbs name them.
const LIST_BAR: &str = "hook";
const ROW_BARS: [&str; 2] = ["AllysShk", "HostlShk"];
/// A computer player's name (`0x769330(0, 15, 0)`).
pub const COMPUTER: [u8; 3] = [0, 123, 0];
/// Where a row not finished has the player's own name.
const OWN_NAME: &str = "AllysBkg/@23,2";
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
    /// The player, on that side with or without allies.
    pub me: EmpireId,
    /// Committed and fought: the row shows what came of it.
    pub done: bool,
    /// In a network game, the player has committed to a battle that is not
    /// over; and so has everyone on their side (`0x481750`).
    pub committed: bool,
    pub progress: bool,
    /// The strengths as the player last came back from SYSTEM VIEW, which the
    /// row keeps for the rest of the turn.
    pub counted: Option<[Vec<usize>; 2]>,
}

impl Row {
    /// The strengths counted again, by the missions as they are now: RETURN TO
    /// COMBAT SCHEDULER does so for the row picked (`0x47f2ad`).
    pub fn count_again(&mut self) {
        self.battle.strength = self.battle.recount.clone();
        self.counted = Some(self.battle.recount.clone());
    }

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
            let was = before
                .iter()
                .find(|r| r.battle.star == b.star && r.against == b.empires[1 - side]);
            let counted = was.and_then(|r| r.counted.clone());
            let mut battle = b.clone();
            if let Some(strength) = &counted {
                battle.strength.clone_from(strength);
            }
            Some(Row {
                battle,
                side,
                against: b.empires[1 - side],
                missions,
                mode: was.map_or(Mode::Cede, |r| r.mode),
                me,
                done: was.is_some_and(|r| r.done),
                committed: was.is_some_and(|r| r.committed),
                progress: was.is_some_and(|r| r.progress),
                counted,
            })
        })
        .collect()
}

/// [`rows`] for a game played by `edition`. In one of version 1.3 the strengths
/// are always those the sides start the battle with ([`Scheduled::recount`]), so
/// a planet a person chose to assault counts from the start.
pub fn rows_of(edition: Edition, all: &[Scheduled], me: EmpireId, before: &[Row]) -> Vec<Row> {
    let mut rows = rows(all, me, before);
    if !edition.is_original() {
        rows.iter_mut().for_each(Row::count_again);
    }
    rows
}

/// Whether row `i` waits for another battle to be over (`0x4748d0`): one
/// before it that a task force of it is in too ([`Scheduled::waits`]). `over`
/// is what the host of a network game has told of as over: there a battle can
/// wait for one the player is not in, which has no row. None in a game alone.
pub fn waits(rows: &[Row], i: usize, over: Option<&BTreeSet<Meeting>>) -> bool {
    let Some(row) = rows.get(i).filter(|r| !r.done) else {
        return false;
    };
    row.battle.waits.iter().any(|&empires| {
        let star = row.battle.star;
        let its = |r: &&Row| r.battle.star == star && r.battle.empires == empires;
        match (rows.iter().find(its), over) {
            (Some(r), _) if r.done => false,
            (_, Some(over)) => !over.contains(&Meeting { star, empires }),
            (row, None) => row.is_some(),
        }
    })
}

/// What a click on the screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Mode(usize, Mode),
    /// A row's mission button, by its place among the row's missions.
    Mission(usize, usize),
    /// A row's COMMIT.
    Commit(usize),
    /// Anywhere else on a row, which picks it.
    Row(usize),
    /// The list one row up or down.
    Scroll(bool),
    NextPhase,
    CedeAll,
    SystemView,
}

pub(crate) fn inside(p: [f32; 2], (at, size): ([f32; 2], [f32; 2])) -> bool {
    (0..2).all(|i| (at[i]..at[i] + size[i]).contains(&p[i]))
}

/// The place in the list of the row under a point of the screen, and the
/// point in the row.
pub(crate) fn on_row(p: [f32; 2]) -> Option<(usize, [f32; 2])> {
    let [x, y] = [p[0] - LIST_AT[0], p[1] - LIST_AT[1]];
    if !(0.0..ENTRY_SIZE[0]).contains(&x) || y < 0.0 {
        return None;
    }
    let place = (y / STEP) as usize;
    let y = y - place as f32 * STEP;
    (place < SHOWN && y < ENTRY_SIZE[1]).then_some((place, [x, y]))
}

/// What is under a point of the screen, with these rows in its list from
/// the `first` on.
pub fn click(p: [f32; 2], rows: &[Row], first: usize) -> Option<Click> {
    if inside(p, NEXT_PHASE) {
        return Some(Click::NextPhase);
    }
    if inside(p, CEDE_ALL) {
        return Some(Click::CedeAll);
    }
    if inside(p, SYSTEM_VIEW) {
        return Some(Click::SystemView);
    }
    if inside(p, LIST_UP) || inside(p, LIST_DOWN) {
        return Some(Click::Scroll(inside(p, LIST_DOWN)));
    }
    let (place, [x, y]) = on_row(p)?;
    let i = first + place;
    if rows.get(i).map(|r| r.done || r.progress)? {
        return Some(Click::Row(i));
    }
    if inside([x, y], COMMIT) {
        return Some(Click::Commit(i));
    }
    let button = BUTTONS_Y
        .iter()
        .position(|&b| (b..b + BUTTON_HIGH).contains(&y));
    let within = |(left, wide): (f32, f32)| (left..left + wide).contains(&x);
    Some(match button {
        Some(b) if within(MODE_GROUP) => Click::Mode(i, Mode::ALL[b]),
        // A hidden one takes no click.
        Some(b) if within(ACTION_GROUP) && b < rows[i].missions.len() => Click::Mission(i, b),
        _ => Click::Row(i),
    })
}

/// Where the player is in the turn's space phase.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Phase {
    /// Whose phase it is, and the combat timer in minutes, if any.
    pub me: Option<EmpireId>,
    pub timer: Option<u32>,
    /// Battles the player may still watch or control this turn; none for
    /// no limit (`0x9d91e8`).
    pub combats: Option<u32>,
    /// The row picked (`0x958710`), and the first one the list shows.
    pub picked: usize,
    pub first: usize,
    /// The row with the outline. A press puts it on the picked one, and Up
    /// and Down move it alone (`0x705520`): SYSTEM VIEW stays with the row
    /// pressed.
    pub outlined: usize,
    /// A row has been pressed. The top one is picked from the start, but only
    /// a press lights SYSTEM VIEW (`0x484940`).
    pub pressed: bool,
    /// A battle to watch or control has ceded those above it (`0x9eb9a0`).
    pub ceded: bool,
    /// The `CEDEALL` question is up.
    pub asking: bool,
    /// The row whose battle is on the screen.
    pub showing: Option<usize>,
    /// The picked battle's system is up in the list's place.
    pub system: bool,
}

impl Phase {
    /// Up or Down with the pointer on the list of `rows`: the outline goes a
    /// row, and the list with it once it is out of sight (`0x705260`).
    pub fn outline_by(&mut self, by: isize, rows: usize) {
        let to = self.outlined.checked_add_signed(by).filter(|i| *i < rows);
        if let Some(to) = to {
            self.outlined = to;
            self.first = self.first.clamp((to + 1).saturating_sub(SHOWN), to);
        }
    }

    /// How SYSTEM VIEW stands: lit while the row pressed last is on Assault
    /// Planet and not yet committed.
    pub fn system_button(&self, rows: &[Row]) -> SystemButton {
        let open =
            |r: &&Row| !r.done && !r.committed && r.mission() == moo3_sim::battle_missions::ASSAULT;
        match rows.get(self.picked).filter(|_| self.pressed).filter(open) {
            None => SystemButton::Off,
            Some(_) if self.system => SystemButton::Back,
            Some(_) => SystemButton::On,
        }
    }

    /// The row whose system is up.
    pub fn viewed<'a>(&self, rows: &'a [Row]) -> Option<&'a Row> {
        let up = self.system_button(rows) == SystemButton::Back;
        rows.get(self.picked).filter(|_| up)
    }
}

/// Commit row `i` (`0x483a40`). The first battle committed in the phase to
/// watch or control cedes and commits every one above it still open
/// (`first`, the original's `0x9eb9a0`, is whether none was before).
/// True when the battle is to be shown; a ceded one is finished.
pub fn commit(rows: &mut [Row], i: usize, first: bool) -> bool {
    let shown = rows[i].mode != Mode::Cede;
    if shown && first {
        for r in rows[..i].iter_mut().filter(|r| !r.done) {
            r.mode = Mode::Cede;
            r.done = true;
        }
    }
    rows[i].done = !shown;
    shown
}

/// Where the row shown in place `i` goes, as an origin for the row's layout.
pub fn row_origin(i: usize) -> [f32; 2] {
    [
        LIST_AT[0] - ENTRY_AT[0],
        LIST_AT[1] + STEP * i as f32 - ENTRY_AT[1],
    ]
}

/// The same for the outline round it.
pub fn outline_origin(i: usize) -> [f32; 2] {
    [
        LIST_AT[0] - OUTLINE_AT[0],
        LIST_AT[1] + STEP * i as f32 - OUTLINE_AT[1],
    ]
}

/// TIME REMAINING, and the box right of it (its text is `TimerT`).
pub const TIME_REMAINING: &str = "rect@627,41";
pub const TIMER: &str = "rect@740,40";
/// The timer's colour in its last ten seconds, when it flashes
/// (`0x769680(0)`).
const HURRY: u64 = 10;
const HURRY_COLOUR: [u8; 3] = [255, 0, 0];

/// The combats left are 229 wide on the original's screen (visual QA of the
/// turn-200 save), which its 16 points overrun here into the phase's name.
const HEADER_POINTS: f32 = 14.0;

/// The words the screen takes from the game's strings, with the English in
/// case there are none.
pub const WORDS: [(&str, &str); 8] = [
    ("CSBTLEFT", "COMBATS LEFT TO CONTROL OR WATCH: "),
    ("SCHVICTR", "VICTORY"),
    ("SCHDFEAT", "DEFEAT"),
    ("SCHDRAW", "DRAW"),
    ("SCHNONE", "NO COMBAT"),
    ("CEDEALL", "Do you wish to cede the rest of your battles?"),
    ("SCHSYSVW", "SYSTEM VIEW for SELECTED BATTLE"),
    ("SCHSCLDR", "RETURN TO COMBAT SCHEDULER"),
];

/// The status of a battle everyone on the player's side has committed to
/// and that is not over (`SCHINPRG`).
pub const IN_PROGRESS: (&str, &str) = ("SCHINPRG", "IN PROGRESS");
/// The status of a battle that [`waits`] for another (`SCHDEPEN`).
pub const WAITING: (&str, &str) = ("SCHDEPEN", "WAITING ON OTHER COMBATS");
/// The strengths of such a battle's sides, which the other may change.
const UNKNOWN: &str = "???";

/// What the screen shows besides its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// Battles the player may still watch or control this turn; none when
    /// the game sets no limit (`0x9d91e8`).
    pub combats: Option<u32>,
    /// Seconds left when the player's options give the scheduler a limit.
    pub time: Option<u64>,
    /// How many rows, the first of them shown, and whether all are done.
    pub rows: usize,
    pub first: usize,
    pub done: bool,
    pub system: SystemButton,
}

/// How SYSTEM VIEW stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SystemButton {
    /// Grey, until a row on Assault Planet is pressed.
    #[default]
    Off,
    On,
    /// The picked battle's system is up in the list's place, and the button
    /// goes back to the list (`0x47f0e0`).
    Back,
}

/// Where the system goes: the list's box (`CmbtsBkg`), by its corner and
/// size.
pub const SYSTEM_AREA: ([f32; 2], [f32; 2]) = ([13.0, 69.0], [774.0, 428.0]);
/// Where the picked planet's PLANET FORCES box goes, as an origin for its
/// layout: that is made for a system 535 high and the box keeps its place
/// from the bottom (at 20, 323 in QA's picture of the original).
pub const SYSTEM_FORCES_AT: [f32; 2] = [
    SYSTEM_AREA.0[0],
    SYSTEM_AREA.0[1] + SYSTEM_AREA.1[1] - 535.0,
];
/// SYSTEM VIEW, below that box.
pub const SYSTEM_VIEW: ([f32; 2], [f32; 2]) = ([306.0, 497.0], [242.0, 34.0]);

/// What a click does while the picked battle's system is up: only the button
/// back works, the others being grey (`0x47f340`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemClick {
    Back,
    /// The other side's planet at this orbit is the one to assault.
    Target(u8),
}

/// The game as SYSTEM VIEW shows it: as it was `before` the turn, since the
/// one `after` it has the battles' outcome in it already. A star that `me`
/// reached only this turn is known all the same.
pub fn before_battles(
    before: &GameState,
    after: &GameState,
    me: EmpireId,
    rows: &[Row],
) -> GameState {
    let mut seen = before.clone();
    for star in rows.iter().map(|r| r.battle.star) {
        if after.fog.is_explored(me, star) {
            seen.fog.explore(&mut seen.galaxy, me, star);
        }
    }
    seen
}

/// The orbit of the planet under `p` in the system of `row`'s battle, and
/// whether it is the other side's, which the side may go for (`0x48fb00`).
pub fn planet_at(p: [f32; 2], state: &GameState, row: &Row) -> Option<(u8, bool)> {
    use crate::system_screen::{orbit_spots_in, planet_under};
    let star = row.battle.star.0 as usize;
    let orbit = planet_under(&orbit_spots_in(SYSTEM_AREA, state, star, Some(row.me)), p)?;
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    let planet = system.planets.iter().find(|q| q.orbit == orbit)?;
    let theirs = &row.battle.sides[1 - row.side];
    Some((orbit, planet.owner.is_some_and(|o| theirs.contains(&o))))
}

pub fn system_click(p: [f32; 2], state: &GameState, row: &Row) -> Option<SystemClick> {
    if inside(p, SYSTEM_VIEW) {
        return Some(SystemClick::Back);
    }
    let (orbit, theirs) = planet_at(p, state, row)?;
    theirs.then_some(SystemClick::Target(orbit))
}

/// The screen's own words and buttons (`0x47f840`): the combats left while
/// there are any, the time left when there is a limit, CEDE ALL greyed once
/// every battle is done and SYSTEM VIEW as [`SystemButton`] says.
pub fn screen_content(s: Screen, words: &[String; 8]) -> ScreenContent {
    let mut c = ScreenContent::default();
    let v = &mut c.view;
    let left = s.combats.filter(|&n| n > 0);
    let left = left.map(|n| format!("{} {n}", words[0].trim_end()));
    v.texts.insert("NumBttlR".into(), left.unwrap_or_default());
    v.points.insert("NumBttlR".into(), HEADER_POINTS);
    v.texts.insert(TIMER.into(), time_left(s.time));
    match s.time {
        None => {
            v.texts.insert(TIME_REMAINING.into(), String::new());
        }
        Some(t) if t <= HURRY => {
            v.colours.insert(format!("CbtSchlR/{TIMER}"), HURRY_COLOUR);
        }
        Some(_) => {}
    }
    let back = s.system == SystemButton::Back;
    if s.system == SystemButton::Off {
        v.buttons.insert("SysViewR".into(), 3);
    }
    if back {
        v.texts.insert("SysViewR".into(), words[7].clone());
        v.hide.push("CbatsLst".into());
        v.buttons.insert("NextPhsR".into(), 3);
    }
    if s.done || back {
        v.buttons.insert("CedeAllR".into(), 3);
    }
    if s.rows <= SHOWN {
        v.still.push(LIST_BAR.into());
    } else {
        let of = |n: usize| n as f32 / s.rows as f32;
        v.thumbs.insert(LIST_BAR.into(), [of(s.first), of(SHOWN)]);
    }
    c
}

/// The star's picture in a row (`0x491780`), by its spectral class; a black
/// hole or neutron star has none.
pub fn star_picture(state: &GameState, star: StarId) -> Option<&'static str> {
    let i = star.0 as usize;
    if state.galaxy.stars.get(i)?.kind != StarKind::Normal {
        return None;
    }
    let system = state.galaxy.systems.get(i)?.as_ref()?;
    Some(match system.star.spectral.chars().next()? {
        'B' => "BlueWhiteSun_sm",
        'K' => "OrangeSun_sm",
        'O' => "PurpleWhiteSun_sm",
        'M' => "RedSun_sm",
        'A' => "WhiteSun_sm",
        'G' => "YellowSun_sm",
        'F' => "YellowWhiteSun_sm",
        _ => return None,
    })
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

/// One name in a row's lists: its layout, the box it goes in, its place
/// there and its words.
pub struct Name {
    pub layout: &'static str,
    pub within: &'static str,
    pub at: usize,
    pub view: View,
}

/// The names' height, and how many the friends' and enemies' boxes hold.
pub const NAME_HIGH: f32 = 19.0;
/// How wide a name is (`AUTOSIZE`): its list, which stops at the scroll bar.
const NAME_WIDE: f32 = 136.0;
const RESULT_WIDE: f32 = 254.0;
const FRIENDS: usize = 2;
const ENEMIES: usize = 3;

pub(crate) fn empire_name(state: &GameState, id: EmpireId) -> String {
    state.empire(id).map(|e| e.name.clone()).unwrap_or_default()
}

fn star_name(state: &GameState, star: StarId) -> String {
    let name = state.galaxy.names.get(star.0 as usize);
    name.cloned().unwrap_or_else(|| format!("Star {}", star.0))
}

fn star(state: &GameState, star: StarId, v: &mut View) {
    v.texts
        .insert("SysNameR/@0,5".into(), star_name(state, star));
    if let Some(p) = star_picture(state, star) {
        v.pictures.insert("PlntBmpR".into(), p.into());
    }
    v.still.extend(ROW_BARS.map(String::from));
}

/// The names in a row's two boxes: `sides` gives the friends without the
/// player, then the enemies, each with what stands at its right. `open` is a row
/// not committed yet, whose computer players are green.
pub(crate) fn names(
    state: &GameState,
    layouts: [&'static str; 2],
    sides: [Vec<(EmpireId, String)>; 2],
    open: bool,
) -> Vec<Name> {
    let places = [
        ("AllysRct", "FrndEntR", FRIENDS),
        ("HostlRct", "HstlEntR", ENEMIES),
    ];
    let mut out = Vec::new();
    for ((layout, side), (within, rect, room)) in layouts.into_iter().zip(sides).zip(places) {
        for (at, (e, right)) in side.into_iter().take(room).enumerate() {
            let mut view = View::default();
            view.texts.insert(rect.into(), empire_name(state, e));
            view.texts.insert(format!("{rect}#2"), right);
            let wide = if open { NAME_WIDE } else { RESULT_WIDE };
            view.sizes.insert(rect.into(), [wide, NAME_HIGH]);
            let computer = state
                .empire(e)
                .is_some_and(|e| e.controller == Controller::Ai);
            if open && computer {
                view.colours.insert(rect.into(), COMPUTER);
            }
            out.push(Name {
                layout,
                within,
                at,
                view,
            });
        }
    }
    out
}

/// A row not committed yet (`0x47ff30`): its words, buttons and players.
/// `labels` gives the missions' names.
pub fn row_content(
    state: &GameState,
    row: &Row,
    labels: &[String; 5],
) -> (ScreenContent, Vec<Name>) {
    let mut c = ScreenContent::default();
    let v = &mut c.view;
    star(state, row.battle.star, v);
    let mode = Mode::ALL.iter().position(|&m| m == row.mode).unwrap_or(0);
    v.radio.insert("ParModeR".into(), mode);
    // All three are hidden first, picture and words (the button's slot
    // `0x9c`, `0x734940`), and each open mission shows one again.
    for (i, button) in ACTION_BUTTONS.iter().enumerate() {
        match row.missions.get(i) {
            Some(&m) => {
                let words = labels[usize::from(m)].clone();
                v.texts.insert(format!("CmbtActR/{button}"), words);
            }
            // PARTICIPATION MODE's own third button has the same name and
            // place, and comes first in the layout.
            None => v.hide.push(format!("RBtnR00{}#2", i + 1)),
        }
    }
    if let Some(i) = row.missions.iter().position(|&m| m == row.mission()) {
        v.radio.insert("CmbtActR".into(), i);
    }
    let (mine, theirs) = (row.side, 1 - row.side);
    let strength = |i: usize| row.battle.strength_of(i).to_string();
    v.texts.insert("FriendsR/@105,4".into(), strength(mine));
    v.texts.insert("HostileR/@105,4".into(), strength(theirs));
    v.texts.insert(OWN_NAME.into(), empire_name(state, row.me));
    let icon = ["ico_BSCede", "ico_BSWatch", "ico_BSFight"][mode];
    v.pictures.insert("AllysBkg/IconRect".into(), icon.into());
    v.texts.insert("StatusR".into(), String::new());
    // The player's name goes green once they have committed (`0x4836c0`).
    if row.committed {
        v.colours.insert(OWN_NAME.into(), COMPUTER);
    }
    let side = |i: usize| {
        let others = row.battle.sides[i].iter().filter(|&&e| e != row.me);
        others.map(|&e| (e, String::new())).collect()
    };
    let names = names(
        state,
        ["allyEnt", "enemyEnt"],
        [side(mine), side(theirs)],
        true,
    );
    (c, names)
}

/// A row whose battle everyone on the player's side has committed to, until
/// it is over (`0x481750`): [`row_content`] with the status `words` over a
/// half-strength tile, the choices greyed and COMMIT gone (`0x484b50`).
/// COMMIT itself leaves the others' names as they are (`0x4836c0`).
pub fn progress_content(
    state: &GameState,
    row: &Row,
    labels: &[String; 5],
    words: &str,
) -> (ScreenContent, Vec<Name>) {
    let (mut c, names) = row_content(state, row, labels);
    let v = &mut c.view;
    v.texts.insert("StatusR".into(), words.trim().to_owned());
    v.tiles.insert("StatusR".into(), "c4iii_1pb".into());
    v.fades.insert("StatusR".into(), 0.5);
    v.hide.push("CommitR".into());
    for group in ["ParModeR", "CmbtActR"] {
        v.buttons.insert(group.into(), 3);
    }
    (c, names)
}

/// A row whose battle [`waits`] for another, committed to or not
/// (`0x47ff30`): as one in progress, over a white tile, and neither side's
/// strength is told.
pub fn waiting_content(
    state: &GameState,
    row: &Row,
    labels: &[String; 5],
    words: &str,
) -> (ScreenContent, Vec<Name>) {
    let (mut c, names) = progress_content(state, row, labels, words);
    let v = &mut c.view;
    v.tiles.insert("StatusR".into(), "c4white_semi".into());
    for side in ["FriendsR/@105,4", "HostileR/@105,4"] {
        v.texts.insert(side.into(), UNKNOWN.into());
    }
    (c, names)
}

/// What came of a battle, as the badge says it: an index into [`WORDS`],
/// and the badge.
fn result(record: Option<&BattleRecord>, side: usize) -> (usize, &'static str) {
    match record.filter(|b| !b.called_off) {
        Some(b) => match b.winner {
            Some(w) if b.side_of(w) == Some(side) => (1, "pic_victorycircle"),
            Some(_) => (2, "pic_defeatcircle"),
            None => (3, "pic_drawcircle"),
        },
        None => (4, "pic_drawcircle"),
    }
}

/// A finished row (`0x482a80`): each side's and each empire's strength left
/// and brought (the original's "0 / 11" and "19 / 19" at Pinell), and the badge. `record` is the player's battle, if one was
/// fought.
pub fn result_content(
    state: &GameState,
    row: &Row,
    record: Option<&BattleRecord>,
    words: &[String; 8],
) -> (ScreenContent, Vec<Name>) {
    let mut c = ScreenContent::default();
    let v = &mut c.view;
    star(state, row.battle.star, v);
    let me = row.me;
    // The strength left and brought: the original counts again (`0x471710`),
    // and leaves out a task force marked as got away (`+0x2c`). So "0 / 1"
    // can be a scout that fled, from this battle or one before it.
    let (left, brought) = (&row.battle.left, &row.battle.strength);
    // The record's own sides, which may be the other way round.
    let mine = record.and_then(|b| b.side_of(me)).unwrap_or(row.side);
    let whole = |scheduled: usize| {
        let sum = |of: &[Vec<usize>; 2]| of[scheduled].iter().sum::<usize>();
        format!("{} / {}", sum(left), sum(brought))
    };
    v.texts.insert("FriendsR/@169,7".into(), whole(row.side));
    v.texts
        .insert("HostileR/@173,7".into(), whole(1 - row.side));
    let shares = |i: usize, scheduled: usize| -> Vec<(EmpireId, String)> {
        match record {
            Some(b) => b
                .shares(i)
                .iter()
                .map(|a| {
                    let side = &row.battle.sides[scheduled];
                    let at = side.iter().position(|&e| e == a.empire);
                    let of = |all: &[Vec<usize>; 2]| {
                        let n = at.and_then(|n| all[scheduled].get(n));
                        n.copied().unwrap_or_default()
                    };
                    (a.empire, format!("{} / {}", of(left), of(brought)))
                })
                .collect(),
            None => {
                let side = &row.battle.sides[scheduled];
                side.iter().map(|&e| (e, String::new())).collect()
            }
        }
    };
    let (own, friends): (Vec<_>, Vec<_>) = shares(mine, row.side)
        .into_iter()
        .partition(|(e, _)| *e == me);
    v.texts
        .insert("AllysBkg/@21,1".into(), empire_name(state, me));
    let own = own.into_iter().next().map(|(_, n)| n).unwrap_or_default();
    v.texts.insert("AllysBkg/@156,1".into(), own);
    let (word, badge) = result(record, mine);
    v.texts
        .insert("BitmapsR/@0,27".into(), words[word].trim().to_owned());
    v.pictures.insert("BitmapsR".into(), badge.into());
    let enemies = shares(1 - mine, 1 - row.side);
    let names = names(
        state,
        ["resAllyEnt", "resEnemyEnt"],
        [friends, enemies],
        false,
    );
    (c, names)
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
    }

    #[test]
    fn the_header_counts_the_combats_left() {
        let words = WORDS.map(|(_, w)| w.to_owned());
        let screen = |combats, time, rows| {
            let done = false;
            let first = 0;
            let s = Screen {
                combats,
                time,
                rows,
                first,
                done,
                system: SystemButton::Off,
            };
            screen_content(s, &words).view
        };
        let v = screen(Some(10), None, 2);
        assert_eq!(v.texts["NumBttlR"], "COMBATS LEFT TO CONTROL OR WATCH: 10");
        // No time limit: neither the words nor a time.
        assert_eq!((&*v.texts[TIME_REMAINING], &*v.texts[TIMER]), ("", ""));
        assert_eq!(v.still, [LIST_BAR]);
        // None left, or no limit on them: no words.
        assert_eq!(screen(Some(0), None, 2).texts["NumBttlR"], "");
        let v = screen(None, Some(61), 8);
        assert_eq!(v.texts["NumBttlR"], "");
        assert_eq!(v.texts[TIMER], "1:01");
        assert!(!v.texts.contains_key(TIME_REMAINING));
        assert_eq!(v.thumbs[LIST_BAR], [0.0, 0.5]);
    }

    fn battle(open: [bool; 5]) -> Scheduled {
        Scheduled {
            person: true,
            waits: Vec::new(),
            forces: Default::default(),
            star: StarId(3),
            empires: [EmpireId(1), EmpireId(2)],
            sides: [vec![EmpireId(1)], vec![EmpireId(2), EmpireId(4)]],
            ships: [2, 3],
            // Side 0 also has the planet under assault.
            strength: [vec![3], vec![2, 1]],
            left: [vec![3], vec![2, 1]],
            recount: [vec![3], vec![3, 1]],
            open: [[false, true, false, true, false], open],
            computer: [3, 1],
            missions: [3, 1],
            targets: [None; 2],
            came: moo3_sim::battle_missions::Came::Fought(Some(0)),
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
        was[0].done = true;
        let again = rows(&[b], EmpireId(4), &was);
        assert_eq!((again[0].mode, again[0].done), (Mode::Control, true));
    }

    /// A battle waits until the ones it hangs on are over; in a network game
    /// also for one the player is not in, once the host has told of it.
    #[test]
    fn a_battle_waits_for_the_others() {
        let first = battle([true; 5]);
        let mut second = battle([true; 5]);
        second.empires = [EmpireId(1), EmpireId(5)];
        second.sides = [vec![EmpireId(1)], vec![EmpireId(5)]];
        second.waits = vec![first.empires];
        let both = [first.clone(), second.clone()];
        let mut all = rows(&both, EmpireId(1), &[]);
        assert_eq!([0, 1].map(|i| waits(&all, i, None)), [false, true]);
        all[0].done = true;
        assert!(!waits(&all, 1, None));
        // Empire 5 has the second battle alone.
        let theirs = rows(&both, EmpireId(5), &[]);
        assert_eq!(theirs.len(), 1);
        let mut over = BTreeSet::new();
        assert!(waits(&theirs, 0, Some(&over)));
        over.insert(Meeting::of(&first));
        assert!(!waits(&theirs, 0, Some(&over)));
        // One that is over itself waits for nothing.
        all[0].done = false;
        all[1].done = true;
        assert!(!waits(&all, 1, None));
    }

    #[test]
    fn a_waiting_row_tells_no_strengths() {
        let state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let labels = ["Attack", "Hold", "Retreat", "Bombard", "Invade"].map(String::from);
        let row = rows(&[battle([true; 5])], EmpireId(1), &[]).remove(0);
        let (c, _) = waiting_content(&state, &row, &labels, WAITING.1);
        let v = &c.view;
        assert_eq!(v.texts["StatusR"], "WAITING ON OTHER COMBATS");
        assert_eq!(v.tiles["StatusR"], "c4white_semi");
        assert_eq!(v.fades["StatusR"], 0.5);
        for side in ["FriendsR/@105,4", "HostileR/@105,4"] {
            assert_eq!(v.texts[side], "???");
        }
        assert!(v.hide.contains(&"CommitR".to_owned()));
        assert_eq!((v.buttons["ParModeR"], v.buttons["CmbtActR"]), (3, 3));
    }

    /// SYSTEM VIEW is lit by a row on Assault Planet, puts the system in the
    /// list's place and takes a click on the other side's planets alone.
    #[test]
    fn system_view_picks_a_planet_to_assault() {
        use moo3_sim::battle_missions::ASSAULT;
        // Its third planet alone is empire 2's.
        let mut state = crate::system_screen::tests::three_planets(true);
        let (star, theirs) = (0, 3);
        state
            .fog
            .explore(&mut state.galaxy, EmpireId(1), StarId(star as u32));
        let mut b = battle([true; 5]);
        b.star = StarId(star as u32);
        let mut rows = rows(&[b], EmpireId(1), &[]);
        let mut phase = Phase::default();
        assert_eq!(phase.system_button(&rows), SystemButton::Off);
        rows[0].battle.missions[0] = ASSAULT;
        // Picked from the start, but not pressed yet.
        assert_eq!(phase.system_button(&rows), SystemButton::Off);
        phase.pressed = true;
        assert_eq!(phase.system_button(&rows), SystemButton::On);
        assert_eq!(click([400.0, 510.0], &rows, 0), Some(Click::SystemView));
        assert!(phase.viewed(&rows).is_none());
        phase.system = true;
        let row = phase.viewed(&rows).unwrap();
        let area = SYSTEM_AREA;
        let spots = crate::system_screen::orbit_spots_in(area, &state, star, Some(EmpireId(1)));
        for s in &spots {
            let to = system_click(s.centre, &state, row);
            let mine = s.orbit == theirs;
            assert_eq!(to, mine.then_some(SystemClick::Target(theirs)));
            assert!(inside(s.centre, area), "{s:?}");
        }
        let back = system_click([400.0, 510.0], &state, row);
        assert_eq!(back, Some(SystemClick::Back));
        // A battle committed to is not aimed any more.
        rows[0].done = true;
        assert!(phase.viewed(&rows).is_none());
    }

    /// A planet the side's assault takes is still the other side's, in its
    /// colour, until the battle is fought, and can be picked again.
    #[test]
    fn system_view_does_not_tell_who_wins() {
        use crate::system_screen::{orbit_colour, orbit_spots_in, tests::three_planets};
        let (me, them, star) = (EmpireId(1), EmpireId(2), StarId(0));
        let before = three_planets(true);
        let mut after = three_planets(true);
        after.fog.explore(&mut after.galaxy, me, star);
        let system = after.galaxy.systems[0].as_mut().unwrap();
        for p in system.planets.iter_mut().filter(|p| p.orbit == 3) {
            assert_eq!(p.owner, Some(them));
            p.owner = Some(me);
        }
        let mut b = battle([true; 5]);
        b.star = star;
        b.missions[0] = moo3_sim::battle_missions::ASSAULT;
        let rows = rows(&[b], me, &[]);
        let seen = before_battles(&before, &after, me, &rows);
        let spot = |state: &GameState| {
            let spots = orbit_spots_in(SYSTEM_AREA, state, 0, Some(me));
            spots.into_iter().find(|s| s.orbit == 3).unwrap()
        };
        assert_eq!(spot(&seen).owner, Some(them));
        assert_ne!(
            orbit_colour(&seen, &spot(&seen)),
            orbit_colour(&after, &spot(&after))
        );
        let click = |state: &GameState| system_click(spot(state).centre, state, &rows[0]);
        assert_eq!(click(&seen), Some(SystemClick::Target(3)));
        assert_eq!(click(&after), None);
    }

    fn five_rows() -> Vec<Row> {
        let b = battle([true, true, true, false, false]);
        let row = rows(&[b], EmpireId(4), &[]).remove(0);
        vec![row; 5]
    }

    /// With two missions open the third COMBAT ACTION button is hidden,
    /// picture and words, and takes no click (`0x47ff30`).
    #[test]
    fn a_missing_missions_button_is_hidden() {
        let config = moo3_sim::GalaxyConfig::default();
        let state = GameState::new(3, &config);
        let labels = ["Attack", "Hold", "Retreat", "Bombard", "Invade"].map(String::from);
        let mut two = rows(
            &[battle([true, true, false, false, false])],
            EmpireId(4),
            &[],
        );
        assert_eq!(two[0].missions, [0, 1]);
        let (c, _) = row_content(&state, &two[0], &labels);
        assert_eq!(c.view.hide, ["RBtnR003#2"]);
        assert_eq!(c.view.texts["CmbtActR/RBtnR002@9,38"], "Hold");
        assert!(!c.view.texts.contains_key("CmbtActR/RBtnR003@9,62"));
        let at = |y: f32| [LIST_AT[0] + 198.0 + 30.0, LIST_AT[1] + y];
        assert_eq!(click(at(40.0), &two, 0), Some(Click::Mission(0, 1)));
        assert_eq!(click(at(64.0), &two, 0), Some(Click::Row(0)));
        // With three, all show.
        two[0].missions.push(2);
        let (c, _) = row_content(&state, &two[0], &labels);
        assert!(c.view.hide.is_empty());
        assert_eq!(click(at(64.0), &two, 0), Some(Click::Mission(0, 2)));
    }

    /// The name the hidden button goes by is COMBAT ACTION's in the
    /// install's row, not PARTICIPATION MODE's.
    #[test]
    fn the_hidden_button_is_a_combat_action() {
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let all = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
        let mut found = 0;
        for l in all.iter().flat_map(|(_, f)| &f.layouts) {
            let named = |n: &str| l.nodes.iter().find(|x| x.name.text() == n);
            let (Some(mode), Some(action)) = (named("ParModeR"), named("CmbtActR")) else {
                continue;
            };
            let thirds: Vec<_> = l
                .nodes
                .iter()
                .filter(|x| x.name.text() == "RBtnR003")
                .collect();
            let of = |g| l.children(g).iter().any(|c| c.id == thirds[0].id);
            assert_eq!(thirds.len(), 2);
            assert!(of(mode) && !of(action));
            found += 1;
        }
        assert!(found > 0);
    }

    #[test]
    fn clicks_find_the_buttons() {
        let mut five = five_rows();
        let two = &five[..2];
        let first = [LIST_AT[0] + 82.0 + 20.0, LIST_AT[1] + 13.0 + 4.0];
        assert_eq!(click(first, two, 0), Some(Click::Mode(0, Mode::Cede)));
        let second_row_action = [LIST_AT[0] + 198.0 + 30.0, LIST_AT[1] + STEP + 62.0 + 2.0];
        assert_eq!(click(second_row_action, two, 0), Some(Click::Mission(1, 2)));
        // A third row that is not there, and the space between buttons.
        let third = [first[0], first[1] + 2.0 * STEP];
        assert_eq!(click(third, two, 0), None);
        let between = [first[0], LIST_AT[1] + 31.0];
        assert_eq!(click(between, two, 0), Some(Click::Row(0)));
        assert_eq!(click([640.0, 560.0], &[], 0), Some(Click::NextPhase));
        assert_eq!(click([50.0, 560.0], &[], 0), Some(Click::CedeAll));
        // COMMIT, on a list a row down; a finished row has no buttons.
        let commit = [LIST_AT[0] + 700.0, LIST_AT[1] + 75.0];
        assert_eq!(click(commit, &five, 1), Some(Click::Commit(1)));
        five[1].done = true;
        assert_eq!(click(commit, &five, 1), Some(Click::Row(1)));
        assert_eq!(click(first, &five, 1), Some(Click::Row(1)));
        assert_eq!(click([780.0, 490.0], &five, 0), Some(Click::Scroll(true)));
    }

    #[test]
    fn a_battle_in_progress_takes_no_choice() {
        let state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let labels = ["a", "b", "c", "d", "e"].map(String::from);
        let mut rows = five_rows();
        let commit = [LIST_AT[0] + 700.0, LIST_AT[1] + 75.0];
        assert_eq!(click(commit, &rows, 0), Some(Click::Commit(0)));
        rows[0].committed = true;
        let (c, _) = row_content(&state, &rows[0], &labels);
        assert_eq!(c.view.colours[OWN_NAME], COMPUTER);
        rows[0].progress = true;
        assert_eq!(click(commit, &rows, 0), Some(Click::Row(0)));
        let (c, _) = progress_content(&state, &rows[0], &labels, "IN PROGRESS");
        assert_eq!(c.view.texts["StatusR"], "IN PROGRESS");
        assert!(c.view.hide.contains(&"CommitR".to_owned()));
        assert_eq!(c.view.buttons["ParModeR"], 3);
        assert_eq!(c.view.fades["StatusR"], 0.5);
    }

    /// Up and Down move the outline and not the row SYSTEM VIEW is for.
    #[test]
    fn up_and_down_move_the_outline() {
        let mut p = Phase::default();
        p.outline_by(-1, 6);
        assert_eq!((p.outlined, p.first), (0, 0));
        let mut seen = Vec::new();
        for _ in 0..6 {
            p.outline_by(1, 6);
            seen.push((p.outlined, p.first));
        }
        assert_eq!(seen, [(1, 0), (2, 0), (3, 0), (4, 1), (5, 2), (5, 2)]);
        assert_eq!(p.picked, 0);
        (0..4).for_each(|_| p.outline_by(-1, 6));
        assert_eq!((p.outlined, p.first), (1, 1));
        // Scrolled away from, it comes back into view.
        p.first = 2;
        p.outline_by(1, 9);
        assert_eq!((p.outlined, p.first), (2, 2));
    }

    #[test]
    fn the_first_battle_to_see_cedes_those_above_it() {
        let mut five = five_rows();
        // Ceded: finished at once, and nothing else is.
        assert!(!commit(&mut five, 1, true));
        let done = |r: &[Row]| r.iter().map(|r| r.done).collect::<Vec<_>>();
        assert_eq!(done(&five), [false, true, false, false, false]);
        // The first to watch or control: those above it are ceded.
        five[2].mode = Mode::Watch;
        five[3].mode = Mode::Control;
        assert!(commit(&mut five, 3, true));
        assert_eq!(done(&five), [true, true, true, false, false]);
        assert_eq!(five[2].mode, Mode::Cede);
        // The next leaves the others alone.
        five[3].done = true;
        let mut again = five_rows();
        again[4].mode = Mode::Watch;
        assert!(commit(&mut again, 4, false));
        assert_eq!(done(&again), [false; 5]);
    }

    /// A planet assaulted by a person's choice is among those left but not
    /// among those brought ("6 / 5"), as in the original, unless the player
    /// came back from SYSTEM VIEW, which counts again (`0x47f2ad`).
    #[test]
    fn strengths_counted_again_stay_as_the_turn_is_played_again() {
        let state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let words = WORDS.map(|(_, w)| w.to_owned());
        let me = EmpireId(1);
        let mut b = battle([true; 5]);
        b.left = b.recount.clone();
        let shown = |r: &Row| {
            let (c, _) = result_content(&state, r, None, &words);
            c.view.texts["HostileR/@173,7"].clone()
        };
        let mut first = rows(std::slice::from_ref(&b), me, &[]);
        assert_eq!(shown(&first[0]), "4 / 3");
        first[0].count_again();
        assert_eq!(shown(&first[0]), "4 / 4");
        // The turn played again for another mission keeps that count.
        b.recount = b.strength.clone();
        let again = rows(&[b], me, &first);
        assert_eq!(shown(&again[0]), "4 / 4");
    }

    /// A game of version 1.3 counts it from the start, each time the turn is
    /// played.
    #[test]
    fn a_planet_chosen_for_assault_counts_in_1_3() {
        let state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let words = WORDS.map(|(_, w)| w.to_owned());
        let me = EmpireId(1);
        let mut b = battle([true; 5]);
        b.left = b.recount.clone();
        let shown = |r: &Row| {
            let (c, _) = result_content(&state, r, None, &words);
            c.view.texts["HostileR/@173,7"].clone()
        };
        let all = std::slice::from_ref(&b);
        let old = rows_of(Edition::Original, all, me, &[]);
        assert_eq!(old, rows(all, me, &[]));
        let first = rows_of(Edition::V1_3, all, me, &[]);
        assert_eq!(shown(&first[0]), "4 / 4");
        // Another mission, and the planet is no longer in it.
        b.recount = b.strength.clone();
        b.left = b.strength.clone();
        let again = rows_of(Edition::V1_3, &[b], me, &first);
        assert_eq!(shown(&again[0]), "3 / 3");
    }

    #[test]
    fn a_finished_row_counts_what_is_left_of_each_side() {
        let state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let words = WORDS.map(|(_, w)| w.to_owned());
        let mut row = five_rows().remove(0);
        row.battle.left = [vec![3], vec![0, 0]];
        // The player is the second side's ally; the record has the sides
        // the other way round.
        let ally = moo3_sim::battle::Ally {
            empire: EmpireId(4),
            ships: 1,
            planets: 0,
            lost: 1,
            retreated: 0,
        };
        let mut b = BattleRecord {
            star: StarId(3),
            empires: [EmpireId(2), EmpireId(1)],
            ships: [3, 2],
            planets: [0; 2],
            hull: [0; 2],
            lost: [3, 0],
            retreated: [0; 2],
            winner: Some(EmpireId(1)),
            called_off: false,
            allies: [vec![ally], Vec::new()],
            casualties: Vec::new(),
            film: None,
            fought: Default::default(),
        };
        let (c, names) = result_content(&state, &row, Some(&b), &words);
        assert_eq!(c.view.texts["FriendsR/@169,7"], "0 / 3");
        assert_eq!(c.view.texts["HostileR/@173,7"], "3 / 3");
        assert_eq!(c.view.texts["AllysBkg/@156,1"], "0 / 1");
        assert_eq!(c.view.texts["BitmapsR/@0,27"], "DEFEAT");
        assert_eq!(c.view.pictures["BitmapsR"], "pic_defeatcircle");
        assert_eq!(names.len(), 2);
        assert_eq!(names[0].view.texts["FrndEntR#2"], "0 / 2");
        assert_eq!(names[1].view.texts["HstlEntR#2"], "3 / 3");
        b.winner = None;
        let mut off = b.clone();
        off.called_off = true;
        let badge =
            |r| result_content(&state, &row, r, &words).0.view.texts["BitmapsR/@0,27"].clone();
        assert_eq!(badge(Some(&b)), "DRAW");
        // Called off: no battle at all.
        assert_eq!(badge(None), "NO COMBAT");
        assert_eq!(badge(Some(&off)), "NO COMBAT");
        // Ships that got away are not left either: in the original a lone
        // scout that fled at Onnahee is "0 / 1", and is alive in the next save.
        b.lost = [0, 0];
        b.allies[0][0].lost = 0;
        b.retreated = [2, 2];
        b.allies[0][0].retreated = 1;
        row.battle.left = [vec![0], vec![1, 0]];
        let (c, names) = result_content(&state, &row, Some(&b), &words);
        assert_eq!(c.view.texts["FriendsR/@169,7"], "1 / 3");
        assert_eq!(c.view.texts["HostileR/@173,7"], "0 / 3");
        assert_eq!(c.view.texts["AllysBkg/@156,1"], "0 / 1");
        assert_eq!(names[0].view.texts["FrndEntR#2"], "1 / 2");
        assert_eq!(names[1].view.texts["HstlEntR#2"], "0 / 3");
    }
}
