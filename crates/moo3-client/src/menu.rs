//! The original's main menu (plan 6.8, `MainMenu_Screen` in
//! `FirstMenus.dat`, built by `0x42eaf0`): what the game opens on after
//! its movies.

use crate::screen::View;
use moo3_data::layout::{Kind, Layout};
use moo3_sim::Edition;

pub const LAYOUT: &str = "MainMenu_Screen";

/// What a main menu button asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Choose a race, then play.
    NewGame,
    /// Play the last single-player game's setup again at once, or, with
    /// none kept, the same as NEW GAME (`0x42e9b0`).
    QuickGame,
    LoadGame,
    MultiPlayer,
    Options,
    Credits,
    Quit,
}

/// The choice a click on the rect named `name` makes.
pub fn click(name: &str) -> Option<Choice> {
    Some(match name {
        "NewGameR" => Choice::NewGame,
        "QckGameR" => Choice::QuickGame,
        "LoadGmeR" => Choice::LoadGame,
        "MulPlyrR" => Choice::MultiPlayer,
        "OptionsR" => Choice::Options,
        "CreditsR" => Choice::Credits,
        "QuitGmeR" => Choice::Quit,
        _ => return None,
    })
}

/// The buttons, by their rects.
pub const BUTTONS: [&str; 7] = [
    "NewGameR", "LoadGmeR", "OptionsR", "QckGameR", "CreditsR", "MulPlyrR", "QuitGmeR",
];

/// The races of the picture on the left, in the order of the original's
/// tables (`mmenu_<race>_off` at `0x8f4dc4`, `_on` at `0x8f4e08`): the 16
/// playable races alphabetically, as `0x6cb270` numbers them, then the
/// Antaran.
pub const RACES: [&str; 17] = [
    "cynoid",
    "eoladi",
    "evon",
    "grendarl",
    "human",
    "imsaeis",
    "ithkul",
    "klackon",
    "meklar",
    "nommo",
    "psilon",
    "raas",
    "sakkra",
    "silicoid",
    "tachidi",
    "trilarian",
    "antaran",
];

/// The Antaran's place in [`RACES`]: what the menu shows when no race
/// was played (`lastRacePlayed` is -1 in a fresh `Moo3Prefs.ini`) or the
/// number is out of range (`0x42eaf0` clamps it to 16).
pub const NO_RACE: i32 = 16;

/// The version line over the layout's `v1.00` (`VersNumT`). The original
/// writes `v1.2.5` there (the string at `0x8f4dc0`); the port says what it
/// is, an alpha built on that version (cthis's audit, plan 7.14).
pub const VERSION: &str = "alpha based on v1.2.5";

/// A button's words while the pointer is off it: the colour `0x42ef20`
/// sets on leaving (`0x769570(0x54, 0x73, 0xa2)`). The original keeps
/// colours in 15 bits, so this is 10, 14, 20 of 31 on its screen.
pub const LABEL_REST: [u8; 3] = [84, 115, 162];

/// A button's words under the pointer: the original's white (colour 6 of
/// `0x769680`, every channel full).
pub const LABEL_LIT: [u8; 3] = [255, 255, 255];

/// The bullet before each button's words (`MnuBlltR`): blue, or white
/// while the pointer is on the button. QUIT has its own round one.
fn bullet(button: &str, lit: bool) -> &'static str {
    match (button == "QuitGmeR", lit) {
        (false, false) => "pic_mmbullet_blue",
        (false, true) => "pic_mmbullet_white",
        (true, false) => "pic_mmbullet2_blue",
        (true, true) => "pic_mmbullet2_white",
    }
}

/// The place in [`RACES`] of the race whose portrait is `picture`
/// (`pic_human`), as the original keeps it in `lastRacePlayed`.
pub fn race_number(picture: &str) -> Option<i32> {
    let race = picture.strip_prefix("pic_").unwrap_or(picture);
    RACES[..16]
        .iter()
        .position(|r| r.eq_ignore_ascii_case(race))
        .map(|i| i as i32)
}

/// The menu as the original draws it (`0x42eaf0`, and `0x42ef20` as the
/// pointer comes onto a button and leaves it). `last_race` is the
/// settings' `lastRacePlayed`, `lit` the button under the pointer and
/// `edition` the version picked for new games.
///
/// * The picture on the left (`QckRaceR`) is the last race played, off
///   (`mmenu_human_off`); only while the pointer is on QUICK GAME is it
///   lit (`mmenu_human_on`).
/// * Each button's words are dim blue, and white under the pointer; so
///   is the bullet before them.
/// * The version is the original's own, not the layout's.
pub fn content(last_race: i32, lit: Option<&str>, edition: Edition) -> View {
    let mut view = View::default();
    let race = if (0..=NO_RACE).contains(&last_race) {
        last_race
    } else {
        NO_RACE
    };
    let on = if lit == Some("QckGameR") { "on" } else { "off" };
    view.pictures.insert(
        "QckRaceR".into(),
        format!("mmenu_{}_{on}", RACES[race as usize]),
    );
    for b in BUTTONS {
        let here = lit == Some(b);
        let colour = if here { LABEL_LIT } else { LABEL_REST };
        view.colours.insert(b.into(), colour);
        view.pictures
            .insert(format!("{b}/MnuBlltR"), bullet(b, here).into());
    }
    view.texts.insert("MainMnuR".into(), VERSION.into());
    let words = version_words(edition).to_owned();
    view.texts.insert(VERSION_BOX.into(), words);
    view
}

/// The drop-down box of the version new games are played by (plan 10.0), right
/// after the version line at the screen's foot. The original's menu has none.
pub const VERSION_BOX: &str = "GameVerR";
const VERSION_AT: [f32; 2] = [136.0, 581.0];
const VERSION_SIZE: [f32; 2] = [84.0, 17.0];

/// Whether `p` is on the version line before the box, which opens its list
/// too.
pub fn on_version_line(p: [f32; 2]) -> bool {
    (0.0..VERSION_AT[0]).contains(&p[0])
        && (VERSION_AT[1]..VERSION_AT[1] + VERSION_SIZE[1]).contains(&p[1])
}

/// The layout with the box that [`VERSION_BOX`] copies, and the box.
pub const BOX_FROM: (&str, &str) = ("Emp_Policies_GovernmentType_Panel", "GTypeDDM");

/// A version as the box and its list show it.
pub fn version_words(edition: Edition) -> &'static str {
    match edition {
        Edition::Original => "Original",
        Edition::V1_3 => "1.3",
    }
}

/// The list's lines, in the order of [`Edition::ALL`].
pub fn version_lines() -> Vec<String> {
    Edition::ALL.map(|e| version_words(e).to_owned()).into()
}

/// Puts the version's box into the menu's `layout`, a copy of the one in
/// `other` ([`BOX_FROM`]).
pub fn add_version_box(layout: &mut Layout, other: &Layout) -> Option<()> {
    let rects = |n: &&moo3_data::layout::Node| n.kind == Kind::Rect;
    let from = other.nodes.iter().filter(rects);
    let from = from.clone().find(|n| n.name.text() == BOX_FROM.1)?.id;
    let into = layout.roots().next()?.id;
    let name = moo3_data::layout::Tag(*b"GameVerR");
    layout
        .copy_rect_of(other, from, into, name, VERSION_AT, VERSION_SIZE)
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content_of(last_race: i32, lit: Option<&str>) -> View {
        content(last_race, lit, Edition::Original)
    }

    #[test]
    fn buttons() {
        assert_eq!(click("NewGameR"), Some(Choice::NewGame));
        assert_eq!(click("QckGameR"), Some(Choice::QuickGame));
        assert_eq!(click("QuitGmeR"), Some(Choice::Quit));
        assert_eq!(click("MooLogoR"), None);
        assert!(BUTTONS.iter().all(|b| click(b).is_some()));
    }

    #[test]
    fn the_race_picture_is_off_until_quick_game_is_lit() {
        let human = race_number("pic_human").unwrap();
        assert_eq!(human, 4);
        assert_eq!(
            content_of(human, None).pictures["QckRaceR"],
            "mmenu_human_off"
        );
        assert_eq!(
            content_of(human, Some("NewGameR")).pictures["QckRaceR"],
            "mmenu_human_off"
        );
        assert_eq!(
            content_of(human, Some("QckGameR")).pictures["QckRaceR"],
            "mmenu_human_on"
        );
        // No race played yet, or a number out of range: the Antaran.
        assert_eq!(
            content_of(-1, None).pictures["QckRaceR"],
            "mmenu_antaran_off"
        );
        assert_eq!(
            content_of(40, None).pictures["QckRaceR"],
            "mmenu_antaran_off"
        );
        assert_eq!(
            content_of(-1, Some("QckGameR")).pictures["QckRaceR"],
            "mmenu_antaran_on"
        );
        assert_eq!(race_number("pic_cynoid"), Some(0));
        assert_eq!(race_number("pic_trilarian"), Some(15));
        assert_eq!(race_number("pic_antaran"), None);
    }

    #[test]
    fn words_are_dim_until_the_pointer_is_on_them() {
        let v = content_of(4, Some("CreditsR"));
        assert_eq!(v.colours["CreditsR"], LABEL_LIT);
        assert_eq!(v.colours["QckGameR"], LABEL_REST);
        assert_eq!(v.pictures["CreditsR/MnuBlltR"], "pic_mmbullet_white");
        assert_eq!(v.pictures["NewGameR/MnuBlltR"], "pic_mmbullet_blue");
        assert_eq!(v.pictures["QuitGmeR/MnuBlltR"], "pic_mmbullet2_blue");
        let v = content_of(4, None);
        assert!(BUTTONS.iter().all(|b| v.colours[*b] == LABEL_REST));
        let v = content_of(4, Some("QuitGmeR"));
        assert_eq!(v.pictures["QuitGmeR/MnuBlltR"], "pic_mmbullet2_white");
    }

    #[test]
    fn the_versions_box_shows_the_one_picked() {
        let shown = |e| content(4, None, e).texts[VERSION_BOX].clone();
        assert_eq!(shown(Edition::Original), "Original");
        assert_eq!(shown(Edition::V1_3), "1.3");
        assert_eq!(version_lines(), ["Original", "1.3"]);
        assert!(on_version_line([60.0, 594.0]));
        assert!(!on_version_line([60.0, 570.0]) && !on_version_line([140.0, 594.0]));
    }

    #[test]
    fn the_version_is_the_originals() {
        assert_eq!(
            content_of(-1, None).texts["MainMnuR"],
            "alpha based on v1.2.5"
        );
    }
}
