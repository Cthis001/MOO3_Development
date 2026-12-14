//! The original's START NEW GAME screen (plan 6.8, `NewGame` in
//! `NewGameOptions.dat`), shown after CHOOSE PLAYER RACE.
//!
//! Four counters (computer players, minutes per turn, combats per turn,
//! minutes per space combat), five lists (random events, difficulty,
//! galaxy, star lanes, specials) and the victory boxes, with the race
//! chosen at the bottom left and CHANGE RACE to choose again. How the
//! original builds and keeps them (`0x454710`, `0x453a20`, `0x4538b0`) is
//! in "Start new game" in `docs/reverse-engineering/ui-layouts.md`.

use crate::choose_race::Card;
use crate::screen::{Area, View};

pub const LAYOUT: &str = "NewGame";
/// The buttons.
pub const START: &str = "ngoRBStG";
pub const BACK: &str = "ngoRBMMu";
pub const CHANGE_RACE: &str = "ngoRBChR";
/// The race panel: its picture, description and name line.
const RACE_PICTURE: &str = "ngoRRaPi";
const RACE_TEXT: &str = "ngoRRPDe";
/// What the port does not do yet: run turns by themselves.
const AUTO_RUN: &str = "AutoRunR";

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
}

impl Default for Choices {
    /// The original's settings when nothing was saved (`0x4c2a70`, then
    /// `0x453a20`): eight computer players, easy, the first galaxy and
    /// star lanes, normal events, five-minute combats.
    fn default() -> Choices {
        Choices {
            counters: [8, 10, 5, 5],
            lists: [1, 0, 0, 0, 0],
            flags: [false, false, false, true, false, true],
        }
    }
}

impl Choices {
    /// The game settings these make: the galaxy and lanes as the rules'
    /// keys (`A` to `G`, `H` to `N`).
    pub fn settings(&self) -> moo3_net::Settings {
        let [events, difficulty, galaxy, lanes, _specials] = self.lists;
        let mut s =
            moo3_net::Settings::new(&char::from(b'A' + galaxy).to_string(), None, difficulty);
        s.lanes = Some(char::from(b'H' + lanes).to_string());
        s.events = events;
        // Conquest always wins; then the X's and the senate.
        s.victories = [true, self.flags[5], self.flags[3]];
        s.combat_timer = (!self.flags[0]).then_some(u32::from(self.counters[3]));
        s
    }

    /// How many computer empires the game has.
    pub fn computers(&self) -> u8 {
        self.counters[0]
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
        Screen {
            choices,
            race,
            name: name.to_owned(),
            items,
        }
    }

    /// A click at `p` among the screen's `parts`; `back` for the right
    /// button, which steps a list back.
    pub fn click(&mut self, parts: &[Area], p: [f32; 2], back: bool) -> Option<Done> {
        let name = crate::screen::hit(parts, p).map(|a| a.name.clone())?;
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
            let n = self.items[i].len().max(1) as u8;
            let v = &mut self.choices.lists[i];
            *v = if back { (*v + n - 1) % n } else { (*v + 1) % n };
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
        view.pictures
            .insert(RACE_PICTURE.into(), self.race.picture.clone());
        view.texts
            .insert(RACE_TEXT.into(), self.race.description.clone());
        view.values
            .insert("Chosen Race: %value%".into(), self.race.name.clone());
        view.hide.push(AUTO_RUN.into());
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Card {
        Card {
            choice: 0,
            species: 0,
            race: 0,
            name: "TESTERS".into(),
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
        }
    }

    #[test]
    fn the_defaults_are_the_originals() {
        let s = Choices::default().settings();
        assert_eq!(s.galaxy, "A");
        assert_eq!(s.lanes.as_deref(), Some("H"));
        assert_eq!((s.difficulty, s.events), (0, 1));
        assert_eq!(s.victories, [true; 3]);
        assert_eq!(s.combat_timer, Some(5));
        assert_eq!(Choices::default().computers(), 8);
    }

    #[test]
    fn lists_counters_and_boxes_change_the_settings() {
        let mut screen = Screen::new(Choices::default(), card(), "Testers", &words);
        let at = |n: &str| area(n, [0.0, 0.0], [10.0, 10.0]);
        // Difficulty steps forward, and back round to the end.
        screen.click(&[at("ngoRDDDi")], [1.0, 1.0], false);
        assert_eq!(screen.choices.lists[1], 1);
        screen.click(&[at("ngoRDDDi")], [1.0, 1.0], true);
        screen.click(&[at("ngoRDDDi")], [1.0, 1.0], true);
        assert_eq!(screen.choices.lists[1], 3);
        // The galaxy list wraps after its two items.
        screen.click(&[at("ngoRDDGa")], [1.0, 1.0], false);
        screen.click(&[at("ngoRDDGa")], [1.0, 1.0], false);
        assert_eq!(screen.choices.lists[2], 0);
        // The senate box clears the senate win.
        screen.click(&[at("ngoRChVO")], [1.0, 1.0], false);
        assert_eq!(screen.choices.settings().victories, [true, true, false]);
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
        assert_eq!(view.pictures["ngoRRaPi"], "pic_testers");
    }
}
