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

use crate::screen::View;
use crate::setup::{Key, TextField};
use moo3_sim::empire::{race_choice, SPECIES_GROUPS};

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
/// The empire name box.
const NAME_BOX: &str = "EUINRect@157,3/@2,5";
/// The buttons.
pub const CONFIRM: &str = "CnfrmRct";
pub const BACK: &str = "CncelRct";
pub const CUSTOMIZE: &str = "CustRceR";
/// The most characters an empire name takes here.
const NAME_CHARS: usize = 24;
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
    /// `RACE{species}P{race}`: how to say it.
    pub pronounce: String,
    /// `RACE{species}D{race}` in the race descriptions.
    pub description: String,
    /// The race's portrait (`pic_human`).
    pub picture: String,
    /// The traits it is marked with, as `Attribute: Level`.
    pub traits: Vec<String>,
}

/// Every playable race, from the rules and the display strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Races {
    pub cards: Vec<Card>,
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
        for group in 0..SPECIES_GROUPS {
            let members = rows
                .iter()
                .filter(|r| r.ui_species == Some(i64::from(group)));
            for (nth, r) in members.enumerate() {
                let Ok(nth) = u8::try_from(nth) else {
                    break;
                };
                let key = |kind: &str| format!("RACE{}{kind}{:02}", r.species, r.race);
                let name = words(&key("_"))
                    .map(|w| w.trim().to_owned())
                    .unwrap_or_else(|| r.name.clone());
                let marked = traits
                    .iter()
                    .find(|(k, _)| *k == (r.species, r.race))
                    .map_or(&[][..], |(_, t)| t.as_slice());
                let word = |k: &str| words(k).unwrap_or_else(|| k.to_owned());
                cards.push(Card {
                    choice: race_choice(group, nth),
                    species: r.species,
                    race: r.race,
                    pronounce: words(&key("P")).unwrap_or_default().trim().to_owned(),
                    description: words(&key("D")).unwrap_or_default(),
                    picture: format!("pic_{}", name.to_ascii_lowercase()),
                    name,
                    traits: marked
                        .iter()
                        .map(|t| format!("{}: {}", word(&t.attribute), word(&t.level)))
                        .collect(),
                });
            }
        }
        Races { cards }
    }

    /// The races of an install, if its rules and strings read.
    pub fn load(install: &moo3_data::Install) -> Option<Races> {
        let rules = install.rules().ok()?;
        let rows = moo3_data::rules::race::load(&rules).ok()?;
        let traits = moo3_data::rules::race::traits(&rules).unwrap_or_default();
        let strings = install.strings("English").ok();
        let words = |k: &str| strings.as_ref()?.get(k).map(str::to_owned);
        Some(Races::build(&rows, &traits, &words))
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

    /// A race's name as a word (`Human`), for an empire's default name.
    pub fn title(&self, choice: u8) -> Option<String> {
        let name = &self.card(choice)?.name;
        let mut out = name.to_ascii_lowercase();
        if let Some(first) = out.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        Some(out)
    }
}

/// What the screen asks for when it closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// CHOOSE RACE: play this race under this name.
    Choose { choice: u8, name: String },
    /// MAIN MENU.
    Back,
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
    pub multiplayer: bool,
    /// A line for the player, such as why a button does nothing yet.
    pub note: Option<String>,
}

impl Screen {
    /// The screen with `choice` picked (the first race if it is not one)
    /// and `name` in the name box; an empty name follows the race.
    pub fn new(races: Races, choice: u8, name: &str, multiplayer: bool) -> Screen {
        let choice = if races.card(choice).is_some() {
            choice
        } else {
            races.cards.first().map_or(0, |c| c.choice)
        };
        let mut s = Screen {
            races,
            choice,
            name: TextField::with(name, NAME_CHARS),
            named: !name.is_empty(),
            multiplayer,
            note: None,
        };
        s.follow_race();
        s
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
            let title = self.races.title(self.choice).unwrap_or_default();
            self.name = TextField::with(&title, NAME_CHARS);
        }
    }

    fn pick(&mut self, choice: u8) {
        if self.races.card(choice).is_some() {
            self.choice = choice;
            self.follow_race();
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
            // A species button: its first race.
            self.pick(race_choice(i, 0));
            return None;
        }
        if let Some(i) = name
            .strip_prefix("RaceCh")
            .and_then(|r| r.strip_suffix('R'))
            .and_then(|i| i.parse::<u8>().ok())
        {
            self.pick(race_choice(self.choice % SPECIES_GROUPS, i));
            return None;
        }
        match name {
            CONFIRM => self.done(),
            BACK => Some(Done::Back),
            CUSTOMIZE => {
                self.note = Some("Custom races are not in the port yet.".into());
                None
            }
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
        })
    }

    /// A key: typing goes to the name box; Enter chooses; Escape (`None`)
    /// goes back.
    pub fn key(&mut self, key: Option<&Key>) -> Option<Done> {
        match key {
            None => Some(Done::Back),
            Some(Key::Enter) => self.done(),
            Some(k) => {
                if self.name.key(k) {
                    self.named = true;
                }
                None
            }
        }
    }

    /// What the screen shows.
    pub fn content(&self) -> View {
        let mut view = View::default();
        let group = self.choice % SPECIES_GROUPS;
        for i in 0..SPECIES_GROUPS {
            let frame = if i == group { FRAME_DOWN } else { FRAME_UP };
            view.buttons.insert(format!("Specie{i}R"), frame);
        }
        let members = self.races.group(group);
        for (i, at) in (0..CARDS).zip(CARD_AT) {
            let Some(card) = members.get(usize::from(i)) else {
                view.hide.push(format!("RaceCh{i}R"));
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
            view.texts
                .insert(format!("{at}/RceStatR@15,30"), card.traits.join("/p"));
        }
        if let Some(card) = self.races.card(self.choice) {
            view.pictures.insert(PICTURE.into(), card.picture.clone());
            view.texts.insert(PICTURE_NAME.into(), card.name.clone());
            view.texts
                .insert(format!("{PICTURE_NAME}#2"), card.pronounce.clone());
            view.texts
                .insert(DESCRIPTION.into(), card.description.clone());
            // The description list fills its scrolling box.
            view.sizes.insert(DESCRIPTION.into(), DESCRIPTION_SIZE);
        }
        view.texts.insert(NAME_BOX.into(), self.name.shown(true));
        // The flags and colours are the slot's in the port.
        view.hide.push("PlyFlgsR".into());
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
        }
    }

    fn races() -> Races {
        let rows = [
            row("ALPHA", 0, 0, 0),
            row("BETA", 0, 0, 1),
            row("GAMMA", 1, 3, 0),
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
        let beta = r.card(8).unwrap();
        assert_eq!(beta.name, "BETA");
        assert_eq!(beta.pronounce, "[ BAY tuh ]");
        assert_eq!(beta.picture, "pic_beta");
        assert_eq!(beta.traits, ["Diplomacy: Superior", "Mining: Poor"]);
        // No string: the rules' name, and the key's own words for a level.
        assert_eq!(r.card(1).unwrap().name, "GAMMA");
        assert_eq!(r.title(8).as_deref(), Some("Beta"));
        assert_eq!(r.group(0).len(), 2);
    }

    #[test]
    fn picking_a_species_then_a_race_and_choosing() {
        let mut s = Screen::new(races(), 0, "", false);
        assert_eq!(s.name.text, "Alpha");
        let v = s.content();
        assert_eq!(v.buttons["Specie0R"], FRAME_DOWN);
        assert_eq!(v.buttons["RaceCh0R"], FRAME_DOWN);
        assert_eq!(v.texts["RaceCh1R@266,6/RaceNmeR@0,0"], "BETA");
        assert_eq!(
            v.texts["RaceCh1R@266,6/RceStatR@15,30"],
            "Diplomacy: Superior/pMining: Poor"
        );
        assert!(v.hide.contains(&"RaceCh2R".to_owned()));
        assert_eq!(v.pictures[PICTURE], "pic_alpha");
        // The second card: the name follows the race until typed.
        assert_eq!(s.click("RaceCh1R"), None);
        assert_eq!(s.choice, 8);
        assert_eq!(s.name.text, "Beta");
        assert_eq!(s.content().texts[DESCRIPTION], "Betas are made up.");
        // Another species: its first race; a card it lacks does nothing.
        s.click("Specie1R");
        assert_eq!(s.choice, 1);
        s.click("RaceCh2R");
        assert_eq!(s.choice, 1);
        s.key(Some(&Key::End));
        s.key(Some(&Key::Text(" Union".into())));
        s.click("Specie0R");
        assert_eq!(s.name.text, "Gamma Union");
        assert_eq!(
            s.click(CONFIRM),
            Some(Done::Choose {
                choice: 0,
                name: "Gamma Union".into()
            })
        );
        assert_eq!(s.click(BACK), Some(Done::Back));
        assert_eq!(s.key(None), Some(Done::Back));
    }

    #[test]
    fn an_empty_name_does_not_choose() {
        let mut s = Screen::new(races(), 99, "Zed", true);
        assert_eq!(s.choice, 0, "not a race: the first");
        assert_eq!(s.layout(), LAYOUT_MP);
        for _ in 0..3 {
            s.key(Some(&Key::Backspace));
        }
        assert_eq!(s.key(Some(&Key::Enter)), None);
        s.click(CUSTOMIZE);
        assert!(s.content().texts["SelSpecR"].contains("not in the port"));
    }
}
