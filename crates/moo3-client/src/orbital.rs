//! The BOMBARDMENT PHASE (plan row 8.2): after the space battles, a second
//! page of the combat scheduler (`0x484dd0`, rows `bmbEntry` of
//! `CombatSchedulerScreen.dat`) lists the planets the player's assaults
//! won, and AI Control or Control Combat attacks each from orbit. Control
//! Combat opens ORBITAL ATTACK (`GroundCombat_Phase1_Panel`, `0x442050`),
//! with its five orders. The rules are [`moo3_sim::bombardment`]'s.
//!
//! The turn was played with the computer attacking every planet, so a row
//! on AI Control is finished as it stands; what the player does on the other
//! screen plays the turn again with the orders given so far.

use moo3_core::{Fixed, StarId};
use moo3_data::Strings;
use moo3_sim::bombardment::{quota, Act, Attack, Figures, PRESSES};
use moo3_sim::{Command, GameState};

use crate::main_screen::{Names, ScreenContent};
use crate::mixer::Cue;
use crate::scheduler::{self as sch, Name};
use crate::screen::{self, Area};
use crate::scroll_bar::Bar;
use crate::siege_globe::{self, Fire};

/// A planet's row, and where its picture goes in it.
pub const ENTRY: &str = "bmbEntry";
pub const PICTURE: &str = "PlntBmpR";
/// Where the row's layout puts it.
const ENTRY_AT: [f32; 2] = [21.0, 100.0];
/// AI Control and Control Combat, down the row.
const BUTTONS_Y: [f32; 2] = [23.0, 48.0];
const BUTTON_HIGH: f32 = 16.0;
/// The check mark of a finished row.
const CHECK: &str = "EUINRect@27,6";
/// The column headings that move for this phase.
const HEADINGS: [(&str, f32); 2] = [("title4R", 240.0 - 339.0), ("title5R", 470.0 - 505.0)];

/// ORBITAL ATTACK, and in it the planet's place, the bars and the buttons.
pub const SCREEN: &str = "GroundCombat_Phase1_Panel";
pub const GLOBE: &str = "PlntDspR";
pub const BARS: [&str; 3] = ["GFrcsSld", "DevelSld", "PopulSld"];
const DONE: &str = "DoneGrCR";
const BUTTONS: [(&str, [f32; 2], Act); 5] = [
    ("DstryPlR", [24.0, 31.0], Act::Destroy),
    ("BombdPlR", [24.0, 56.0], Act::Bombard),
    ("UnlodPlR", [24.0, 81.0], Act::Unload),
    ("LndTrPlR", [24.0, 106.0], Act::Land),
    ("LndTrPlR", [24.0, 131.0], Act::LandAll),
];
/// The box the buttons are in, which their places are counted from.
const ORDERS: &str = "CrsAttkR";
/// The report's box, and the scrolling text in it.
const REPORT_BOX: &str = "BtRepRct";
const REPORT: &str = "BtRepLst";
/// What the bars are filled with (`UISLDRBR`'s 15-bit colour 992).
pub const BAR_COLOUR: [u8; 4] = [0, 255, 0, 255];
/// The frame over them.
pub const BAR_FRAME: &str = "pic_measuremeter03_outline";

/// One planet on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub attack: Attack,
    /// Control Combat is picked.
    pub control: bool,
    /// The player has led the attack on ORBITAL ATTACK.
    pub led: bool,
    /// Committed and done with.
    pub done: bool,
}

/// The phase, while the player is in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Orbital {
    pub rows: Vec<Row>,
    /// The page is up, or ORBITAL ATTACK over it.
    pub up: bool,
    /// The row whose planet the player attacks on ORBITAL ATTACK.
    pub open: Option<usize>,
    /// The first row the list shows.
    pub first: usize,
    /// Where the bar of ORBITAL ATTACK's report is.
    pub report: Bar,
    /// How far ORBITAL ATTACK's numbers have come.
    pub count: Count,
    /// The `CEDEALL` question is up.
    pub asking: bool,
    /// The game is 1.3's: the picks of the other rows stay, and CEDE ALL
    /// leaves the committed ones alone.
    pub keeps: bool,
}

/// ORBITAL ATTACK's numbers on their way down (`0x43e400`): after an attack
/// they fall a third of what is gone each second, and only then is the
/// attack in the report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Count {
    /// Ground forces, buildings and people shown.
    pub shown: [f64; 3],
    /// How many of the steps are in the report.
    pub told: usize,
    /// Seconds since the last fall.
    since: f32,
}

impl Count {
    /// Before anything was done at `a`.
    pub fn new(a: &Attack) -> Count {
        Count {
            shown: numbers(a.before),
            ..Count::default()
        }
    }

    /// `seconds` go by; whether anything changed.
    pub fn advance(&mut self, a: &Attack, seconds: f32) -> bool {
        let mut changed = false;
        while let Some(step) = a.steps.get(self.told) {
            if !matches!(step.act, Act::Destroy | Act::Bombard | Act::Unload) {
                self.told += 1;
                changed = true;
                continue;
            }
            self.since += seconds;
            if self.since < 1.0 {
                return changed;
            }
            self.since = 0.0;
            let goal = numbers(step.after);
            let of = numbers(a.before);
            for ((n, goal), of) in self.shown.iter_mut().zip(goal).zip(of) {
                let next = *n - (of - goal) / 3.0;
                // The third step gets there, whatever the rounding.
                *n = if next < goal + 1e-6 { goal } else { next };
            }
            if self.shown == goal {
                self.told += 1;
            }
            return true;
        }
        changed
    }
}

fn numbers(f: Figures) -> [f64; 3] {
    let people = f.population.to_f64();
    [f.defenders as f64, f.buildings as f64, people]
}

/// What a click on the page does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// Pick AI Control, or Control Combat (`true`), in a row.
    Control(usize, bool),
    Commit(usize),
    Scroll(bool),
    NextPhase,
    CedeAll,
}

impl Orbital {
    /// The turn's planets for `me`, keeping how far the player is with
    /// those of `before`.
    pub fn new(attacks: &[Attack], me: moo3_core::EmpireId, before: &Orbital) -> Orbital {
        let row = |a: &Attack| {
            let same = |r: &&Row| (r.attack.star, r.attack.orbit) == (a.star, a.orbit);
            let was = before.rows.iter().find(same);
            Row {
                attack: a.clone(),
                control: was.is_some_and(|r| r.control),
                led: was.is_some_and(|r| r.led),
                done: was.is_some_and(|r| r.done),
            }
        };
        let rows: Vec<Row> = attacks.iter().filter(|a| a.by == me).map(row).collect();
        Orbital {
            open: before.open.filter(|&i| i < rows.len()),
            up: before.up && !rows.is_empty(),
            rows,
            ..before.clone()
        }
    }

    pub fn all_done(&self) -> bool {
        self.rows.iter().all(|r| r.done)
    }

    /// What is under a point of the page.
    pub fn click(&self, p: [f32; 2]) -> Option<Click> {
        page_click(p, self.first, |i| self.rows.get(i).map(|r| r.done))
    }

    /// The list `by` rows on.
    pub fn scroll(&mut self, by: i64) {
        self.first = scrolled_to(self.first, by, self.rows.len());
    }

    /// The mouse wheel, turned `by` notches: the report, which goes as `far`
    /// presses of its arrow, or the page's rows, one a notch.
    pub fn wheel(&mut self, by: isize, far: isize) {
        if self.open.is_some() {
            self.report = screen::scroll_step(REPORT, self.report, far);
        } else {
            self.scroll(by as i64);
        }
    }

    /// Row `i`'s COMMIT (`0x486450`): AI Control is done at once, for the
    /// turn was played with it; Control Combat opens ORBITAL ATTACK, and
    /// the turn is played again with the computer keeping out.
    pub fn commit(&mut self, i: usize) -> Option<Command> {
        let row = self.rows.get_mut(i)?;
        if !row.control {
            row.done = true;
            return None;
        }
        row.led = true;
        self.open = Some(i);
        self.report = Bar::END;
        self.count = Count::new(&row.attack);
        Some(order(&row.attack, Act::Control))
    }

    /// DONE on ORBITAL ATTACK (`0x43fa20`): back to the page, the row
    /// finished. The page is built anew, which forgets what was picked:
    /// every row is on AI Control again (original bug 206), but not in 1.3.
    pub fn close(&mut self) {
        if let Some(r) = self.open.take().and_then(|i| self.rows.get_mut(i)) {
            r.done = true;
            if !self.keeps {
                self.rows.iter_mut().for_each(|r| r.control = false);
            }
        }
    }

    /// CEDE ALL (`0x486980`). It does not ask which rows are done
    /// (`0x475bd0`), so the computer attacks those planets once more
    /// (original bug 106), but not in 1.3. The others were played with it
    /// already.
    pub fn cede_all(&self) -> Vec<Command> {
        let done = self.rows.iter().filter(|r| r.done && !self.keeps);
        done.flat_map(|r| {
            // One on AI Control has no order yet: its first is the attack
            // that was made without one.
            let times = if r.led { 1 } else { 2 };
            std::iter::repeat_with(|| order(&r.attack, Act::Auto)).take(times)
        })
        .collect()
    }

    /// The planet on ORBITAL ATTACK.
    pub fn target(&self) -> Option<&Attack> {
        Some(&self.rows.get(self.open?)?.attack)
    }
}

/// What is under a point of a page of planets, its list from row `first`:
/// `done` says whether a row is finished, if there is one.
pub(crate) fn page_click(
    p: [f32; 2],
    first: usize,
    done: impl Fn(usize) -> Option<bool>,
) -> Option<Click> {
    if sch::inside(p, sch::NEXT_PHASE) {
        return Some(Click::NextPhase);
    }
    if sch::inside(p, sch::CEDE_ALL) {
        return Some(Click::CedeAll);
    }
    if sch::inside(p, sch::LIST_UP) || sch::inside(p, sch::LIST_DOWN) {
        return Some(Click::Scroll(sch::inside(p, sch::LIST_DOWN)));
    }
    let (place, [x, y]) = sch::on_row(p)?;
    let i = first + place;
    if done(i)? {
        return None;
    }
    if sch::inside([x, y], sch::COMMIT) {
        return Some(Click::Commit(i));
    }
    let (left, wide) = sch::MODE_GROUP;
    let button = BUTTONS_Y
        .iter()
        .position(|&b| (b..b + BUTTON_HIGH).contains(&y))
        .filter(|_| (left..left + wide).contains(&x))?;
    Some(Click::Control(i, button == 1))
}

/// The first row a list of `rows` shows, `by` rows on from `first`.
pub(crate) fn scrolled_to(first: usize, by: i64, rows: usize) -> usize {
    let most = rows.saturating_sub(sch::SHOWN) as i64;
    let by = crate::scroll_bar::lines(by as isize, sch::SHOWN) as i64;
    (first as i64 + by).clamp(0, most) as usize
}

fn order(a: &Attack, act: Act) -> Command {
    Command::OrbitalAttack {
        star: a.star,
        orbit: a.orbit,
        act,
    }
}

fn word(strings: &Strings, key: &str, plain: &str) -> String {
    strings.get(key).unwrap_or(plain).trim().to_owned()
}

/// The planet's place among its star's, and its name.
fn planet(state: &GameState, a: &Attack) -> Option<(usize, String)> {
    planet_at(state, a.star, a.orbit)
}

/// [`planet`] at `orbit` of a star.
pub(crate) fn planet_at(
    state: &GameState,
    StarId(star): StarId,
    orbit: u8,
) -> Option<(usize, String)> {
    let system = state.galaxy.systems.get(star as usize)?.as_ref()?;
    let at = system.planets.iter().position(|p| p.orbit == orbit)?;
    Some((
        at,
        crate::main_screen::planet_name(state, star as usize, at),
    ))
}

/// The phases with a page of planets: their names' strings.
pub const BOMBARDMENT: (&str, &str) = ("SCHDLR29", "BOMBARDMENT PHASE");
pub const GROUND_COMBAT: (&str, &str) = ("SCHDLR28", "GROUND COMBAT PHASE");

/// The own words and buttons of a `phase`'s page of `rows` planets, from
/// row `first`: the scheduler's, but for its name and headings, and with
/// neither combats left nor SYSTEM VIEW. `done` greys CEDE ALL.
pub fn page_content(
    phase: (&str, &str),
    (rows, first, done): (usize, usize, bool),
    time: Option<u64>,
    words: &[String; 8],
    strings: &Strings,
) -> ScreenContent {
    let mut c = sch::screen_content(
        sch::Screen {
            combats: None,
            time,
            rows,
            first,
            done,
            system: sch::SystemButton::Off,
        },
        words,
    );
    let v = &mut c.view;
    let t = &mut v.texts;
    let name = word(strings, phase.0, phase.1);
    t.insert("CbtPhseR".into(), name);
    let planet = word(strings, "SCHPLNET", "PLANET");
    t.insert("HeadersR/EUINRect@10,4".into(), planet);
    t.insert("title3R".into(), String::new());
    for (heading, by) in HEADINGS {
        v.shift.insert(heading.into(), [by, 0.0]);
    }
    v.hide.push("SysViewR".into());
    c
}

/// A planet's row (`0x484dd0`), and the allies' names in it. Until it is
/// committed the figures are those the player found; then what is left.
pub fn row_content(state: &GameState, row: &Row, strings: &Strings) -> (ScreenContent, Vec<Name>) {
    let mut c = ScreenContent::default();
    let a = &row.attack;
    let f = if row.done { a.now() } else { a.before };
    let v = &mut c.view;
    let t = &mut v.texts;
    let name = planet(state, a).map_or(String::new(), |p| p.1);
    t.insert("SysNameR/EUINRect@0,5".into(), name.clone());
    t.insert("SysNameR/@0,5".into(), name);
    t.insert("SysNameR".into(), String::new());
    for (rect, words) in [
        ("@89,6", f.ships.to_string()),
        ("@207,6", f.troops.to_string()),
    ] {
        t.insert(format!("FriendsR/{rect}"), words.clone());
        t.insert(format!("FriendsR/EUINRect{rect}"), words);
    }
    let me = sch::empire_name(state, a.by);
    t.insert("AllysBkg/@24,1".into(), me.clone());
    t.insert("AllysBkg/EUINRect@24,1".into(), me);
    let owner = sch::empire_name(state, a.owner);
    t.insert("EnemNmeR#2".into(), owner);
    t.insert("EnemBldR#2".into(), f.buildings.to_string());
    t.insert("EnemTrpR#2".into(), f.defenders.to_string());
    t.insert("EnemPopR#2".into(), f.population.round().to_string());
    let status = if row.done {
        word(strings, "SCHCMPLT", "COMPLETE")
    } else {
        String::new()
    };
    t.insert("StatusR".into(), status);
    // Done, its words go from the top of their rect to the middle
    // (`0x486100`), which with their own drop is under the check mark.
    v.nudge.insert("StatusR".into(), [0.0, 35.0]);
    v.hide.push(if row.done { "CommitR" } else { CHECK }.into());
    v.radio.insert("ParModeR".into(), usize::from(row.control));
    if row.done {
        v.buttons.insert("ParModeR".into(), 3);
    }
    let icon = ["ico_BSCede", "ico_BSFight"][usize::from(row.control)];
    v.pictures.insert("AllysBkg/IconRect".into(), icon.into());
    v.still.push("AllysShk".into());
    let allies = a.side.iter().filter(|&&e| e != a.by);
    let allies = allies.map(|&e| (e, String::new())).collect();
    let names = sch::names(state, ["allyEnt", "enemyEnt"], [allies, Vec::new()], true);
    (c, names)
}

/// Where the row shown in place `i` goes, as an origin for its layout.
pub fn row_origin(i: usize) -> [f32; 2] {
    let [x, y] = sch::row_origin(i);
    [
        x + sch::ENTRY_AT[0] - ENTRY_AT[0],
        y + sch::ENTRY_AT[1] - ENTRY_AT[1],
    ]
}

/// Whether a button of ORBITAL ATTACK works (`0x442050`, `0x43ec70`): not
/// without what it needs when the screen opens, nor once its presses are
/// used up or the planet is gone. Running out of people or troops greys
/// nothing.
pub fn lit(a: &Attack, act: Act) -> bool {
    if a.count(Act::Destroy) > 0 {
        return false;
    }
    match act {
        Act::Destroy => a.destroyer,
        Act::Bombard | Act::Unload => a.count(Act::Unload) == 0 && a.count(Act::Bombard) < PRESSES,
        Act::Land | Act::LandAll => {
            a.before.landers > 0 && a.count(Act::LandAll) == 0 && a.count(Act::Land) < PRESSES
        }
        Act::Control | Act::Auto => false,
    }
}

/// What of `before` is left, from 0 to 1; nothing of nothing.
fn left(before: f64, now: f64) -> f64 {
    if before > 0.0 {
        now / before
    } else {
        0.0
    }
}

/// How much is left of the ground forces, development and people.
pub fn shares(a: &Attack, now: [f64; 3]) -> [f64; 3] {
    let was = numbers(a.before);
    std::array::from_fn(|i| left(was[i], now[i]))
}

/// A percentage as the bars and the report have it (`0.0` in the report's
/// texts is `%0.0f`, `0x737d20`): whole, a half going up.
fn percent(v: f64) -> String {
    format!("{:.0}", v.round())
}

/// Ground forces or buildings on their way down, cut to a whole number
/// (`0x43e6cc`).
fn counted([now, was]: [f64; 2]) -> String {
    format!("{:.0} / {:.0}", now.trunc(), was.trunc())
}

/// The report's entries so far: after each attack what is gone since the
/// screen opened, and the landings.
fn report(a: &Attack, told: usize, strings: &Strings) -> Vec<String> {
    const LOSSES: [(&str, &str, &str); 3] = [
        (
            "BTRGRFRC",
            "%groundForces:0.0%",
            "%groundForces:0.0%%% of ground forces destroyed./p/p",
        ),
        (
            "BTRDEVEL",
            "%buildings:0.0%",
            "%buildings:0.0%%% of buildings destroyed./p/p",
        ),
        (
            "BTRPOPUL",
            "%population:0.0%",
            "%population:0.0%%% of population destroyed./p/p",
        ),
    ];
    let mut out = Vec::new();
    let mut landings = 0;
    let mut was = a.before;
    let before = [
        a.before.defenders > 0,
        a.before.buildings > 0,
        a.before.population > Fixed::ZERO,
    ];
    for s in a.steps.iter().take(told) {
        match s.act {
            Act::Destroy | Act::Bombard | Act::Unload => {
                let left = shares(a, numbers(s.after));
                for (i, (key, field, plain)) in LOSSES.into_iter().enumerate() {
                    let gone = (1.0 - left[i]) * 100.0;
                    if before[i] && gone > 0.0 {
                        let words = strings.get(key).unwrap_or(plain);
                        let words = words.replace(field, &percent(gone));
                        out.push(words.replace("%%", "%"));
                    }
                }
            }
            Act::LandAll => {
                let plain = "All ground forces have been deployed./p/p";
                out.push(strings.get("BTRTROOP").unwrap_or(plain).to_owned());
            }
            Act::Land => {
                landings += 1;
                // Only when the press ran out of task forces, or was the
                // last.
                if landings == PRESSES || was.carriers < quota(a.before.carriers) {
                    let plain = "Deployed ground forces have established a beachhead./p/p";
                    out.push(strings.get("BTRTROP2").unwrap_or(plain).to_owned());
                }
            }
            Act::Control | Act::Auto => {}
        }
        was = s.after;
    }
    out
}

/// The report's scroll bar after a click on it.
pub fn report_bar(areas: &[Area], p: [f32; 2], bar: Bar) -> Option<Bar> {
    let area = areas.iter().find(|a| a.name == REPORT_BOX)?;
    if !area.contains(p) || p[0] < area.at[0] + area.size[0] - screen::SCROLL_ARROW {
        return None;
    }
    Some(screen::bar_pressed(p[1] - area.at[1], REPORT, bar))
}

/// What ORBITAL ATTACK shows, its report where `bar` has it.
pub fn screen_content(
    state: &GameState,
    a: &Attack,
    count: &Count,
    bar: Bar,
    names: &Names,
) -> ScreenContent {
    let strings = &names.strings;
    let mut c = ScreenContent::default();
    let v = &mut c.view;
    let t = &mut v.texts;
    let [forces, buildings, people] = count.shown;
    let was = numbers(a.before);
    t.insert("GFrcCntR#2".into(), counted([forces, was[0]]));
    t.insert("DevlCntR#2".into(), counted([buildings, was[1]]));
    t.insert("PoplCntR#2".into(), format!("{people:.2} / {:.2}", was[2]));
    let (at, name) = planet(state, a).unwrap_or_default();
    t.insert("PlntNmeR#2".into(), name);
    t.insert("CtrldByR#2".into(), sch::empire_name(state, a.owner));
    let system = state.galaxy.systems.get(a.star.0 as usize);
    let planet = system
        .and_then(|s| s.as_ref())
        .and_then(|s| s.planets.get(at));
    let regions = planet.map_or(0, |p| p.body.regions.len());
    t.insert("NumRegnR#2".into(), regions.to_string());
    if let Some(p) = planet {
        let word = |list, n| crate::system_screen::list_word(names, list, usize::from(n));
        let rated = [
            ("MnrlRatR#2", "MINER", p.body.minerals),
            ("BiodvrsR#2", "BIODV", p.body.biodiversity),
        ];
        for (rect, list, n) in rated {
            t.insert(rect.into(), word(list, n).unwrap_or_default());
        }
        // Left empty without any, where the star system screen says None.
        let any = crate::system_screen::named_specials(p).next().is_some();
        let words = any.then(|| crate::system_screen::specials(p, names));
        t.insert("SpecialR#2".into(), words.unwrap_or_default());
    }
    let left = shares(a, count.shown);
    for (rect, share) in ["GrdFrceR", "DevelopR", "PopulatR"].into_iter().zip(left) {
        t.insert(rect.into(), format!("{}%", percent(share * 100.0)));
    }
    t.insert(REPORT.into(), report(a, count.told, strings).concat());
    v.scroll.insert(REPORT.into(), bar);
    // No time limit on this screen.
    v.hide.push("timerR".into());
    for (rect, [x, y], act) in BUTTONS {
        if !lit(a, act) {
            v.buttons.insert(format!("{rect}@{x},{y}"), 3);
        }
    }
    c
}

/// What a click on ORBITAL ATTACK does: an order, or DONE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Press {
    Order(Command),
    Done,
}

pub fn press(a: &Attack, areas: &[Area], p: [f32; 2]) -> Option<Press> {
    let hit = crate::screen::hit(areas, p)?;
    if hit.name == DONE {
        return Some(Press::Done);
    }
    let from = areas.iter().find(|a| a.name == ORDERS)?.at;
    let (.., act) = BUTTONS
        .into_iter()
        .find(|(name, [x, y], _)| hit.name == *name && hit.at == [from[0] + x, from[1] + y])?;
    lit(a, act).then(|| Press::Order(order(a, act)))
}

/// What `act` looks and sounds like at `a`, before it is carried out
/// (`0x43ec20` and the buttons' own).
pub fn effect(a: &Attack, act: Act) -> (Option<Fire>, Option<Cue>) {
    let once = |name| Some(Cue::Play(vec![(name, 1.0, false)]));
    let drop = |level: usize| {
        let strength = moo3_sim::ground::bombard_strength(a.power, level as u8);
        Some(siege_globe::bombs(strength, level))
    };
    match act {
        Act::Bombard => (drop(1), once("Bombardment_SM")),
        Act::Unload => {
            let left = PRESSES.saturating_sub(a.count(Act::Bombard));
            (drop(left), once("Bombardment-LG"))
        }
        Act::Land | Act::LandAll => (None, once("dropTroops")),
        Act::Destroy => {
            let sounds = vec![("destroyPlanet", 0.75, false), ("sbe_PhaseBeam", 1.0, true)];
            (Some(Fire::Destroy), Some(Cue::Play(sounds)))
        }
        Act::Control | Act::Auto => (None, None),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use moo3_core::EmpireId;
    use moo3_sim::bombardment::Step;

    fn figures(carriers: usize, defenders: i64, buildings: usize) -> Figures {
        Figures {
            ships: 9,
            troops: 40,
            carriers,
            landers: carriers,
            buildings,
            defenders,
            population: Fixed::from_int(4),
        }
    }

    fn attack(star: u32) -> Attack {
        Attack {
            star: StarId(star),
            orbit: 2,
            person: true,
            by: EmpireId(1),
            side: vec![EmpireId(1)],
            owner: EmpireId(2),
            destroyer: false,
            power: Fixed::ZERO,
            before: figures(5, 200, 8),
            steps: Vec::new(),
        }
    }

    fn acts(orders: &[Command]) -> Vec<(u32, Act)> {
        let act = |c: &Command| match c {
            Command::OrbitalAttack { star, act, .. } => (star.0, *act),
            _ => panic!("not an attack"),
        };
        orders.iter().map(act).collect()
    }

    /// The battle destroyed every task force with troops: they still count
    /// among what came, but there is nothing to order (`0x442050`).
    #[test]
    fn no_landing_is_offered_once_the_transports_are_lost() {
        let mut a = attack(1);
        a.before.landers = 0;
        assert!(!lit(&a, Act::Land) && !lit(&a, Act::LandAll));
        assert!(lit(&a, Act::Bombard));
        // One left lights both.
        a.before.landers = 1;
        assert!(lit(&a, Act::Land) && lit(&a, Act::LandAll));
    }

    /// In 1.3 the page keeps what was picked for the other planets.
    #[test]
    fn the_picks_stay_after_done_in_1_3() {
        let me = EmpireId(1);
        let all = [attack(1), attack(2), attack(3)];
        for keeps in [false, true] {
            let mut o = Orbital::new(&all, me, &Orbital::default());
            o.keeps = keeps;
            (o.rows[1].control, o.rows[2].control) = (true, true);
            o.commit(1).unwrap();
            let mut o = Orbital::new(&all, me, &o);
            o.close();
            assert_eq!((o.rows[2].control, o.rows[2].done), (keeps, false));
            assert!(!o.rows[0].control && o.rows[1].done);
            assert_eq!(o.commit(2).is_some(), keeps);
        }
    }

    #[test]
    fn ceding_all_attacks_what_is_done_once_more() {
        let me = EmpireId(1);
        let all = [attack(1), attack(2), attack(3)];
        let mut o = Orbital::new(&all, me, &Orbital::default());
        o.up = true;
        o.rows[1].control = true;
        assert_eq!(o.commit(0), None);
        let order = o.commit(1).unwrap();
        assert_eq!(acts(&[order]), [(2, Act::Control)]);
        // The turn is played again: the player is where they were.
        let mut o = Orbital::new(&all, me, &o);
        assert_eq!((o.up, o.open), (true, Some(1)));
        o.close();
        assert!(o.rows[1].done && !o.all_done());
        // The page has forgotten what was picked.
        assert!(!o.rows[1].control);
        // A finished row's choices are grey, another's are not.
        let state = GameState::new(5, &Default::default());
        let grey = [1, 2].map(|i| {
            let (c, _) = row_content(&state, &o.rows[i], &Strings::default());
            c.view.buttons.get("ParModeR").copied()
        });
        assert_eq!(grey, [Some(3), None]);
        let again = [(1, Act::Auto), (1, Act::Auto), (2, Act::Auto)];
        assert_eq!(acts(&o.cede_all()), again);
        // In 1.3 what is committed is done with.
        o.keeps = true;
        assert!(o.cede_all().is_empty());
        // Nobody else's planets are on the page.
        let theirs = Orbital::new(&all, EmpireId(3), &Orbital::default());
        assert!(theirs.rows.is_empty());
    }

    #[test]
    fn the_page_takes_clicks_where_its_rows_are() {
        let o = Orbital::new(&[attack(1), attack(2)], EmpireId(1), &Orbital::default());
        let [x, y] = sch::LIST_AT;
        let second = y + sch::STEP;
        let mode = x + sch::MODE_GROUP.0 + 4.0;
        let at = |p| o.click(p);
        assert_eq!(at([mode, y + 30.0]), Some(Click::Control(0, false)));
        assert_eq!(at([mode, second + 55.0]), Some(Click::Control(1, true)));
        assert_eq!(at([x + 670.0, second + 70.0]), Some(Click::Commit(1)));
        assert_eq!(at([mode, second + sch::STEP + 30.0]), None);
    }

    #[test]
    fn orders_grey_as_their_presses_run_out() {
        let mut a = attack(1);
        assert!(!lit(&a, Act::Destroy) && lit(&a, Act::Bombard) && lit(&a, Act::Land));
        let step = |act| Step {
            act,
            after: figures(1, 100, 8),
        };
        a.steps = vec![step(Act::Bombard); 3];
        assert!(lit(&a, Act::Bombard));
        a.steps.push(step(Act::Bombard));
        assert!(!lit(&a, Act::Bombard) && !lit(&a, Act::Unload));
        assert!(lit(&a, Act::LandAll));
        a.steps.push(step(Act::LandAll));
        assert!(!lit(&a, Act::Land));
    }

    #[test]
    fn percentages_are_whole_and_counts_are_cut() {
        assert_eq!(percent(79.2), "79");
        assert_eq!(percent(12.5), "13");
        assert_eq!(counted([166.67, 200.0]), "166 / 200");
    }

    #[test]
    fn the_report_tells_what_is_gone_since_the_screen_opened() {
        let mut a = attack(1);
        let step = |act, after| Step { act, after };
        a.steps = vec![
            step(Act::Bombard, figures(5, 150, 8)),
            step(Act::Bombard, figures(5, 100, 6)),
            // Five carriers land two at a press: the third has one left.
            step(Act::Land, figures(3, 100, 6)),
            step(Act::Land, figures(1, 100, 6)),
            step(Act::Land, figures(0, 100, 6)),
        ];
        // A third each second, and the report after that.
        let mut c = Count::new(&a);
        let mut seen = Vec::new();
        while c.told < 2 {
            assert!(!c.advance(&a, 0.5));
            assert!(c.advance(&a, 0.5));
            seen.push(c.shown[0].round());
        }
        assert_eq!(seen[..3], [183.0, 167.0, 150.0]);
        assert_eq!(seen[3..], [117.0, 100.0, 100.0][..seen.len() - 3]);
        assert!(c.advance(&a, 0.0) && c.told == 5);
        assert!(!c.advance(&a, 9.0));
        let told = report(&a, c.told, &Strings::default());
        assert_eq!(
            told,
            [
                "25% of ground forces destroyed./p/p",
                "50% of ground forces destroyed./p/p",
                "25% of buildings destroyed./p/p",
                "Deployed ground forces have established a beachhead./p/p",
            ]
        );
    }
}
