//! The original's START NEW GAME screen (plan 6.8, `NewGame` in
//! `NewGameOptions.dat`), shown after CHOOSE PLAYER RACE.
//!
//! Four counters (computer players, minutes per turn, combats per turn,
//! minutes per space combat), five lists (random events, difficulty,
//! galaxy, star lanes, specials) and the victory boxes, with the race
//! chosen at the bottom left and CHANGE RACE to choose again. How the
//! original builds and keeps them (`0x454710`, `0x453a20`, `0x4538b0`) is
//! in "Start new game" in `docs/reverse-engineering/ui-layouts.md`.

use std::path::{Path, PathBuf};

use crate::choose_race::Card;
use crate::dropdown::{self, Dropdown, Item};
use crate::screen::{Area, View};

pub const LAYOUT: &str = "NewGame";
/// The buttons.
pub const START: &str = "ngoRBStG";
pub const BACK: &str = "ngoRBMMu";
pub const CHANGE_RACE: &str = "ngoRBChR";
/// The race panel: its picture, description and name line.
const RACE_PICTURE: &str = "ngoRRaPi";
const RACE_TEXT: &str = "ngoRRPDe";
const RACE_BOX: &str = "ngoRRace";
/// "Auto-run to turn:" and its box (single player only): the computer
/// plays the player's empire until that turn (`0x454450` reads the box,
/// `tGameStatePlayingGame` slot 5 ends the turns and hands it back).
const AUTO_RUN: &str = "AutoRunR";
/// The box's text, an unnamed rect inside it.
const AUTO_RUN_TEXT: &str = "AutoRunR//@4,5";
/// The most digits the box takes.
const AUTO_RUN_DIGITS: usize = 4;

/// The counters, in the original's order (`0x9584b4`): the spinner
/// rect, the least and the most (`0x453c40`, `0x453c70`).
pub const COUNTERS: [(&str, u8, u8); 4] = [
    ("ngoRSpCP", 1, 16),
    ("ngoRSpGT", 1, 20),
    ("ngoRSpCA", 0, 10),
    ("ngoRSpCT", 1, 10),
];
/// The lists, in the original's order (`0x9584c4`): the rect and the
/// string list that names its items (`0x8f9abc`, counts at `0x8f9ab4`).
pub const LISTS: [(&str, &str); 5] = [
    ("ngoRDDEG", "NGREF"),
    ("ngoRDDDi", "NGDIF"),
    ("ngoRDDGa", "NGSIZ"),
    ("ngoRDDSL", "NGSTL"),
    ("ngoRDDSp", "NGSPE"),
];
/// The check boxes and which of the original's six flags each sets
/// (`0x9584d8`; `0x454140`).
pub const CHECKS: [(&str, usize); 4] = [
    ("ngoRChUG", 1),
    ("ngoRChUC", 2),
    ("ngoRChVO", 3),
    ("ngoRChVX", 5),
];
/// Each counter's text, told apart by the spinner it is in.
const COUNTER_TEXT: &str = "ngoRTxSp@4,0";

/// What the screen sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    /// Computer players, minutes per game turn, combats allowed per
    /// turn, minutes per space combat.
    pub counters: [u8; 4],
    /// Random events, difficulty, galaxy, star lanes, specials: the item
    /// chosen in each list.
    pub lists: [u8; 5],
    /// The original's six flags: no space combat timer, no game turn
    /// timer, no limit on combats, the senate win, (unused: the sole
    /// superpower win is always on), the Antaran X's win.
    pub flags: [bool; 6],
    /// Auto-run to this turn; 0 for none (`0x9d942c`, kept in
    /// `quickgame.dat` too).
    pub auto_run: u32,
    /// The player of the last single-player game started, which QUICK
    /// GAME plays again; none until a game was started from START NEW
    /// GAME (`quickgame.dat` holds the race and its picks too).
    pub quick: Option<Quick>,
}

/// The person's side of the last single-player game: the race, the
/// empire's name, the flag and colour picked and any race picks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quick {
    pub race: u8,
    pub name: String,
    pub flag: Option<u8>,
    pub colour: Option<u8>,
    pub picks: Option<Vec<u32>>,
}

/// Keys for [`Quick`] in the remembered choices.
const QUICK_KEYS: [&str; 5] = ["Race", "EmpireName", "Flag", "Colour", "Picks"];

impl Default for Choices {
    /// The original's settings when nothing was saved (`0x4c2a70`,
    /// `0x453a20`): eight computer players, easy, the first galaxy and
    /// star lanes, normal events. A single-player game starts with no limit
    /// on its turns (`0x4bdbe0`), and the options file's own defaults give
    /// ten-minute combats and no limit on how many (`0x41dcbc`, `0x41dd4f`).
    fn default() -> Choices {
        Choices {
            counters: [8, 10, 5, 10],
            lists: [1, 0, 0, 0, 0],
            flags: [false, true, true, true, false, true],
            auto_run: 0,
            quick: None,
        }
    }
}

impl Choices {
    /// The game settings these make: the galaxy and lanes as the rules'
    /// keys (`A` to `G`, `H` to `N`).
    pub fn settings(&self) -> moo3_net::Settings {
        let [events, difficulty, galaxy, lanes, specials] = self.lists;
        let mut s =
            moo3_net::Settings::new(&char::from(b'A' + galaxy).to_string(), None, difficulty);
        s.lanes = Some(char::from(b'H' + lanes).to_string());
        s.events = events;
        s.specials = specials;
        // Conquest always wins; then the X's and the senate.
        s.victories = [true, self.flags[5], self.flags[3]];
        s.combat_timer = (!self.flags[0]).then_some(u32::from(self.counters[3]));
        // Minutes per game turn, unless "no game turn limit".
        s.turn_timer = (!self.flags[1]).then_some(u32::from(self.counters[1]));
        s.combats = (!self.flags[2]).then_some(u32::from(self.counters[2]));
        s
    }

    /// How many computer empires the game has.
    pub fn computers(&self) -> u8 {
        self.counters[0]
    }

    /// Reads remembered choices; a line that is missing, does not read or
    /// is out of range keeps the default.
    pub fn parse(text: &str) -> Choices {
        let mut c = Choices::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key == AUTO_RUN_KEY {
                c.auto_run = value.trim().parse().unwrap_or(0);
                continue;
            }
            if let Some(i) = QUICK_KEYS.iter().position(|k| *k == key) {
                // The race comes first; the rest belong to it.
                let value = value.trim();
                if i == 0 {
                    c.quick = value.parse().ok().map(|race| Quick {
                        race,
                        name: String::new(),
                        flag: None,
                        colour: None,
                        picks: None,
                    });
                } else if let Some(q) = &mut c.quick {
                    match i {
                        1 => q.name = value.to_owned(),
                        2 => q.flag = value.parse().ok(),
                        3 => q.colour = value.parse().ok(),
                        _ => {
                            q.picks = Some(
                                value
                                    .split(',')
                                    .filter_map(|p| p.trim().parse().ok())
                                    .collect(),
                            )
                        }
                    }
                }
                continue;
            }
            let Ok(n) = value.trim().parse::<u8>() else {
                continue;
            };
            if let Some(i) = COUNTERS.iter().position(|(k, _, _)| *k == key) {
                let (_, least, most) = COUNTERS[i];
                if (least..=most).contains(&n) {
                    c.counters[i] = n;
                }
            } else if let Some(i) = LISTS.iter().position(|(k, _)| *k == key) {
                c.lists[i] = n;
            } else if let Some(i) = FLAG_KEYS.iter().position(|k| *k == key) {
                c.flags[i] = n != 0;
            }
        }
        c
    }

    /// The choices as text, one `key=value` line each, keyed by the
    /// screen's rect names.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for ((k, _, _), v) in COUNTERS.iter().zip(self.counters) {
            out.push_str(&format!("{k}={v}\n"));
        }
        for ((k, _), v) in LISTS.iter().zip(self.lists) {
            out.push_str(&format!("{k}={v}\n"));
        }
        for (k, v) in FLAG_KEYS.iter().zip(self.flags) {
            out.push_str(&format!("{k}={}\n", u8::from(v)));
        }
        out.push_str(&format!("{AUTO_RUN_KEY}={}\n", self.auto_run));
        if let Some(q) = &self.quick {
            let [race, name, flag, colour, picks] = QUICK_KEYS;
            out.push_str(&format!("{race}={}\n{name}={}\n", q.race, q.name.trim()));
            if let Some(f) = q.flag {
                out.push_str(&format!("{flag}={f}\n"));
            }
            if let Some(c) = q.colour {
                out.push_str(&format!("{colour}={c}\n"));
            }
            if let Some(p) = &q.picks {
                let p: Vec<String> = p.iter().map(u32::to_string).collect();
                out.push_str(&format!("{picks}={}\n", p.join(",")));
            }
        }
        out
    }

    /// The choices remembered in `path`, or the defaults.
    pub fn load(path: &Path) -> Choices {
        std::fs::read_to_string(path)
            .map(|t| Choices::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(path, self.text()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The auto-run turn's key in the remembered choices.
const AUTO_RUN_KEY: &str = "NumTrnsT";

/// Keys for the six flags in the remembered choices.
const FLAG_KEYS: [&str; 6] = [
    "NoCombatTimer",
    "ngoRChUG",
    "ngoRChUC",
    "ngoRChVO",
    "SoleSuperpower",
    "ngoRChVX",
];

/// Where the last single-player game's choices are kept, as the
/// original keeps them in `quickgame.dat` (`0x454c40` writes it on START
/// GAME, `0x453a20` reads it when the screen opens): `MOO3_NEW_GAME` if
/// set, else `NewGame.ini` in the port's folder of the user's
/// application data. The original's own file stays as it is.
pub fn path() -> PathBuf {
    match std::env::var_os("MOO3_NEW_GAME") {
        Some(p) => PathBuf::from(p),
        None => crate::saves::app_dir().join("NewGame.ini"),
    }
}

/// What a click asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Start,
    Back,
    ChangeRace,
}

/// The screen while it is up.
#[derive(Debug, Clone)]
pub struct Screen {
    pub choices: Choices,
    /// The race chosen, and the empire's name.
    pub race: Card,
    pub name: String,
    /// Each list's items, from the display strings.
    pub items: [Vec<String>; 5],
    /// The auto-run box, or `None` where it is hidden (network games).
    pub auto_run: Option<crate::setup::TextField>,
    /// Whether it has the focus: from a click in it to one anywhere else,
    /// as the original's boxes (`0x70bdb0`).
    pub typing: bool,
    /// The race blurb's first line shown: its box scrolls (plan 7.14, B4).
    pub blurb: crate::scroll_bar::Bar,
    /// The open list, by its place in [`LISTS`], and its box's corner and
    /// size.
    pub open: Option<(usize, [f32; 2], [f32; 2])>,
}

impl Screen {
    /// The screen for `race`, its lists' items from `lists` (a string
    /// list by name).
    pub fn new(
        choices: Choices,
        race: Card,
        name: &str,
        lists: &dyn Fn(&str) -> Option<Vec<String>>,
    ) -> Screen {
        let items = LISTS.map(|(_, key)| lists(key).unwrap_or_default());
        let mut field = crate::setup::TextField::new(AUTO_RUN_DIGITS);
        field.digits = true;
        // `0x454710` writes the number even when it is 0.
        field.insert(&choices.auto_run.to_string());
        Screen {
            choices,
            race,
            name: name.to_owned(),
            items,
            auto_run: Some(field),
            typing: false,
            blurb: crate::scroll_bar::Bar::default(),
            open: None,
        }
    }

    /// The open drop-down's list.
    pub fn list(&self) -> Option<Dropdown> {
        let (i, at, size) = self.open?;
        let items = self.items[i].iter().cloned().map(Item::from).collect();
        let picked = usize::from(self.choices.lists[i]);
        Some(Dropdown::open(at, size, items, picked))
    }

    /// The screen for a network game, where the original hides the
    /// auto-run box. Until a single-player game has been started, its turns
    /// have a limit (`0x4bdbd1`); after one, the screen takes that game's
    /// choices, as a single-player one does (`0x453a20`).
    pub fn networked(mut self) -> Screen {
        if self.choices.quick.is_none() {
            self.choices.flags[1] = false;
        }
        self.auto_run = None;
        self.choices.auto_run = 0;
        self
    }

    /// A click gave the auto-run box the focus, `letters` into its number,
    /// or (`None`) was somewhere else.
    pub fn focus(&mut self, letters: Option<usize>) {
        self.typing = letters.is_some() && self.auto_run.is_some();
        if let (Some(f), Some(at)) = (&mut self.auto_run, letters) {
            f.put_cursor(at);
        }
    }

    /// A key: typing goes into the auto-run box once it is clicked, after
    /// the 0 it opens with unless clicked before it; Enter starts and
    /// Escape (`None`) closes the open list, or goes back.
    pub fn key(&mut self, key: Option<&crate::setup::Key>) -> Option<Done> {
        use crate::setup::Key;
        match key {
            None if self.open.take().is_some() => None,
            None => Some(Done::Back),
            Some(Key::Enter) => Some(Done::Start),
            Some(k) => {
                if let Some(f) = self.auto_run.as_mut().filter(|_| self.typing) {
                    f.key(k);
                    self.choices.auto_run = f.text.parse().unwrap_or(0);
                }
                None
            }
        }
    }

    /// Where the blurb's box is: at 139,35 in the race box, 279 by 128,
    /// its bar 15 wide down its right, from its y 2 to 131.
    fn in_blurb(parts: &[Area], p: [f32; 2]) -> Option<[f32; 2]> {
        let b = parts.iter().find(|a| a.name == RACE_BOX && a.contains(p))?;
        let [x, y] = [p[0] - b.at[0] - 139.0, p[1] - b.at[1] - 37.0];
        ((0.0..279.0).contains(&x) && (0.0..129.0).contains(&y)).then_some([x, y])
    }

    /// The wheel at `p`, as `by` presses of an arrow: the blurb scrolls.
    pub fn wheel(&mut self, parts: &[Area], p: [f32; 2], by: isize) {
        if Self::in_blurb(parts, p).is_some() {
            self.blurb = crate::screen::scroll_step(RACE_TEXT, self.blurb, by);
        }
    }

    /// A click at `p` among the screen's `parts`; `right` for the right
    /// button, which the drop-downs do not take. An open list takes any
    /// click: a line picks, and anywhere else only closes it.
    pub fn click(&mut self, parts: &[Area], p: [f32; 2], right: bool) -> Option<Done> {
        let list = self.list();
        if let Some(((i, _, _), list)) = self.open.take().zip(list) {
            crate::screen::set_pressed(dropdown::CLOSE);
            if let Some(line) = list.line_at(p).and_then(|l| u8::try_from(l).ok()) {
                self.choices.lists[i] = line;
            }
            return None;
        }
        // The blurb's scroll bar: its arrows and track.
        if let Some([_, y]) = Self::in_blurb(parts, p).filter(|q| q[0] >= 264.0) {
            self.blurb = crate::screen::bar_pressed(y, RACE_TEXT, self.blurb);
            return None;
        }
        let on = crate::screen::hit(parts, p)?;
        let name = on.name.clone();
        match name.as_str() {
            START => return Some(Done::Start),
            BACK => return Some(Done::Back),
            CHANGE_RACE => return Some(Done::ChangeRace),
            "_btleft" | "_btright" => {
                // Which counter: the spinner rect under the click.
                let i = COUNTERS
                    .iter()
                    .position(|(c, _, _)| parts.iter().any(|a| a.name == *c && a.contains(p)))?;
                let step = if name == "_btleft" { -1 } else { 1 };
                self.step_counter(i, step);
            }
            _ => {}
        }
        if let Some(i) = LISTS.iter().position(|(l, _)| *l == name) {
            if !right {
                self.open = Some((i, on.at, on.size));
            }
        }
        if let Some(&(_, flag)) = CHECKS.iter().find(|(c, _)| *c == name) {
            self.choices.flags[flag] = !self.choices.flags[flag];
        }
        None
    }

    /// Steps counter `i` by `step`, kept within its least and most
    /// (`0x453e60`).
    pub fn step_counter(&mut self, i: usize, step: i8) {
        let Some(&(_, least, most)) = COUNTERS.get(i) else {
            return;
        };
        let v = &mut self.choices.counters[i];
        *v = v.saturating_add_signed(step).clamp(least, most);
    }

    pub fn content(&self) -> View {
        let mut view = View::default();
        for (i, (rect, _, _)) in COUNTERS.iter().enumerate() {
            view.texts.insert(
                format!("{rect}//{COUNTER_TEXT}"),
                self.choices.counters[i].to_string(),
            );
        }
        // The space combat counter's text sits a pixel lower.
        if let Some(t) = view.texts.remove(&format!("ngoRSpCT//{COUNTER_TEXT}")) {
            view.texts.insert("ngoRSpCT//ngoRTxSp@4,1".into(), t);
        }
        for (i, (rect, _)) in LISTS.iter().enumerate() {
            let item = self.items[i]
                .get(usize::from(self.choices.lists[i]))
                .cloned()
                .unwrap_or_default();
            view.texts.insert((*rect).into(), item);
        }
        for (rect, flag) in CHECKS {
            view.checks.insert(rect.into(), self.choices.flags[flag]);
        }
        // `0x454530`: the race's own picture for this box, by its species
        // and number (`0x6caed0`).
        view.pictures.insert(
            RACE_PICTURE.into(),
            format!("RaceS{}{}", self.race.species, self.race.race),
        );
        // The original draws the race box over the options panel (plan
        // 7.14, B4).
        view.raise.push(RACE_BOX.into());
        view.scroll.insert(RACE_TEXT.into(), self.blurb);
        view.texts
            .insert(RACE_TEXT.into(), self.race.description.clone());
        view.values
            .insert("Chosen Race: %value%".into(), self.race.name.clone());
        match &self.auto_run {
            Some(f) => {
                view.texts
                    .insert(AUTO_RUN_TEXT.into(), f.shown(self.typing));
            }
            None => view.hide.push(AUTO_RUN.into()),
        }
        view
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn card() -> Card {
        Card {
            choice: 0,
            species: 0,
            race: 0,
            name: "TESTERS".into(),
            empire: "TESTERS ".into(),
            pronounce: String::new(),
            description: "They test.".into(),
            picture: "pic_testers".into(),
            traits: Vec::new(),
        }
    }

    fn words(k: &str) -> Option<Vec<String>> {
        let items: &[&str] = match k {
            "NGREF" => &["Rare", "Normal", "Frequent"],
            "NGDIF" => &["Easy", "Medium", "Hard", "Impossible"],
            "NGSIZ" => &["Small", "Large"],
            "NGSTL" => &["Few", "Many"],
            "NGSPE" => &["Fewer", "Average", "More"],
            _ => return None,
        };
        Some(items.iter().map(|i| (*i).to_owned()).collect())
    }

    fn area(name: &str, at: [f32; 2], size: [f32; 2]) -> Area {
        Area {
            name: name.into(),
            at,
            size,
            opens: None,
            clickable: true,
            label: String::new(),
            press: "butmsedwn",
            rollover: None,
            local: at,
            lights: false,
            repeats: false,
            waits: false,
        }
    }

    #[test]
    fn the_defaults_are_the_originals() {
        let s = Choices::default().settings();
        assert_eq!(s.galaxy, "A");
        assert_eq!(s.lanes.as_deref(), Some("H"));
        assert_eq!((s.difficulty, s.events), (0, 1));
        assert_eq!(s.victories, [true; 3]);
        assert_eq!(s.combat_timer, Some(10));
        assert_eq!((s.turn_timer, s.combats), (None, None));
        // The counters beside the ticked boxes (`observed-original.md`).
        assert_eq!(Choices::default().counters, [8, 10, 5, 10]);
        assert_eq!(Choices::default().computers(), 8);
    }

    /// The blurb scrolls by the wheel anywhere over it, and by its bar.
    #[test]
    fn the_wheel_scrolls_the_blurb() {
        let mut s = Screen::new(Choices::default(), card(), "Testers", &words);
        let fit = crate::scroll_bar::Fit {
            room: 129.0,
            tall: 400.0,
        };
        crate::screen::drew_list(RACE_TEXT, fit);
        let parts = [area(RACE_BOX, [100.0, 100.0], [430.0, 200.0])];
        s.wheel(&parts, [150.0, 200.0], 4);
        assert_eq!(s.blurb.above(fit), 0.0, "left of it");
        s.wheel(&parts, [300.0, 200.0], 4);
        let four = crate::scroll_bar::Bar::default().step(4, fit);
        assert_eq!(s.blurb, four);
        s.click(&parts, [100.0 + 139.0 + 270.0, 139.0], false);
        assert_eq!(s.blurb, four.step(-1, fit));
    }

    #[test]
    fn choices_are_remembered() {
        let c = Choices {
            counters: [3, 7, 0, 9],
            lists: [2, 3, 4, 5, 1],
            flags: [true, false, true, false, false, true],
            auto_run: 25,
            quick: None,
        };
        assert_eq!(Choices::parse(&c.text()), c);
        // With the last game's player, for QUICK GAME.
        let mut q = c.clone();
        q.quick = Some(Quick {
            race: 5,
            name: "Terran Union".into(),
            flag: Some(12),
            colour: None,
            picks: Some(vec![3, 0, 7]),
        });
        assert_eq!(Choices::parse(&q.text()), q);
        // Its lines without the race are nothing.
        assert_eq!(Choices::parse("EmpireName=X\nFlag=3\n").quick, None);
        // Lines out of range or unread keep the defaults.
        let d = Choices::parse("ngoRSpCP=40\nngoRDDDi=x\nnonsense\n");
        assert_eq!(d, Choices::default());
        let dir = std::env::temp_dir().join(format!("moo3-new-game-{}", std::process::id()));
        let path = dir.join("NewGame.ini");
        c.save(&path).unwrap();
        assert_eq!(Choices::load(&path), c);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(Choices::load(&path), Choices::default());
    }

    #[test]
    fn lists_counters_and_boxes_change_the_settings() {
        let mut screen = Screen::new(Choices::default(), card(), "Testers", &words);
        let at = |n: &str| area(n, [0.0, 0.0], [10.0, 10.0]);
        // Every box opens its own list and changes nothing by itself.
        for (i, (rect, key)) in LISTS.iter().enumerate() {
            let before = screen.choices.clone();
            screen.click(&[at(rect)], [1.0, 1.0], false);
            let list = screen.list().unwrap();
            let lines: Vec<String> = list.items.iter().map(|i| i.words.clone()).collect();
            assert_eq!(Some(lines), words(key));
            assert_eq!(list.picked, usize::from(before.lists[i]));
            assert_eq!(list.at, [0.0, 10.0]);
            // A click off the list closes it, and does nothing else.
            assert_eq!(screen.click(&[at(START)], [1.0, 1.0], false), None);
            assert!(screen.list().is_none());
            assert_eq!(screen.choices, before);
        }
        // Difficulty's fourth line; a right click opens no list.
        screen.click(&[at("ngoRDDDi")], [1.0, 1.0], true);
        assert!(screen.list().is_none());
        screen.click(&[at("ngoRDDDi")], [1.0, 1.0], false);
        screen.click(&[], [1.0, 45.0], false);
        assert_eq!(screen.choices.lists[1], 3);
        assert!(screen.list().is_none());
        // Escape closes the list before it leaves the screen.
        screen.click(&[at("ngoRDDGa")], [1.0, 1.0], false);
        assert_eq!(screen.key(None), None);
        assert!(screen.list().is_none());
        assert_eq!(screen.choices.lists[2], 0);
        // The senate box clears the senate win.
        screen.click(&[at("ngoRChVO")], [1.0, 1.0], false);
        assert_eq!(screen.choices.settings().victories, [true, true, false]);
        // The original's default is Fewer specials.
        assert_eq!(screen.choices.settings().specials, 0);
        // And no limit on turns, until its box is cleared: then ten minutes.
        assert_eq!(screen.choices.settings().turn_timer, None);
        screen.click(&[at("ngoRChUG")], [1.0, 1.0], false);
        assert_eq!(screen.choices.settings().turn_timer, Some(10));
        // A spinner's right arrow, inside the computer players' spinner,
        // stops at 16.
        let parts = [
            area("ngoRSpCP", [0.0, 0.0], [80.0, 20.0]),
            area("_btright", [60.0, 0.0], [15.0, 15.0]),
        ];
        for _ in 0..20 {
            screen.click(&parts, [65.0, 5.0], false);
        }
        assert_eq!(screen.choices.computers(), 16);
        assert_eq!(
            screen.click(&[at(START)], [1.0, 1.0], false),
            Some(Done::Start)
        );
        let view = screen.content();
        assert_eq!(view.texts["ngoRDDDi"], "Impossible");
        assert_eq!(view.texts["ngoRSpCP//ngoRTxSp@4,0"], "16");
        assert!(!view.checks["ngoRChVO"]);
        assert_eq!(view.pictures["ngoRRaPi"], "RaceS00");
    }

    #[test]
    fn the_auto_run_box_takes_a_turn() {
        use crate::setup::Key;
        let mut screen = Screen::new(Choices::default(), card(), "Testers", &words);
        // It takes nothing, and shows no cursor, until clicked.
        screen.key(Some(&Key::Text("5".into())));
        assert_eq!(screen.content().texts[AUTO_RUN_TEXT], "0");
        screen.focus(Some(1));
        screen.key(Some(&Key::Text("x".into())));
        assert_eq!(
            screen.content().texts[AUTO_RUN_TEXT],
            format!("0{}", crate::setup::CARET)
        );
        screen.key(Some(&Key::Backspace));
        // Only digits go in, at most four.
        for t in ["x", "1", "2", "0", "0", "9"] {
            assert_eq!(screen.key(Some(&Key::Text(t.into()))), None);
        }
        assert_eq!(screen.choices.auto_run, 1200);
        screen.key(Some(&Key::Backspace));
        assert_eq!(screen.choices.auto_run, 120);
        assert_eq!(
            screen.content().texts[AUTO_RUN_TEXT],
            format!("120{}", crate::setup::CARET)
        );
        screen.focus(None);
        assert_eq!(screen.content().texts[AUTO_RUN_TEXT], "120");
        assert_eq!(screen.key(Some(&Key::Enter)), Some(Done::Start));
        assert_eq!(screen.key(None), Some(Done::Back));
        // A remembered turn fills the box; a network game hides it.
        let again = Screen::new(screen.choices.clone(), card(), "Testers", &words);
        assert_eq!(
            again.auto_run.as_ref().map(|f| f.text.as_str()),
            Some("120")
        );
        let net = again.networked();
        assert_eq!(net.choices.auto_run, 0);
        assert!(net.content().hide.contains(&AUTO_RUN.to_owned()));
        // A host's turns have a limit until a game of one's own set it.
        assert_eq!(net.choices.settings().turn_timer, Some(10));
        let played = Choices {
            quick: Some(Quick {
                race: 0,
                name: "Testers".into(),
                flag: None,
                colour: None,
                picks: None,
            }),
            ..Choices::default()
        };
        let net = Screen::new(played, card(), "Testers", &words).networked();
        assert_eq!(net.choices.settings().turn_timer, None);
    }
}
