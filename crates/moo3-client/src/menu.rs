//! The original's main menu (plan 6.8, `MainMenu_Screen` in
//! `FirstMenus.dat`): what the game opens on after its movies.

use crate::screen::View;

pub const LAYOUT: &str = "MainMenu_Screen";

/// What a main menu button asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Choose a race, then play.
    NewGame,
    /// Play at once with a race picked for the player.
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

/// The menu's picture on the left (`QckRaceR`): the race QUICK GAME
/// plays, lit, or the Antaran when there is none. Each button shows the
/// first frame of its picture (`CALBKATO`, empty) and the one under the
/// pointer, `lit`, the second.
pub fn content(quick_race: Option<&str>, lit: Option<&str>) -> View {
    let mut view = View::default();
    for b in BUTTONS {
        view.buttons.insert(b.into(), u8::from(lit == Some(b)));
    }
    let picture = match quick_race {
        Some(race) => format!("mmenu_{}_on", race.to_ascii_lowercase()),
        None => "mmenu_antaran_off".to_owned(),
    };
    view.pictures.insert("QckRaceR".into(), picture);
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_picture() {
        assert_eq!(click("NewGameR"), Some(Choice::NewGame));
        assert_eq!(click("QuitGmeR"), Some(Choice::Quit));
        assert_eq!(click("MooLogoR"), None);
        assert_eq!(
            content(Some("HUMAN"), None).pictures["QckRaceR"],
            "mmenu_human_on"
        );
        let v = content(None, Some("QuitGmeR"));
        assert_eq!(v.pictures["QckRaceR"], "mmenu_antaran_off");
        assert_eq!(v.buttons["QuitGmeR"], 1);
        assert_eq!(v.buttons["NewGameR"], 0);
        assert!(BUTTONS.iter().all(|b| click(b).is_some()));
    }
}
