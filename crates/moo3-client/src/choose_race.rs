//! The original's CHOOSE PLAYER RACE screen (plan 6.8, `ChooseRace_Screen`
//! and `ChooseRaceMP_Screen` in `ChooseRace.dat`).
//!
//! Eight species buttons along the top pick a species group; under them,
//! a card for each of the group's races (one to three) gives its name and
//! the traits it is marked with. The race picked shows below with its
//! picture, pronunciation and description, and the player names the
//! empire. How the original fills it (`0x4276d0` builds the screen,
//! `0x424c60` the race shown, `0x423420` the cards' traits) is in
//! `docs/reverse-engineering/ui-layouts.md`.
//!
//! Beside the name, the player picks a flag from a row of them
//! (`PFlagLst`, filled by `0x4276d0`, a click on one `0x425360`) and, in a
//! game against the computer, a colour from a menu of swatches
//! (`PlyrColR` opens `PlayerColor_Menu`, built by `0x4256c0`).

use crate::screen::{Area, View};
use crate::scroll_bar::{Across, Bar, Fit};
use crate::setup::{Key, TextField};
use moo3_sim::empire::{race_choice, Banner, COLOURS, FLAGS, SPECIES_GROUPS};
use moo3_sim::StartPreference;

/// The row of flags: the box it scrolls in and one flag's place in it.
pub const FLAG_BOX: &str = "PFlagRct";
pub const FLAG_CELL: [f32; 2] = [46.0, 48.0];
/// The row's width in the layout, and the thumb of its scroll bar.
const FLAG_WIDTH: f32 = 184.0;
const FLAG_THUMB: &str = "PFlagShk";
/// The rule under the flags, cut at the box's edge as the original's list
/// box cuts it.
const FLAG_LINE: &str = "Line@0,48";
/// The line under a species button, down to the race cards: one to each
/// button, in their order.
const SPECIES_LINE: &str = "ConLineR";
/// The scroll arrows' size, at the box's bottom corners.
const ARROW: f32 = 15.0;
/// The colour button and the swatch on it.
pub const COLOUR_BUTTON: &str = "PlyrColR";
pub const COLOUR_SWATCH: &str = "ColMenuR";
/// The colour menu (`PlayerColor_Menu`): its size, where its swatches
/// start in it, their size, how far apart they stand and their number to a
/// row.
pub const COLOUR_MENU: &str = "PlayerColor_Menu";
pub const COLOUR_MENU_SIZE: [f32; 2] = [218.0, 118.0];
pub const COLOUR_INSET: f32 = 9.5;
pub const COLOUR_CELL: f32 = 24.0;
pub const COLOUR_STEP: f32 = 25.0;
pub const COLOUR_COLUMNS: u8 = 8;

/// The colour whose swatch is at `p` in the menu.
fn swatch_at(p: [f32; 2]) -> Option<u8> {
    let [col, row] = p.map(|v| (v - COLOUR_INSET) / COLOUR_STEP);
    let on = |v: f32| v >= 0.0 && v.fract() * COLOUR_STEP < COLOUR_CELL;
    let c = row as u8 * COLOUR_COLUMNS + col as u8;
    (on(col) && on(row) && col < f32::from(COLOUR_COLUMNS) && c < COLOURS).then_some(c)
}

/// Something the screen draws over its layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Extra {
    /// Flag `flag` (1 to 38) in a cell of the row, lit if picked.
    Flag {
        flag: u8,
        at: [f32; 2],
        size: [f32; 2],
        /// The row's box, which cuts it: its left and right edges.
        cut: [f32; 2],
        picked: bool,
    },
    /// The colour menu's back, at its corner.
    Menu { at: [f32; 2] },
    /// A swatch of colour `colour`, with a black edge in the menu.
    Swatch {
        colour: u8,
        at: [f32; 2],
        size: [f32; 2],
        edged: bool,
    },
}

pub const LAYOUT: &str = "ChooseRace_Screen";
/// The multi-player version: the same screen, waiting for the host after.
pub const LAYOUT_MP: &str = "ChooseRaceMP_Screen";
/// The most races a species group has, and so the cards.
pub const CARDS: u8 = 3;
/// Where the cards sit in their panel, and so how their texts are named.
const CARD_AT: [&str; 3] = ["RaceCh0R@6,6", "RaceCh1R@266,6", "RaceCh2R@521,6"];
/// The big picture's rect, and its texts (the name, then how to say it).
const PICTURE: &str = "RacePicR";
const PICTURE_NAME: &str = "RacePicR@35,-22/RaceNmeR@16,11";
const DESCRIPTION: &str = "RDescLst";
const DESCRIPTION_SIZE: [f32; 2] = [404.0, 75.0];
/// The description's box: its scroll bar's arrows run down its right
/// side.
pub const DESCRIPTION_BOX: &str = "RDescRct";
/// The empire name box.
const NAME_BOX: &str = "EUINRect@157,3/@2,5";
/// The buttons.
pub const CONFIRM: &str = "CnfrmRct";
pub const BACK: &str = "CncelRct";
pub const CUSTOMIZE: &str = "CustRceR";
/// The most characters an empire name takes here (its `SRTXTEDT`).
pub const NAME_CHARS: usize = 20;
/// A button's frames, as the original's button pictures stack them.
pub const FRAME_UP: u8 = 0;
pub const FRAME_DOWN: u8 = 2;

/// One playable race as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The race choice the game is set up with.
    pub choice: u8,
    /// Its species and race numbers in the rules (`Species`, `Race`).
    pub species: i64,
    pub race: i64,
    /// `RACE{species}_{race}`, as the original shows it (`HUMAN`).
    pub name: String,
    /// The same as the strings have it, which ends in a space (`HUMAN `):
    /// what the empire name box starts with, so the cursor and what is
    /// typed go one space after the name (`0x4276d0`).
    pub empire: String,
    /// `RACE{species}P{race}`: how to say it.
    pub pronounce: String,
    /// `RACE{species}D{race}` in the race descriptions.
    pub description: String,
    /// The race's portrait (`pic_human`).
    pub picture: String,
    /// The traits it is marked with, as `Attribute: Level`.
    pub traits: Vec<String>,
}

/// Race choices with an Orion Senate pick of their own ([`Races::senate`]).
pub type SenatePicks = Vec<(u8, StartPreference)>;

/// Every playable race, from the rules and the display strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Races {
    pub cards: Vec<Card>,
    /// What CUSTOMIZE offers each race.
    pub book: crate::race_picks::Book,
    /// The race choices whose own Orion Senate pick is not random, with it.
    pub senate: SenatePicks,
}

/// The Orion Senate pick `senate` ([`Races::senate`]) has for a race choice.
pub fn senate_pick(senate: &[(u8, StartPreference)], choice: u8) -> StartPreference {
    let own = senate.iter().find(|(c, _)| *c == choice);
    own.map_or_else(Default::default, |(_, s)| *s)
}

impl Races {
    /// The races in `rows` (the `Racemod` table) that the race list
    /// offers, with their traits and the words `words` gives for a
    /// string key.
    pub fn build(
        rows: &[moo3_data::rules::race::Race],
        traits: &[moo3_data::rules::race::RaceTraits],
        words: &dyn Fn(&str) -> Option<String>,
    ) -> Races {
        let mut cards = Vec::new();
        let mut senate = Vec::new();
        for group in 0..SPECIES_GROUPS {
            let members = rows
                .iter()
                .filter(|r| r.ui_species == Some(i64::from(group)));
            for (nth, r) in members.enumerate() {
                let Ok(nth) = u8::try_from(nth) else {
                    break;
                };
                let key = |kind: &str| format!("RACE{}{kind}{:02}", r.species, r.race);
                let empire = words(&key("_")).unwrap_or_else(|| r.name.clone());
                let name = empire.trim().to_owned();
                let marked = traits
                    .iter()
                    .find(|(k, _)| *k == (r.species, r.race))
                    .map_or(&[][..], |(_, t)| t.as_slice());
                let word = |k: &str| words(k).unwrap_or_else(|| k.to_owned());
                let start = StartPreference::of(r);
                if start != StartPreference::Either {
                    senate.push((race_choice(group, nth), start));
                }
                cards.push(Card {
                    choice: race_choice(group, nth),
                    species: r.species,
                    race: r.race,
                    pronounce: words(&key("P")).unwrap_or_default().trim().to_owned(),
                    description: words(&key("D")).unwrap_or_default(),
                    picture: format!("pic_{}", name.to_ascii_lowercase()),
                    name,
                    empire,
                    traits: marked
                        .iter()
                        .map(|t| format!("{}: {}", word(&t.attribute), word(&t.level)))
                        .collect(),
                });
            }
        }
        Races {
            cards,
            book: Default::default(),
            senate,
        }
    }

    /// Every race choice in the list, which computer players draw from.
    pub fn choices(&self) -> Vec<u8> {
        self.cards.iter().map(|c| c.choice).collect()
    }

    /// The races of an install, if its rules and strings read.
    pub fn load(install: &moo3_data::Install) -> Option<Races> {
        let rules = install.rules().ok()?;
        let rows = moo3_data::rules::race::load(&rules).ok()?;
        let traits = moo3_data::rules::race::traits(&rules).unwrap_or_default();
        let strings = install.strings("English").ok();
        let words = |k: &str| strings.as_ref()?.get(k).map(str::to_owned);
        let mut races = Races::build(&rows, &traits, &words);
        if let Ok(picks) = moo3_data::rules::race::picks(&rules) {
            races.book = crate::race_picks::Book::build(&picks, &words);
        }
        Some(races)
    }

    pub fn card(&self, choice: u8) -> Option<&Card> {
        self.cards.iter().find(|c| c.choice == choice)
    }

    /// A species group's races, in order.
    pub fn group(&self, group: u8) -> Vec<&Card> {
        self.cards
            .iter()
            .filter(|c| c.choice % SPECIES_GROUPS == group)
            .collect()
    }

    /// A race's name as the original gives it to an empire by default:
    /// as the cards show it (`HUMAN`, `TRILARIAN`), seen in the name box.
    pub fn title(&self, choice: u8) -> Option<String> {
        Some(self.card(choice)?.name.clone())
    }
}

/// What the screen asks for when it closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// CHOOSE RACE: play this race under this name, with this flag and
    /// colour (no colour on the network screen, which has no colour
    /// button).
    Choose {
        choice: u8,
        name: String,
        banner: Banner,
    },
    /// MAIN MENU.
    Back,
    /// CUSTOMIZE: change the race's picks.
    Customize {
        choice: u8,
        name: String,
        banner: Banner,
    },
}

/// The screen while it is up.
#[derive(Debug, Clone)]
pub struct Screen {
    pub races: Races,
    pub choice: u8,
    pub name: TextField,
    /// Whether the player has typed a name: until then it follows the
    /// race.
    pub named: bool,
    /// The species whose races the cards show. A species button changes it
    /// alone: the race picked stays until a card is clicked (`0x424948`).
    pub shown: u8,
    /// Whether the name box has the focus: from a click in it to one
    /// anywhere else, as the original's boxes (`0x70bdb0`).
    pub typing: bool,
    pub multiplayer: bool,
    /// A line for the player, such as why a button does nothing yet.
    pub note: Option<String>,
    /// The flag picked (1 to 38) and where the row's bar is.
    pub flag: u8,
    pub flags: Across,
    /// 1.3 is picked on the main menu: the bar's arrows step evenly.
    pub even: bool,
    /// The colour picked (0 to 31), and where the colour menu is open.
    pub colour: u8,
    pub menu: Option<[f32; 2]>,
    /// Where the description's bar is.
    pub about: Bar,
}

impl Screen {
    /// The screen with `choice` picked (the first race if it is not one)
    /// and `name` in the name box; an empty name, or the race's own
    /// (as coming back from CUSTOMIZE brings), follows the race.
    pub fn new(races: Races, choice: u8, name: &str, multiplayer: bool) -> Screen {
        let choice = if races.card(choice).is_some() {
            choice
        } else {
            races.cards.first().map_or(0, |c| c.choice)
        };
        let named = !name.trim().is_empty() && races.title(choice).as_deref() != Some(name.trim());
        let mut s = Screen {
            races,
            choice,
            name: TextField::with(name, NAME_CHARS),
            named,
            shown: choice % SPECIES_GROUPS,
            typing: false,
            multiplayer,
            note: None,
            flag: 1,
            flags: Across::default(),
            even: false,
            colour: 0,
            menu: None,
            about: Bar::default(),
        };
        s.follow_race();
        s
    }

    /// The screen as the `edition` picked on the main menu has it: no game is
    /// at hand yet.
    pub fn by(mut self, edition: moo3_sim::Edition) -> Screen {
        self.even = !edition.is_original();
        self
    }

    /// The screen with this flag and colour picked (out of range: the
    /// first), the row scrolled to show the flag.
    pub fn with_banner(mut self, banner: Banner) -> Screen {
        self.flag = banner.flag.filter(|f| (1..=FLAGS).contains(f)).unwrap_or(1);
        self.colour = banner.colour.filter(|&c| c < COLOURS).unwrap_or(0);
        let past = f32::from(self.flag - 1) * FLAG_CELL[0];
        self.flags = Across::at(past, Self::flag_fit(FLAG_WIDTH));
        self
    }

    /// How the row of flags fits a box `width` wide.
    fn flag_fit(width: f32) -> Fit {
        Fit::even(usize::from(FLAGS), FLAG_CELL[0], width)
    }

    /// A click gave the name box the focus, `letters` into the name, or
    /// (`None`) was somewhere else.
    pub fn focus(&mut self, letters: Option<usize>) {
        self.typing = letters.is_some();
        self.name.put_cursor(letters.unwrap_or(self.name.cursor));
    }

    /// Whether `p` is on the open colour menu.
    pub fn on_menu(&self, p: [f32; 2]) -> bool {
        self.menu
            .is_some_and(|at| (0..2).all(|i| (at[i]..at[i] + COLOUR_MENU_SIZE[i]).contains(&p[i])))
    }

    /// A click at `p` (the screen's own coordinates) with the screen laid
    /// out as `areas`: the flags, the colour button and menu, then the
    /// named rects ([`click`](Self::click)).
    pub fn click_at(&mut self, areas: &[Area], p: [f32; 2]) -> Option<Done> {
        if let Some(at) = self.menu {
            if self.on_menu(p) {
                // One on a swatch picks it and closes the menu (`0x4255d0`);
                // one between them does nothing.
                if let Some(c) = swatch_at([p[0] - at[0], p[1] - at[1]]) {
                    self.colour = c;
                    self.menu = None;
                }
                return None;
            }
            // One off it closes it (`0x425520`) and still does what it does
            // there, so the colour button opens it again. The flags' box
            // alone is a still picture while the menu is up (`0x4256c0`).
            self.menu = None;
            if areas.iter().any(|a| a.name == FLAG_BOX && a.contains(p)) {
                return None;
            }
        }
        if let Some(b) = areas.iter().find(|a| a.name == FLAG_BOX && a.contains(p)) {
            let fit = Self::flag_fit(b.size[0]);
            let (x, y) = (p[0] - b.at[0], p[1] - b.at[1]);
            if y < FLAG_CELL[1] {
                let on = (x + self.flags.past(fit)) / FLAG_CELL[0];
                self.flag = (on as u8 + 1).min(FLAGS);
            } else if y >= b.size[1] - ARROW {
                self.flags = self.flags.press(x, fit);
                if self.even {
                    self.flags = self.flags.even();
                }
            }
            return None;
        }
        if let Some(b) = areas
            .iter()
            .find(|a| a.name == DESCRIPTION_BOX && a.contains(p))
        {
            let (x, y) = (p[0] - b.at[0], p[1] - b.at[1]);
            if x >= b.size[0] - ARROW {
                self.about = crate::screen::bar_pressed(y, DESCRIPTION, self.about);
            }
            return None;
        }
        if let Some(b) = areas
            .iter()
            .find(|a| a.name == COLOUR_BUTTON && a.contains(p))
        {
            // It hangs by its right corner from the button's (`AUTOPOS`).
            let end = [0, 1].map(|i| b.at[i] + b.size[i]);
            self.menu = Some([end[0] - COLOUR_MENU_SIZE[0], end[1]]);
            return None;
        }
        let name = crate::screen::hit(areas, p)?.name.clone();
        self.click(&name)
    }

    /// The wheel turned `by` presses of an arrow at `p`: the description scrolls.
    pub fn wheel(&mut self, areas: &[Area], p: [f32; 2], by: isize) {
        let mut boxes = areas.iter().filter(|a| a.name == DESCRIPTION_BOX);
        if boxes.any(|a| a.contains(p)) {
            self.about = crate::screen::scroll_step(DESCRIPTION, self.about, by);
        }
    }

    /// The rows and swatches of [`extras`](Self::extras) that are picked as
    /// the button is let go (`0x425360`, `CALBKI32`), for
    /// [`crate::screen::shown`]. Under the colour menu the flags' box is a
    /// still picture.
    pub fn note(&self, extras: &[Extra]) {
        for e in extras {
            match e {
                Extra::Flag { at, size, cut, .. } if self.menu.is_none() => {
                    let line = crate::screen::row("Flag", *at, *size);
                    let boxed = [cut[1] - cut[0], size[1]];
                    crate::screen::shown_in([cut[0], at[1]], boxed, [line]);
                }
                Extra::Menu { at } => crate::screen::cover_rect(*at, COLOUR_MENU_SIZE),
                Extra::Swatch {
                    at,
                    size,
                    edged: true,
                    ..
                } => crate::screen::shown([crate::screen::row("Swatch", *at, *size)]),
                _ => {}
            }
        }
    }

    /// The flags, swatches and colour menu to draw over the layout laid
    /// out as `areas`.
    pub fn extras(&self, areas: &[Area]) -> Vec<Extra> {
        let mut out = Vec::new();
        if let Some(b) = areas.iter().find(|a| a.name == FLAG_BOX) {
            let past = self.flags.past(Self::flag_fit(b.size[0]));
            for flag in 1..=FLAGS {
                let x = f32::from(flag - 1) * FLAG_CELL[0] - past;
                if x + FLAG_CELL[0] <= 0.0 || x >= b.size[0] {
                    continue;
                }
                out.push(Extra::Flag {
                    flag,
                    at: [b.at[0] + x, b.at[1]],
                    size: FLAG_CELL,
                    cut: [b.at[0], b.at[0] + b.size[0]],
                    picked: flag == self.flag,
                });
            }
        }
        if let Some(s) = areas.iter().find(|a| a.name == COLOUR_SWATCH) {
            out.push(Extra::Swatch {
                colour: self.colour,
                at: s.at,
                size: s.size,
                edged: false,
            });
        }
        if let Some(at) = self.menu {
            out.push(Extra::Menu { at });
            for c in 0..COLOURS {
                let (col, row) = (c % COLOUR_COLUMNS, c / COLOUR_COLUMNS);
                out.push(Extra::Swatch {
                    colour: c,
                    at: [
                        at[0] + COLOUR_INSET + f32::from(col) * COLOUR_STEP,
                        at[1] + COLOUR_INSET + f32::from(row) * COLOUR_STEP,
                    ],
                    size: [COLOUR_CELL; 2],
                    edged: true,
                });
            }
        }
        out
    }

    pub fn layout(&self) -> &'static str {
        if self.multiplayer {
            LAYOUT_MP
        } else {
            LAYOUT
        }
    }

    fn follow_race(&mut self) {
        if !self.named {
            let card = self.races.card(self.choice);
            let own = card.map_or("", |c| c.empire.as_str());
            self.name = TextField::with(own, NAME_CHARS);
        }
    }

    fn pick(&mut self, choice: u8) {
        if self.races.card(choice).is_some() {
            self.choice = choice;
            self.about = Bar::default();
            self.follow_race();
        }
    }

    /// A line of the lobby's chat, which this screen covers: who has left is
    /// shown here too, until the next click. The original has the chat line alone
    /// (`0x4c6ac0`).
    pub fn hear(&mut self, line: &str) {
        let left = line.strip_suffix(" left.");
        // Not what somebody says.
        if left.is_some_and(|who| !who.contains(": ")) {
            self.note = Some(line.to_owned());
        }
    }

    /// A click on the rect named `name`.
    pub fn click(&mut self, name: &str) -> Option<Done> {
        self.note = None;
        if let Some(i) = name
            .strip_prefix("Specie")
            .and_then(|r| r.strip_suffix('R'))
            .and_then(|i| i.parse::<u8>().ok())
        {
            if !self.races.group(i).is_empty() {
                self.shown = i;
            }
            return None;
        }
        if let Some(i) = name
            .strip_prefix("RaceCh")
            .and_then(|r| r.strip_suffix('R'))
            .and_then(|i| i.parse::<u8>().ok())
        {
            self.pick(race_choice(self.shown, i));
            return None;
        }
        match name {
            CONFIRM => self.done(),
            BACK => Some(Done::Back),
            CUSTOMIZE => match self.done()? {
                // RACE PICKS' box shows the name as it stands here.
                Done::Choose { choice, banner, .. } => Some(Done::Customize {
                    choice,
                    name: self.name.text.clone(),
                    banner,
                }),
                other => Some(other),
            },
            _ => None,
        }
    }

    fn done(&self) -> Option<Done> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return None;
        }
        Some(Done::Choose {
            choice: self.choice,
            name: name.to_owned(),
            banner: Banner {
                flag: Some(self.flag),
                colour: (!self.multiplayer).then_some(self.colour),
            },
        })
    }

    /// A key: typing goes to the name box once it is clicked; Enter chooses; Escape (`None`)
    /// goes back.
    pub fn key(&mut self, key: Option<&Key>) -> Option<Done> {
        match key {
            None => Some(Done::Back),
            Some(Key::Enter) => self.done(),
            Some(k) => {
                if self.typing && self.name.key(k) {
                    self.named = true;
                }
                None
            }
        }
    }

    /// What the screen shows.
    pub fn content(&self) -> View {
        let mut view = View::default();
        let group = self.shown;
        for i in 0..SPECIES_GROUPS {
            let frame = if i == group { FRAME_DOWN } else { FRAME_UP };
            view.buttons.insert(format!("Specie{i}R"), frame);
            // The line down to the cards hangs from the button that is down.
            if i != group {
                view.hide.push(format!("{SPECIES_LINE}#{}", i + 1));
            }
        }
        let members = self.races.group(group);
        for (i, at) in (0..CARDS).zip(CARD_AT) {
            let Some(card) = members.get(usize::from(i)) else {
                // A card with no race stays, empty and switched off
                // (`0x424948` hides its words and clears the button's bit).
                view.buttons.insert(format!("RaceCh{i}R"), FRAME_UP);
                view.idle.push(format!("RaceCh{i}R"));
                continue;
            };
            let frame = if card.choice == self.choice {
                FRAME_DOWN
            } else {
                FRAME_UP
            };
            view.buttons.insert(format!("RaceCh{i}R"), frame);
            view.texts
                .insert(format!("{at}/RaceNmeR@0,0"), card.name.clone());
            // The cards' names sit on white bars.
            view.dark.push(format!("{at}/RaceNmeR@0,0"));
            // `CHRSTATF` ends each trait with "/p/p", a blank line between.
            view.texts
                .insert(format!("{at}/RceStatR@15,30"), card.traits.join("/p/p"));
        }
        if let Some(card) = self.races.card(self.choice) {
            view.pictures.insert(PICTURE.into(), card.picture.clone());
            view.texts.insert(PICTURE_NAME.into(), card.name.clone());
            view.texts
                .insert(format!("{PICTURE_NAME}#2"), card.pronounce.clone());
            view.texts
                .insert(DESCRIPTION.into(), card.description.clone());
            // The description list fills its scrolling box, and scrolls in
            // it.
            view.sizes.insert(DESCRIPTION.into(), DESCRIPTION_SIZE);
            view.scroll.insert(DESCRIPTION.into(), self.about);
        }
        view.texts
            .insert(NAME_BOX.into(), self.name.shown(self.typing));
        // The row's template is drawn by `extras`, flag by flag.
        view.hide.push("PFlagTmp".into());
        // The flag row's thumb shows which flags are in view.
        let fit = Self::flag_fit(FLAG_WIDTH);
        self.flags.show_thumb(FLAG_THUMB, fit, &mut view);
        view.sizes.insert(FLAG_LINE.into(), [FLAG_WIDTH, 2.0]);
        if let Some(note) = &self.note {
            view.texts.insert("SelSpecR".into(), note.clone());
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_data::rules::race::{Race, Trait};

    #[test]
    fn a_player_who_left_is_named_until_the_next_click() {
        let mut s = Screen::new(Races::default(), 0, "Ann", true);
        let shown = |s: &Screen| s.content().texts.get("SelSpecR").cloned();
        for said in ["Bo joined.", "Bo: Cy left.", "Bo chose a race."] {
            s.hear(said);
            assert_eq!(shown(&s), None);
        }
        s.hear("Bo left.");
        assert_eq!(shown(&s).as_deref(), Some("Bo left."));
        s.click("nothing");
        assert_eq!(shown(&s), None);
    }

    fn row(name: &str, ui: i64, species: i64, race: i64) -> Race {
        Race {
            name: name.into(),
            ui_species: Some(ui),
            species,
            race,
            modifiers: Vec::new(),
            bio_food: None,
            mineral_food: None,
            pop_food: None,
            food_value: None,
            environment: None,
            techs: None,
            creativity: Vec::new(),
            picks: Vec::new(),
        }
    }

    fn races() -> Races {
        let rows = [
            row("ALPHA", 0, 0, 0),
            row("BETA", 0, 0, 1),
            Race {
                picks: moo3_data::modifier::parse_list("_Senate=1").unwrap(),
                ..row("GAMMA", 1, 3, 0)
            },
            Race {
                ui_species: None,
                ..row("ELDERS", 0, 19, 0)
            },
        ];
        let traits = [(
            (0, 1),
            vec![
                Trait {
                    attribute: "Diplomac".into(),
                    level: "Superior".into(),
                },
                Trait {
                    attribute: "Mining".into(),
                    level: "Poor".into(),
                },
            ],
        )];
        let words = |k: &str| match k {
            "RACE0_00" => Some("ALPHA ".to_owned()),
            "RACE0_01" => Some("BETA ".to_owned()),
            "RACE0P01" => Some("[ BAY tuh ] ".to_owned()),
            "RACE0D01" => Some("Betas are made up.".to_owned()),
            "Diplomac" => Some("Diplomacy".to_owned()),
            _ => None,
        };
        Races::build(&rows, &traits, &words)
    }

    #[test]
    fn races_come_from_the_rules_and_strings() {
        let r = races();
        let choices: Vec<u8> = r.cards.iter().map(|c| c.choice).collect();
        // The groups' first races are 0 and 1; the second race of group 0
        // is 8. The elders are not offered.
        assert_eq!(choices, [0, 8, 1]);
        // The Senate picks that are not random: GAMMA's.
        assert_eq!(r.senate, [(1, StartPreference::Outer)]);
        assert_eq!(senate_pick(&r.senate, 1), StartPreference::Outer);
        assert_eq!(senate_pick(&r.senate, 8), StartPreference::Either);
        let beta = r.card(8).unwrap();
        assert_eq!(beta.name, "BETA");
        assert_eq!(beta.pronounce, "[ BAY tuh ]");
        assert_eq!(beta.picture, "pic_beta");
        assert_eq!(beta.traits, ["Diplomacy: Superior", "Mining: Poor"]);
        // No string: the rules' name, and the key's own words for a level.
        assert_eq!(r.card(1).unwrap().name, "GAMMA");
        assert_eq!(r.title(8).as_deref(), Some("BETA"));
        assert_eq!(r.group(0).len(), 2);
    }

    #[test]
    fn picking_a_species_then_a_race_and_choosing() {
        let mut s = Screen::new(races(), 0, "", false);
        assert_eq!(s.name.text, "ALPHA ");
        let v = s.content();
        assert_eq!(v.buttons["Specie0R"], FRAME_DOWN);
        assert_eq!(v.buttons["RaceCh0R"], FRAME_DOWN);
        assert_eq!(v.texts["RaceCh1R@266,6/RaceNmeR@0,0"], "BETA");
        assert_eq!(
            v.texts["RaceCh1R@266,6/RceStatR@15,30"],
            "Diplomacy: Superior/p/pMining: Poor"
        );
        // The third card is there, empty, and takes no press.
        assert_eq!(v.buttons["RaceCh2R"], FRAME_UP);
        assert_eq!((v.idle.len(), v.idle[0].as_str()), (1, "RaceCh2R"));
        assert!(!v.texts.keys().any(|k| k.starts_with("RaceCh2R")));
        assert_eq!(v.pictures[PICTURE], "pic_alpha");
        // The second card: the name follows the race until typed.
        assert_eq!(s.click("RaceCh1R"), None);
        assert_eq!(s.choice, 8);
        assert_eq!(s.name.text, "BETA ");
        assert_eq!(s.content().texts[DESCRIPTION], "Betas are made up.");
        // Another species: its cards, none of them down, and the race
        // picked still shown below.
        let lines = |v: &View| {
            let line = |i: &u8| !v.hide.contains(&format!("{SPECIES_LINE}#{}", i + 1));
            (0..SPECIES_GROUPS).filter(line).collect::<Vec<_>>()
        };
        assert_eq!(lines(&s.content()), [0]);
        s.click("Specie1R");
        assert_eq!((s.choice, s.name.text.as_str()), (8, "BETA "));
        let v = s.content();
        assert_eq!(lines(&v), [1]);
        assert_eq!(v.buttons["Specie1R"], FRAME_DOWN);
        assert_eq!(v.buttons["RaceCh0R"], FRAME_UP);
        assert_eq!(v.texts["RaceCh0R@6,6/RaceNmeR@0,0"], "GAMMA");
        assert_eq!(v.texts[DESCRIPTION], "Betas are made up.");
        // A card it lacks does nothing; one it has is picked.
        s.click("RaceCh2R");
        assert_eq!(s.choice, 8);
        s.click("RaceCh0R");
        assert_eq!(s.choice, 1);
        // The name box takes nothing, and shows no cursor, until clicked.
        s.key(Some(&Key::Text("x".into())));
        assert_eq!(
            (s.content().texts[NAME_BOX].as_str(), s.named),
            ("GAMMA", false)
        );
        s.focus(Some(0));
        assert!(s.content().texts[NAME_BOX].starts_with(crate::setup::CARET));
        s.key(Some(&Key::End));
        s.key(Some(&Key::Text(" Union".into())));
        s.focus(None);
        assert_eq!(s.content().texts[NAME_BOX], "GAMMA Union");
        s.click("Specie0R");
        s.click("RaceCh0R");
        assert_eq!(s.name.text, "GAMMA Union");
        assert_eq!(
            s.click(CONFIRM),
            Some(Done::Choose {
                choice: 0,
                name: "GAMMA Union".into(),
                banner: Banner {
                    flag: Some(1),
                    colour: Some(0),
                },
            })
        );
        assert_eq!(s.click(BACK), Some(Done::Back));
        assert_eq!(s.key(None), Some(Done::Back));
    }

    #[test]
    fn back_from_customize_the_name_still_follows_the_race() {
        // CUSTOMIZE and back reopens the screen with the race's own name.
        let mut s = Screen::new(races(), 0, "ALPHA ", false);
        s.click("RaceCh1R");
        assert_eq!(s.name.text, "BETA ");
        // A game set up before had the name without its space.
        let mut s = Screen::new(races(), 0, "ALPHA", false);
        assert_eq!(s.name.text, "ALPHA ");
        s.click("RaceCh1R");
        assert_eq!(s.name.text, "BETA ");
        // A typed name stays.
        let mut s = Screen::new(races(), 0, "Zed", false);
        s.click("RaceCh1R");
        assert_eq!(s.name.text, "Zed");
    }

    /// The race's own name ends in a space, as its string does: the cursor
    /// stands after it. The game gets the name without it, and RACE PICKS
    /// the box as it is.
    #[test]
    fn the_cursor_stands_a_space_after_the_races_own_name() {
        let mut s = Screen::new(races(), 0, "", false);
        s.focus(Some(99));
        let marked = format!("ALPHA {}", crate::setup::CARET);
        assert_eq!(s.content().texts[NAME_BOX], marked);
        let Some(Done::Choose { name, .. }) = s.click(CONFIRM) else {
            panic!("not chosen");
        };
        assert_eq!(name, "ALPHA");
        let Some(Done::Customize { name, .. }) = s.click(CUSTOMIZE) else {
            panic!("no picks");
        };
        assert_eq!(name, "ALPHA ");
    }

    #[test]
    fn an_empty_name_does_not_choose() {
        let mut s = Screen::new(races(), 99, "Zed", true);
        assert_eq!(s.choice, 0, "not a race: the first");
        assert_eq!(s.layout(), LAYOUT_MP);
        s.focus(Some(3));
        for _ in 0..3 {
            s.key(Some(&Key::Backspace));
        }
        assert_eq!(s.key(Some(&Key::Enter)), None);
        assert_eq!(s.click(CUSTOMIZE), None, "no name");
        // CUSTOMIZE opens RACE PICKS.
        let mut s = Screen::new(races(), 0, "Zed", true);
        assert!(matches!(
            s.click(CUSTOMIZE),
            Some(Done::Customize { choice: 0, .. })
        ));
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
    fn flags_scroll_and_pick_and_the_colour_menu_picks_a_colour() {
        // The single-player row: 184 wide, four flags, arrows below.
        let parts = [
            area(FLAG_BOX, [500.0, 400.0], [184.0, 65.0]),
            area(COLOUR_BUTTON, [700.0, 450.0], [65.0, 17.0]),
            area(COLOUR_SWATCH, [701.0, 451.0], [47.0, 15.0]),
        ];
        let mut s = Screen::new(races(), 0, "Zed", false);
        let flags = |s: &Screen| -> Vec<u8> {
            s.extras(&parts)
                .iter()
                .filter_map(|e| match e {
                    Extra::Flag { flag, .. } => Some(*flag),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(flags(&s), [1, 2, 3, 4]);
        // The right arrow moves the thumb five pixels and the row 51, so
        // the flags at its edges are cut; then the flag at 115.
        s.click_at(&parts, [680.0, 460.0]);
        assert_eq!(flags(&s), [2, 3, 4, 5, 6]);
        match s.extras(&parts)[0] {
            Extra::Flag { at, cut, .. } => assert_eq!((at[0], cut), (495.0, [500.0, 684.0])),
            ref other => panic!("{other:?}"),
        }
        s.click_at(&parts, [500.0 + 2.5 * 46.0, 420.0]);
        assert_eq!(s.flag, 4);
        // The flags wait for the button to be let go, not under the menu.
        let waits = |s: &Screen, p: [f32; 2]| {
            crate::screen::begin_shown();
            s.note(&s.extras(&parts));
            crate::screen::transform(&mut [], 1.0, [0.0; 2]);
            crate::screen::shown_under(p).is_some_and(|a| a.waits)
        };
        assert!(waits(&s, [501.0, 420.0]) && !waits(&s, [499.0, 420.0]));
        assert!(!waits(&s, [510.0, 460.0]), "the arrow");
        let mut open = s.clone();
        open.click_at(&parts, [710.0, 455.0]);
        assert!(!waits(&open, [501.0, 420.0]));
        let c = open.menu.map(|at| at.map(|v| v + COLOUR_INSET + 1.0));
        assert!(waits(&open, c.unwrap()));
        // The track moves it by its box's width.
        s.click_at(&parts, [660.0, 460.0]);
        assert_eq!(flags(&s), [6, 7, 8, 9, 10]);
        // The colour button opens the menu under its right end, and a
        // second click leaves it open; a swatch (the second row's third)
        // picks and closes it.
        s.click_at(&parts, [710.0, 455.0]);
        let at = s.menu.unwrap();
        assert_eq!(at, [765.0 - COLOUR_MENU_SIZE[0], 467.0]);
        s.click_at(&parts, [710.0, 455.0]);
        assert_eq!(s.menu, Some(at));
        // Its edge, the lines between its swatches and what is past the
        // last do nothing.
        for p in [[3.0, 3.0], [9.5 + 24.5, 20.0], [212.0, 20.0], [20.0, 113.0]] {
            s.click_at(&parts, [at[0] + p[0], at[1] + p[1]]);
            assert_eq!((s.colour, s.menu), (0, Some(at)), "{p:?}");
        }
        let swatches = s
            .extras(&parts)
            .iter()
            .filter(|e| matches!(e, Extra::Swatch { .. }))
            .count();
        assert_eq!(swatches, 1 + usize::from(COLOURS));
        let p = [
            at[0] + COLOUR_INSET + 2.4 * COLOUR_STEP,
            at[1] + COLOUR_INSET + 1.4 * COLOUR_STEP,
        ];
        s.click_at(&parts, p);
        assert_eq!((s.colour, s.menu), (10, None));
        // A click off the menu closes it and does what it does there, but
        // on the flags, which are a still picture under it.
        let card = [parts.to_vec(), vec![area("RaceCh1R", [0.0; 2], [50.0; 2])]].concat();
        s.click_at(&card, [710.0, 455.0]);
        s.click_at(&card, [10.0, 10.0]);
        assert_eq!((s.colour, s.menu, s.choice), (10, None, 8));
        s.click_at(&card, [710.0, 455.0]);
        s.click_at(&card, [660.0, 420.0]);
        assert_eq!((s.flag, s.menu), (4, None));
        match s.key(Some(&Key::Enter)) {
            Some(Done::Choose { banner, .. }) => {
                assert_eq!((banner.flag, banner.colour), (Some(4), Some(10)));
            }
            other => panic!("{other:?}"),
        }
        // The thumb, 16 of a track of 154, goes with the pointer to the end.
        s.flags = Across::default();
        let [from, long] = s.content().thumbs[FLAG_THUMB];
        assert_eq!((from, (long * 154.0).round()), (0.0, 16.0));
        let on = [520.0, 460.0];
        crate::thumb::press(on, || s.click_at(&parts, on));
        crate::thumb::moved([400.0, 0.0], || {
            s.click_at(&parts, on);
        });
        crate::thumb::release();
        assert_eq!(flags(&s), [35, 36, 37, 38]);
        // Reopened with the picks; the network screen has no colour.
        let s = Screen::new(races(), 0, "Zed", true).with_banner(Banner {
            flag: Some(38),
            colour: Some(10),
        });
        assert_eq!(flags(&s), [35, 36, 37, 38]);
        match s.done() {
            Some(Done::Choose { banner, .. }) => assert_eq!(banner.colour, None),
            other => panic!("{other:?}"),
        }
    }
}
