//! RACE PICKS (`RacePicks_Screen`, `0x426da0`), behind CHOOSE PLAYER
//! RACE's CUSTOMIZE: the race's picks, each with its options and what
//! they cost, the points left, and the empire's name.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4bad60: The race picks screen: lists the picks, adds up their points and keeps to the rules
//   between them.
// - 0x4bb280: The race picks screen: lists the picks, adds up their points and keeps to the rules
//   between them.
// - 0x4bb6d0: The race picks screen: lists the picks, adds up their points and keeps to the rules
//   between them.
// - 0x4bbbc0: The race picks screen: lists the picks, adds up their points and keeps to the rules
//   between them.
// - 0x4bcc60: The race picks screen: lists the picks, adds up their points and keeps to the rules
//   between them.

use moo3_data::rules::race::{RaceKey, RacePicks};

use crate::choose_race::Card;
use crate::screen::{Area, View};
use crate::scroll_bar::{showing, Bar, Fit};
use crate::setup::{Key, TextField};

pub const LAYOUT: &str = "RacePicks_Screen";
/// The option panel of a one-of pick, laid over `PckOptsR`.
pub const RADIO_LAYOUT: &str = "RacePicks_RadioGroup_Rect";
/// The option panel of the special attributes.
pub const CHECK_LAYOUT: &str = "RacePicks_Checkboxes_Rect";
/// Where either option panel goes.
pub const OPTIONS: &str = "PckOptsR";
/// The list of picks, its box (the arrows run down its right side) and
/// its row template.
const PICK_LIST: &str = "RPcksLst";
const PICK_BOX: &str = "RPkcsRct";
/// The current picks: list, box and row template.
const CURRENT_LIST: &str = "PicksLst";
const CURRENT_BOX: &str = "PicksRct";
/// Both lists' row template.
pub const ROW_TEMPLATE: &str = "RPickTmp";
/// Each row is this tall.
pub const ROW: f32 = 25.0;
/// The scroll arrows' size at the boxes' right side.
const ARROW: f32 = 15.0;
/// The points left (`PcksTotT`).
const TOTAL: &str = "PicksTot";
/// The selected pick's name (`SPckNmeT`).
const PICK_NAME: &str = "SPckNmeR";
/// The race's portrait, and its name and how to say it on it.
const PICTURE: &str = "RacePicR";
const PICTURE_NAME: &str = "RacePicR@10,292/RaceNmeR@16,11";
/// The empire name box.
const NAME_BOX: &str = "EUINRect@154,2/@2,5";
use crate::choose_race::NAME_CHARS;
/// The options' descriptions: a row each (`OptDtlR%d`), with a name and a
/// description.
const DETAIL_ROWS: usize = 5;
/// The options' descriptions' list and its box, which scrolls it.
const DETAIL_LIST: &str = "PDescLst";
const DETAIL_BOX: &str = "PDescRct";
/// The lists' scroll bar thumbs.
const PICK_THUMB: &str = "RPcksShk";
const CURRENT_THUMB: &str = "PicksShk";
pub const BACK: &str = "CncelRct";
pub const RESET: &str = "ResetRct";
pub const CONFIRM: &str = "CnfrmRct";
/// The radio buttons (`RBtnR001` on) and check boxes (`CboxR000` on).
const RADIO_BUTTON: &str = "RBtnR";
const CHECK_BOX: &str = "CboxR";
const RADIO_GROUP: &str = "POptsRgp";
const CHECK_GROUP: &str = "POptsChx";
/// The most options a panel shows.
const PANEL_OPTIONS: usize = 5;

/// The picks as the screen shows them: [`RacePicks`] with its display
/// strings looked up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Book {
    pub points: Vec<(RaceKey, i64)>,
    pub picks: Vec<Pick>,
    /// "Yes" and "No" for the special attributes in the current picks
    /// (`CMNYES2`, `CMNNO2`).
    pub yes_no: [String; 2],
    /// CONFIRM's words over a game in play (`CMNCLOSE`).
    pub close: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub label: String,
    pub checkbox: bool,
    /// Each option's name and description.
    pub options: Vec<(String, String)>,
    pub costs: Vec<(RaceKey, Vec<Option<i64>>)>,
}

impl Book {
    pub fn build(data: &RacePicks, words: &dyn Fn(&str) -> Option<String>) -> Book {
        let word = |k: &str| words(k).map_or_else(|| k.to_owned(), |w| w.trim().to_owned());
        Book {
            points: data.points.clone(),
            picks: data
                .tables
                .iter()
                .map(|t| Pick {
                    label: word(&t.label),
                    checkbox: t.checkbox,
                    options: t
                        .options
                        .iter()
                        .map(|o| (word(&o.name), word(&o.description)))
                        .collect(),
                    costs: t.costs.clone(),
                })
                .collect(),
            yes_no: [word("CMNYES2"), word("CMNNO2")],
            close: word("CMNCLOSE"),
        }
    }

    fn costs(&self, pick: usize, race: RaceKey) -> &[Option<i64>] {
        self.picks
            .get(pick)
            .and_then(|p| p.costs.iter().find(|(k, _)| *k == race))
            .map_or(&[][..], |(_, c)| c.as_slice())
    }

    /// The race's own picks, as RESET ALL PICKS sets them (`0x426a90`).
    pub fn defaults(&self, race: RaceKey) -> Vec<u32> {
        (0..self.picks.len())
            .map(|i| {
                let free = self
                    .costs(i, race)
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| **c == Some(0));
                if self.picks[i].checkbox {
                    free.fold(0, |bits, (o, _)| bits | 1 << o)
                } else {
                    free.map(|(o, _)| o as u32).next().unwrap_or(0)
                }
            })
            .collect()
    }

    /// Whether option `option` of pick `pick` is taken.
    fn taken(&self, picks: &[u32], pick: usize, option: usize) -> bool {
        let Some(&p) = picks.get(pick) else {
            return false;
        };
        if self.picks[pick].checkbox {
            option < 32 && p & (1 << option) != 0
        } else {
            p as usize == option
        }
    }

    /// The points left: the race's points less what the picks cost
    /// (`0x4258c0`).
    pub fn left(&self, race: RaceKey, picks: &[u32]) -> i64 {
        let points = self
            .points
            .iter()
            .find(|(k, _)| *k == race)
            .map_or(0, |(_, p)| *p);
        let mut spent = 0;
        for (i, pick) in self.picks.iter().enumerate() {
            for o in 0..pick.options.len() {
                if self.taken(picks, i, o) {
                    spent += self.costs(i, race).get(o).copied().flatten().unwrap_or(0);
                }
            }
        }
        points - spent
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// BACK TO CHOOSE RACE.
    Back,
    /// CONFIRM: the picks are kept and the game goes on as CHOOSE RACE's
    /// would.
    Confirm,
}

/// One line drawn over the screen: a list row's words at `at` (the row
/// template's place), lit when `lit`.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Which list: the picks (false) or the current picks (true).
    pub current: bool,
    pub at: [f32; 2],
    /// The top and the foot of its box, which cut it.
    pub cut: [f32; 2],
    pub words: String,
    /// The current picks' second column: the cost.
    pub cost: String,
    pub lit: bool,
}

#[derive(Debug, Clone)]
pub struct Screen {
    pub card: Card,
    pub book: Book,
    pub picks: Vec<u32>,
    /// The pick whose options show.
    pub selected: usize,
    /// Where each list's bar is, and the option descriptions'.
    pub bars: [Bar; 2],
    pub detail: Bar,
    pub name: TextField,
    /// Whether the name box has the focus: from a click in it to one
    /// anywhere else, as the original's boxes (`0x70bdb0`).
    pub typing: bool,
    /// Opened from GAME MENU over a game (`0x95788c`): it only shows the
    /// picks, and its one button closes it.
    pub shows_only: bool,
}

impl Screen {
    /// The screen for the race on `card`, with `picks` if the player has
    /// changed it before, else its own.
    pub fn new(card: Card, book: Book, picks: Option<Vec<u32>>, name: &str) -> Screen {
        let race = (card.species, card.race);
        let own = book.defaults(race);
        let picks = picks.filter(|p| p.len() == own.len()).unwrap_or(own);
        Screen {
            card,
            book,
            picks,
            selected: 0,
            bars: Default::default(),
            detail: Bar::default(),
            name: TextField::with(name, NAME_CHARS),
            typing: false,
            shows_only: false,
        }
    }

    /// Shows the picks of a game in play, the race's own unless `picks`
    /// changed them, with nothing to change (`0x426da0` with no button).
    pub fn show_only(&mut self, picks: Option<Vec<u32>>) {
        let own = self.book.defaults(self.race());
        self.picks = picks.filter(|p| p.len() == own.len()).unwrap_or(own);
        self.shows_only = true;
    }

    fn race(&self) -> RaceKey {
        (self.card.species, self.card.race)
    }

    /// The points left.
    pub fn left(&self) -> i64 {
        self.book.left(self.race(), &self.picks)
    }

    /// Whether CONFIRM takes the picks: no points overspent and a name.
    pub fn can_confirm(&self) -> bool {
        self.shows_only || self.left() >= 0 && !self.name.text.trim().is_empty()
    }

    /// The current picks' rows: a pick and its option, or each special
    /// attribute and whether it is taken, with what it costs.
    fn current_rows(&self) -> Vec<(String, String)> {
        let race = self.race();
        let mut out = Vec::new();
        for (i, pick) in self.book.picks.iter().enumerate() {
            let costs = self.book.costs(i, race);
            if pick.checkbox {
                for (o, (name, _)) in pick.options.iter().enumerate() {
                    let on = self.book.taken(&self.picks, i, o);
                    let word = &self.book.yes_no[usize::from(!on)];
                    let cost = if on {
                        costs.get(o).copied().flatten().unwrap_or(0)
                    } else {
                        0
                    };
                    out.push((format!("{name}: {word}"), cost.to_string()));
                }
            } else {
                let o = self.picks.get(i).copied().unwrap_or(0) as usize;
                let name = pick.options.get(o).map_or("", |(n, _)| n.as_str());
                let cost = costs.get(o).copied().flatten().unwrap_or(0);
                out.push((format!("{}: {name}", pick.label), cost.to_string()));
            }
        }
        out
    }

    /// How a list's `n` rows fit its box.
    fn fit(n: usize, boxed: &Area) -> Fit {
        Fit::within(boxed, n as f32 * ROW)
    }

    /// The rows of both lists that show, whole or cut, where they go.
    pub fn rows(&self, areas: &[Area]) -> Vec<Row> {
        let picks = self.book.picks.iter();
        let picks = picks.map(|p| (p.label.clone(), String::new())).collect();
        let lists: [(_, _, Vec<_>); 2] = [
            (PICK_LIST, PICK_BOX, picks),
            (CURRENT_LIST, CURRENT_BOX, self.current_rows()),
        ];
        let find = |n: &str| areas.iter().find(|a| a.name == n);
        let mut out = Vec::new();
        for (k, (list, boxed, rows)) in lists.into_iter().enumerate() {
            let (Some(list), Some(boxed)) = (find(list), find(boxed)) else {
                continue;
            };
            let above = self.bars[k].above(Self::fit(rows.len(), boxed));
            let tall = vec![ROW; rows.len()];
            for (i, down) in showing(&tall, above, boxed.size[1]) {
                let (words, cost) = rows[i].clone();
                out.push(Row {
                    current: k == 1,
                    at: [list.at[0], list.at[1] + down],
                    cut: [boxed.at[1], boxed.at[1] + boxed.size[1]],
                    words,
                    cost,
                    lit: k == 0 && i == self.selected,
                });
            }
        }
        out
    }

    /// The box of the picks' list without its scroll bar: its rows are
    /// picked as the button is let go (`tToggleRect`, `0x700430`).
    pub fn pick_room(areas: &[Area]) -> Option<([f32; 2], [f32; 2])> {
        let b = areas.iter().find(|a| a.name == PICK_BOX)?;
        Some((b.at, [b.size[0] - ARROW, b.size[1]]))
    }

    /// A click gave the name box the focus, `letters` into the name, or
    /// (`None`) was somewhere else. Over a game in play it takes none.
    pub fn focus(&mut self, letters: Option<usize>) {
        let letters = letters.filter(|_| !self.shows_only);
        self.typing = letters.is_some();
        self.name.put_cursor(letters.unwrap_or(self.name.cursor));
    }

    /// A click at `p`; `areas` holds the screen's rects and the option
    /// panel's.
    pub fn click_at(&mut self, areas: &[Area], p: [f32; 2]) -> Option<Done> {
        let find = |n: &str| areas.iter().find(|a| a.name == n);
        for (list, (name, len)) in [
            (PICK_BOX, self.book.picks.len()),
            (CURRENT_BOX, self.current_rows().len()),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(b) = find(name).filter(|b| b.contains(p)) else {
                continue;
            };
            let fit = Self::fit(len, b);
            let (x, y) = (p[0] - b.at[0], p[1] - b.at[1]);
            if x >= b.size[0] - ARROW {
                self.bars[list] = self.bars[list].press(y, fit);
            } else if list == 0 {
                let i = ((y + self.bars[0].above(fit)) / ROW) as usize;
                if i < len && i != self.selected {
                    self.selected = i;
                    self.detail = Bar::default();
                }
            }
            return None;
        }
        if let Some(b) = find(DETAIL_BOX).filter(|b| b.contains(p)) {
            let (x, y) = (p[0] - b.at[0], p[1] - b.at[1]);
            if x >= b.size[0] - ARROW {
                self.detail = crate::screen::bar_pressed(y, DETAIL_LIST, self.detail);
            }
            return None;
        }
        let name = crate::screen::hit(areas, p)?.name.clone();
        self.click(&name)
    }

    /// The wheel turned `by` presses of an arrow at `p`: the list or the text under it
    /// scrolls.
    pub fn wheel(&mut self, areas: &[Area], p: [f32; 2], by: isize) {
        let find = |n: &str| areas.iter().find(|a| a.name == n && a.contains(p));
        if let Some(b) = find(PICK_BOX) {
            self.bars[0] = self.bars[0].step(by, Self::fit(self.book.picks.len(), b));
        } else if let Some(b) = find(CURRENT_BOX) {
            self.bars[1] = self.bars[1].step(by, Self::fit(self.current_rows().len(), b));
        } else if find(DETAIL_BOX).is_some() {
            self.detail = crate::screen::scroll_step(DETAIL_LIST, self.detail, by);
        }
    }

    /// A click on the rect called `name`.
    pub fn click(&mut self, name: &str) -> Option<Done> {
        let race = self.race();
        let checkbox = self
            .book
            .picks
            .get(self.selected)
            .is_some_and(|p| p.checkbox);
        let costs = self.book.costs(self.selected, race).to_vec();
        let option = if checkbox {
            name.strip_prefix(CHECK_BOX)
                .and_then(|n| n.parse::<usize>().ok())
        } else {
            name.strip_prefix(RADIO_BUTTON)
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| n.checked_sub(1))
        };
        if let Some(o) = option {
            // An option the race cannot take does nothing (`X`).
            if !self.shows_only && costs.get(o).copied().flatten().is_some() {
                if let Some(p) = self.picks.get_mut(self.selected) {
                    if checkbox {
                        *p ^= 1 << o;
                    } else {
                        *p = o as u32;
                    }
                }
            }
            return None;
        }
        match name {
            BACK if !self.shows_only => Some(Done::Back),
            RESET if !self.shows_only => {
                self.picks = self.book.defaults(race);
                None
            }
            CONFIRM if self.can_confirm() => Some(Done::Confirm),
            _ => None,
        }
    }

    /// A key: typing goes into the name once its box is clicked; Enter confirms and Escape
    /// (`None`) goes back.
    pub fn key(&mut self, key: Option<&Key>) -> Option<Done> {
        match key {
            None => Some(Done::Back),
            Some(Key::Enter) => self.can_confirm().then_some(Done::Confirm),
            Some(_) if !self.typing => None,
            Some(k) => {
                self.name.key(k);
                None
            }
        }
    }

    /// The option panel for the selected pick: which layout, and what it
    /// shows.
    pub fn panel(&self) -> (&'static str, View) {
        let mut view = View::default();
        let Some(pick) = self.book.picks.get(self.selected) else {
            return (RADIO_LAYOUT, view);
        };
        let costs = self.book.costs(self.selected, self.race());
        for o in 0..PANEL_OPTIONS {
            let rect = if pick.checkbox {
                format!("{CHECK_BOX}{o:03}")
            } else {
                format!("{RADIO_BUTTON}{:03}", o + 1)
            };
            let Some((name, _)) = pick.options.get(o) else {
                view.hide.push(rect);
                continue;
            };
            // An option the race cannot take shows no cost.
            let cost = costs
                .get(o)
                .copied()
                .flatten()
                .map_or_else(String::new, |c| c.to_string());
            view.texts.insert(rect.clone(), name.clone());
            view.texts.insert(format!("{rect}#2"), cost);
            // `0x4262f0`: greyed when the race cannot take it, and all of
            // them over a game in play.
            if self.shows_only || costs.get(o).copied().flatten().is_none() {
                let group = if pick.checkbox {
                    CHECK_GROUP
                } else {
                    RADIO_GROUP
                };
                view.buttons.insert(format!("{group}/{rect}"), 3);
                view.colours.insert(rect.clone(), [156, 154, 156]);
            }
            if pick.checkbox {
                view.checks
                    .insert(rect, self.book.taken(&self.picks, self.selected, o));
            }
        }
        if pick.checkbox {
            (CHECK_LAYOUT, view)
        } else {
            let chosen = self.picks.get(self.selected).copied().unwrap_or(0);
            view.radio.insert(RADIO_GROUP.into(), chosen as usize);
            (RADIO_LAYOUT, view)
        }
    }

    /// Where the pick lists' scroll bar thumbs sit, with the screen laid
    /// out as `areas`.
    pub fn thumbs(&self, areas: &[Area], view: &mut View) {
        let lists = [
            (PICK_BOX, PICK_THUMB, self.book.picks.len()),
            (CURRENT_BOX, CURRENT_THUMB, self.current_rows().len()),
        ];
        for (list, (boxed, thumb, len)) in lists.into_iter().enumerate() {
            let Some(b) = areas.iter().find(|a| a.name == boxed) else {
                continue;
            };
            self.bars[list].show_thumb(thumb, Self::fit(len, b), view);
        }
    }

    /// What the screen shows.
    pub fn content(&self) -> View {
        let mut view = View::default();
        // CONFIRM greys out while the picks cost more points than the
        // race has, or the empire has no name.
        if !self.can_confirm() {
            view.buttons.insert(CONFIRM.into(), 3);
        }
        if self.shows_only {
            view.hide.extend([BACK.into(), RESET.into()]);
            view.texts.insert(CONFIRM.into(), self.book.close.clone());
        }
        // The options' descriptions scroll in their box.
        view.scroll.insert(DETAIL_LIST.into(), self.detail);
        view.flowed.push(DETAIL_LIST.into());
        // The rows are drawn by `rows`, one by one.
        view.hide.push(ROW_TEMPLATE.into());
        if let Some(pick) = self.book.picks.get(self.selected) {
            view.texts.insert(PICK_NAME.into(), pick.label.clone());
            for i in 0..DETAIL_ROWS {
                let row = format!("OptDtlR{i}");
                match pick.options.get(i) {
                    Some((name, description)) => {
                        view.texts
                            .insert(format!("{row}//OptNameR@12,0"), name.clone());
                        view.texts
                            .insert(format!("{row}//OptDescR@12,17"), description.clone());
                    }
                    None => view.hide.push(row),
                }
            }
        }
        view.pictures
            .insert(PICTURE.into(), self.card.picture.clone());
        view.texts
            .insert(PICTURE_NAME.into(), self.card.name.clone());
        view.texts
            .insert(format!("{PICTURE_NAME}#2"), self.card.pronounce.clone());
        view.texts.insert(TOTAL.into(), self.left().to_string());
        view.texts
            .insert(NAME_BOX.into(), self.name.shown(self.typing));
        view
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn book() -> Book {
        let race = (3, 1);
        Book {
            points: vec![(race, 5)],
            picks: vec![
                Pick {
                    label: "Mining".into(),
                    checkbox: false,
                    options: vec![
                        ("Great".into(), "Digs well".into()),
                        ("Fair".into(), "Digs".into()),
                        ("Weak".into(), "Digs badly".into()),
                    ],
                    costs: vec![(race, vec![Some(20), Some(0), Some(-10)])],
                },
                Pick {
                    label: "Special".into(),
                    checkbox: true,
                    options: vec![
                        ("Keen".into(), String::new()),
                        ("Lucky".into(), String::new()),
                    ],
                    costs: vec![(race, vec![Some(10), None])],
                },
            ],
            yes_no: ["Yes".into(), "No".into()],
            close: "Close".into(),
        }
    }

    fn card() -> Card {
        Card {
            choice: 9,
            species: 3,
            race: 1,
            name: "TESTERS".into(),
            empire: "TESTERS ".into(),
            pronounce: "TES-ters".into(),
            description: String::new(),
            picture: "pic_testers".into(),
            traits: Vec::new(),
        }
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
            track: None,
            waits: false,
        }
    }

    #[test]
    fn picks_cost_points_and_confirm_waits_for_them() {
        let mut s = Screen::new(card(), book(), None, "Testers");
        // The race's own picks: Fair, and no special attribute.
        assert_eq!(s.picks, [1, 0]);
        assert_eq!(s.left(), 5);
        // Great costs 20 of the 5 points: CONFIRM does nothing.
        s.click("RBtnR001");
        assert_eq!(s.picks[0], 0);
        assert_eq!(s.left(), -15);
        assert_eq!(s.click(CONFIRM), None);
        assert_eq!(s.content().buttons[CONFIRM], 3, "greyed while overspent");
        // Weak gives 10 back; Keen spends 10; Lucky is not for this race.
        s.click("RBtnR003");
        s.selected = 1;
        s.click("CboxR000");
        s.click("CboxR001");
        assert_eq!(s.picks, [2, 1]);
        assert_eq!(s.left(), 5);
        assert_eq!(s.click(CONFIRM), Some(Done::Confirm));
        assert!(!s.content().buttons.contains_key(CONFIRM));
        // The name box takes nothing, and shows no cursor, until clicked.
        s.key(Some(&Key::Text("x".into())));
        assert_eq!(s.content().texts[NAME_BOX], "Testers");
        s.focus(Some(7));
        s.key(Some(&Key::Text("!".into())));
        assert_eq!(s.name.text, "Testers!");
        assert!(s.content().texts[NAME_BOX].ends_with(crate::setup::CARET));
        s.focus(None);
        assert_eq!(s.content().texts[NAME_BOX], "Testers!");
        // A name is needed too.
        s.name = TextField::with("", NAME_CHARS);
        assert_eq!(s.key(Some(&Key::Enter)), None);
        s.click(RESET);
        assert_eq!(s.picks, [1, 0]);
        assert_eq!(s.click(BACK), Some(Done::Back));
    }

    #[test]
    fn the_lists_and_panels_show_the_picks() {
        let mut s = Screen::new(card(), book(), Some(vec![2, 1]), "Testers");
        let areas = [
            area(PICK_BOX, [0.0, 0.0], [255.0, 46.0]),
            area(PICK_LIST, [0.0, 0.0], [240.0, 25.0]),
            area(CURRENT_BOX, [300.0, 0.0], [442.0, 100.0]),
            area(CURRENT_LIST, [300.0, 0.0], [427.0, 25.0]),
        ];
        let rows = s.rows(&areas);
        // The pick list shows a row and the top of the next (46 / 25), the
        // first one lit.
        let picks: Vec<_> = rows.iter().filter(|r| !r.current).collect();
        assert_eq!(picks.len(), 2);
        assert_eq!((picks[1].at, picks[1].cut), ([0.0, 25.0], [0.0, 46.0]));
        assert_eq!(picks[0].words, "Mining");
        assert!(picks[0].lit);
        let current: Vec<_> = rows.iter().filter(|r| r.current).collect();
        assert_eq!(current[0].words, "Mining: Weak");
        assert_eq!(current[0].cost, "-10");
        assert_eq!(current[1].words, "Keen: Yes");
        assert_eq!(current[2].words, "Lucky: No");
        assert_eq!(current[2].at, [300.0, 50.0]);
        // The thumbs show how much of each list is in view.
        let mut view = View::default();
        s.thumbs(&areas, &mut view);
        assert_eq!(view.thumbs[PICK_THUMB], [0.0, 15.0 / 16.0]);
        assert_eq!(view.still, [CURRENT_THUMB], "all of it shows");
        // The arrow scrolls the pick list, by the four pixels below; a click
        // selects the row that is under it now.
        s.click_at(&areas, [250.0, 40.0]);
        assert_eq!(s.rows(&areas)[0].at, [0.0, -4.0]);
        s.thumbs(&areas, &mut view);
        assert_eq!(view.thumbs[PICK_THUMB], [1.0 / 16.0, 15.0 / 16.0]);
        assert_eq!(s.content().scroll[DETAIL_LIST], Bar::default());
        s.click_at(&areas, [10.0, 23.0]);
        assert_eq!(s.selected, 1);
        let (layout, panel) = s.panel();
        assert_eq!(layout, CHECK_LAYOUT);
        assert_eq!(panel.texts["CboxR000"], "Keen");
        assert_eq!(panel.texts["CboxR000#2"], "10");
        assert_eq!(panel.texts["CboxR001#2"], "");
        assert!(panel.checks["CboxR000"]);
        assert!(panel.hide.contains(&"CboxR002".to_owned()));
        s.selected = 0;
        let (layout, panel) = s.panel();
        assert_eq!(layout, RADIO_LAYOUT);
        assert_eq!(panel.radio[RADIO_GROUP], 2);
        assert!(panel.hide.contains(&"RBtnR004".to_owned()));
        let view = s.content();
        assert_eq!(view.texts[TOTAL], "5");
        assert_eq!(view.texts[PICK_NAME], "Mining");
        assert_eq!(view.texts["OptDtlR1//OptDescR@12,17"], "Digs");
        assert!(view.hide.contains(&"OptDtlR3".to_owned()));
    }

    /// Over a game in play the picks only show: nothing changes them, and
    /// CLOSE is the one button.
    #[test]
    fn a_game_in_play_only_shows_its_picks() {
        let mut s = Screen::new(card(), book(), Some(vec![2, 1]), "Mine");
        s.show_only(None);
        assert_eq!(s.picks, book().defaults((3, 1)));
        // More points than the race has, as a changed game's may be here.
        s.show_only(Some(vec![0, 1]));
        assert_eq!(s.click("RBtnR003"), None);
        assert_eq!(s.click(RESET), None);
        assert_eq!(s.click(BACK), None);
        s.focus(Some(0));
        assert_eq!(s.key(Some(&Key::Text("x".into()))), None);
        assert_eq!(
            (s.picks.as_slice(), s.name.text.as_str()),
            (&[0, 1][..], "Mine")
        );
        let view = s.content();
        assert_eq!(view.texts[CONFIRM], "Close");
        assert!(view.hide.contains(&BACK.to_owned()) && view.hide.contains(&RESET.to_owned()));
        assert_eq!(s.panel().1.buttons["POptsRgp/RBtnR001"], 3);
        assert_eq!(s.click(CONFIRM), Some(Done::Confirm));
    }
}
