//! The player's settings and the original's GAME OPTIONS screen (plan
//! 7.2, `Options_Screen` in `Options.dat`).
//!
//! The settings live in `Settings.ini` next to the saves folder, as
//! `key=value` lines. The keys are the names the original gives these
//! settings in its own `Moo3Prefs.ini`, and the values are written as the
//! original writes them (volumes as 0 to 100, switches as 0 or 1), so its
//! file reads too. Lines the port does not know are left out.

use crate::main_screen::ScreenContent;
use crate::screen::View;
use std::path::{Path, PathBuf};

pub const LAYOUT: &str = "Options_Screen";
/// The most a volume goes to: the screen's bars run `pic_vol00` to
/// `pic_vol11`.
pub const VOLUME_STEPS: u8 = 11;
/// How the original stores a volume step: it writes the step times 9 and
/// reads the value divided by 9 (seen in the running game: 75 shows 8 bars,
/// 50 shows 5, 100 shows 11; one step up from 50 is written as 54).
pub const VOLUME_UNIT: u32 = 9;

/// The settings the port keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Interface sounds, music and space combat sounds, 0 to 11.
    pub ui_volume: u8,
    pub music_volume: u8,
    pub combat_volume: u8,
    /// Open the SITREP screen after every turn.
    pub sitrep_every_turn: bool,
    /// Play the movies.
    pub cinematics: bool,
    /// Kept for the screens that will use them: diplomacy animations,
    /// the Master's notes, space combat's control shelf and damage text.
    pub diplomacy_animations: bool,
    pub masters_notes: bool,
    pub control_shelf_up: bool,
    pub damage_text: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            // The original's own defaults (a fresh `Moo3Prefs.ini`:
            // `UISoundEffects=75`, `MusicVolume=50`,
            // `SpaceCombatSoundEffectsVolume=100`, `checkSitrepEveryTurn=1`).
            ui_volume: 8,
            music_volume: 5,
            combat_volume: 11,
            sitrep_every_turn: true,
            cinematics: true,
            diplomacy_animations: true,
            masters_notes: true,
            control_shelf_up: true,
            damage_text: true,
        }
    }
}

/// A volume step as a gain, 0 to 1.
pub fn gain(step: u8) -> f32 {
    f32::from(step.min(VOLUME_STEPS)) / f32::from(VOLUME_STEPS)
}

/// The settings file: `MOO3_SETTINGS` if set, else `Settings.ini` in the
/// port's folder of the user's application data.
pub fn path() -> PathBuf {
    match std::env::var_os("MOO3_SETTINGS") {
        Some(p) => PathBuf::from(p),
        None => crate::saves::app_dir().join("Settings.ini"),
    }
}

const UI: &str = "UISoundEffects";
const MUSIC: &str = "MusicVolume";
const COMBAT: &str = "SpaceCombatSoundEffectsVolume";
const SITREP: &str = "checkSitrepEveryTurn";
const CINEMATICS: &str = "showCinematics";
const DIPLOMACY: &str = "showDiploAnimations";
const NOTES: &str = "showMastersNotes";
const SHELF: &str = "spaceCombatControlShelfUp";
const DAMAGE: &str = "showSCDamageText";

impl Options {
    /// Reads settings text; what is missing or does not read keeps its
    /// default.
    pub fn parse(text: &str) -> Options {
        let mut o = Options::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Ok(n) = value.trim().parse::<u32>() else {
                continue;
            };
            let on = n != 0;
            let step = u8::try_from(n / VOLUME_UNIT)
                .unwrap_or(VOLUME_STEPS)
                .min(VOLUME_STEPS);
            match key.trim() {
                UI => o.ui_volume = step,
                MUSIC => o.music_volume = step,
                COMBAT => o.combat_volume = step,
                SITREP => o.sitrep_every_turn = on,
                CINEMATICS => o.cinematics = on,
                DIPLOMACY => o.diplomacy_animations = on,
                NOTES => o.masters_notes = on,
                SHELF => o.control_shelf_up = on,
                DAMAGE => o.damage_text = on,
                _ => {}
            }
        }
        o
    }

    pub fn text(&self) -> String {
        let b = |v: bool| u32::from(v);
        let vol = |step: u8| u32::from(step.min(VOLUME_STEPS)) * VOLUME_UNIT;
        [
            (UI, vol(self.ui_volume)),
            (MUSIC, vol(self.music_volume)),
            (COMBAT, vol(self.combat_volume)),
            (SITREP, b(self.sitrep_every_turn)),
            (CINEMATICS, b(self.cinematics)),
            (DIPLOMACY, b(self.diplomacy_animations)),
            (NOTES, b(self.masters_notes)),
            (SHELF, b(self.control_shelf_up)),
            (DAMAGE, b(self.damage_text)),
        ]
        .iter()
        .map(|(k, v)| format!("{k}={v}\n"))
        .collect()
    }

    /// The settings in `path`, or the defaults when there are none.
    pub fn load(path: &Path) -> Options {
        std::fs::read_to_string(path)
            .map(|t| Options::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(path, self.text()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The screen's radio groups, by name, and what each sets. The damage
/// text group shares the sitrep group's name, so it goes by its place.
pub const GROUPS: &[&str] = &[
    "SitrpOnR",
    "CinemOnR",
    "DipAnOnR",
    "MastNOnR",
    "CtrlShlR",
    DAMAGE_GROUP,
];
pub const DAMAGE_GROUP: &str = "SitrpOnR@85.5,287";
/// Where the space combat options start across the screen: a `SitrpOnR`
/// right of this is the damage text group.
pub const SPACE_LEFT: f32 = 452.0;

/// A radio group's key from its rect name and where it is on the screen.
pub fn group_key(name: &str, at: [f32; 2]) -> String {
    if name == "SitrpOnR" && at[0] >= SPACE_LEFT {
        DAMAGE_GROUP.to_owned()
    } else {
        name.to_owned()
    }
}

/// The value boxes the port does not use yet, which show "-": help
/// speed, animation speed, cursor, graphic detail, reminders, space
/// combat detail and the scheduler. The alarm clock shows its own
/// "00:00".
const UNUSED_BOXES: &[&str] = &[
    "HelpSpdR",
    "UIAniSpR",
    "CursTypR",
    "GfxDetlR",
    "RemndTmR@239,45",
    "SpcDetlR",
    "SchdTimR",
];

/// What a click on the screen asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// CONFIRM OPTIONS: keep these.
    Confirm(Options),
    /// BACK TO MAIN MENU: leave them as they were.
    Back,
}

/// The screen while it is up: the settings as being changed.
#[derive(Debug, Clone)]
pub struct Screen {
    pub edit: Options,
}

impl Screen {
    pub fn new(now: &Options) -> Screen {
        Screen { edit: now.clone() }
    }

    fn switch(&mut self, group: &str) -> Option<&mut bool> {
        let o = &mut self.edit;
        Some(match group {
            "SitrpOnR" => &mut o.sitrep_every_turn,
            "CinemOnR" => &mut o.cinematics,
            "DipAnOnR" => &mut o.diplomacy_animations,
            "MastNOnR" => &mut o.masters_notes,
            "CtrlShlR" => &mut o.control_shelf_up,
            DAMAGE_GROUP => &mut o.damage_text,
            _ => return None,
        })
    }

    /// A click on a radio button: `RBtnR002` (On, or Raised) or
    /// `RBtnR001` (Off, or Lowered) of `group` (a [`group_key`]).
    pub fn radio(&mut self, group: &str, button: &str) {
        let on = match button {
            "RBtnR002" => true,
            "RBtnR001" => false,
            _ => return,
        };
        if let Some(s) = self.switch(group) {
            *s = on;
        }
    }

    /// A click on a button by its rect name.
    pub fn click(&mut self, name: &str) -> Option<Done> {
        let o = &mut self.edit;
        let (volume, up) = match name {
            "CnfrmRct" => return Some(Done::Confirm(o.clone())),
            "CncelRct" => return Some(Done::Back),
            "UIVolDnR" => (&mut o.ui_volume, false),
            "UIVolUpR" => (&mut o.ui_volume, true),
            "MuVolDnR" => (&mut o.music_volume, false),
            "MuVolUpR" => (&mut o.music_volume, true),
            "SpVolDnR" => (&mut o.combat_volume, false),
            "SpVolUpR" => (&mut o.combat_volume, true),
            _ => return None,
        };
        *volume = if up {
            (*volume + 1).min(VOLUME_STEPS)
        } else {
            volume.saturating_sub(1)
        };
        None
    }

    pub fn content(&self) -> ScreenContent {
        let o = &self.edit;
        let mut view = View::default();
        for (rect, step) in [
            ("UsrVolmR", o.ui_volume),
            ("MusVoluR", o.music_volume),
            ("SpcVolmR", o.combat_volume),
        ] {
            view.pictures
                .insert(rect.into(), format!("pic_vol{:02}", step.min(VOLUME_STEPS)));
        }
        for (group, on) in [
            ("SitrpOnR", o.sitrep_every_turn),
            ("CinemOnR", o.cinematics),
            ("DipAnOnR", o.diplomacy_animations),
            ("MastNOnR", o.masters_notes),
            ("CtrlShlR", o.control_shelf_up),
            (DAMAGE_GROUP, o.damage_text),
        ] {
            // Buttons count in name order: RBtnR001 (off) is 0.
            view.radio.insert(group.into(), usize::from(on));
        }
        for b in UNUSED_BOXES {
            view.texts.insert((*b).into(), "-".into());
            let name = b.split('@').next().unwrap_or(b);
            view.dark.push(name.into());
        }
        // The two panels' titles go in the white bars at their tops: their
        // own flags and offsets put them there.
        for panel in ["GenOptsR", "SpcOptsR"] {
            view.dark.push(panel.into());
        }
        ScreenContent {
            view,
            tables: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_back_and_bad_lines_keep_defaults() {
        let o = Options {
            music_volume: 2,
            cinematics: false,
            damage_text: false,
            ..Options::default()
        };
        assert_eq!(Options::parse(&o.text()), o);
        let odd = "MusicVolume=400\nshowCinematics=x\n# note\nnoSound=1\nUISoundEffects = 63\n";
        let read = Options::parse(odd);
        assert_eq!(read.music_volume, VOLUME_STEPS);
        assert!(read.cinematics);
        assert_eq!(read.ui_volume, 7);
        // A fresh file from the original reads as its defaults, and what
        // the port writes reads back in the original as the same bars.
        let original = "MusicVolume=50\nSpaceCombatSoundEffectsVolume=100\nUISoundEffects=75\ncheckSitrepEveryTurn=1\n";
        assert_eq!(Options::parse(original), Options::default());
        let written = Options::default().text();
        assert!(written.contains("MusicVolume=45\n") && written.contains("UISoundEffects=72\n"));
        assert!(written.contains("SpaceCombatSoundEffectsVolume=99\n"));
        assert_eq!(gain(0), 0.0);
        assert_eq!(gain(VOLUME_STEPS), 1.0);
        assert_eq!(gain(200), 1.0);
    }

    #[test]
    fn settings_files_are_written_and_missing_ones_are_the_defaults() {
        let d = std::env::temp_dir().join(format!("moo3-options-{}", std::process::id()));
        let p = d.join("sub").join("Settings.ini");
        assert_eq!(Options::load(&p), Options::default());
        let o = Options {
            sitrep_every_turn: false,
            ..Options::default()
        };
        o.save(&p).unwrap();
        assert_eq!(Options::load(&p), o);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_screen_changes_a_copy_until_confirmed() {
        let now = Options::default();
        let mut s = Screen::new(&now);
        for _ in 0..20 {
            s.click("MuVolUpR");
        }
        assert_eq!(s.edit.music_volume, VOLUME_STEPS);
        s.click("UIVolDnR");
        assert_eq!(s.edit.ui_volume, now.ui_volume - 1);
        s.radio("CinemOnR", "RBtnR001");
        s.radio(&group_key("SitrpOnR", [600.0, 300.0]), "RBtnR001");
        s.radio(&group_key("SitrpOnR", [240.0, 300.0]), "RBtnR002");
        assert!(!s.edit.cinematics && !s.edit.damage_text && s.edit.sitrep_every_turn);
        let c = s.content();
        assert_eq!(
            c.view.pictures.get("MusVoluR").map(String::as_str),
            Some("pic_vol11")
        );
        assert_eq!(c.view.radio.get("CinemOnR"), Some(&0));
        assert_eq!(c.view.radio.get(DAMAGE_GROUP), Some(&0));
        assert_eq!(c.view.radio.get("SitrpOnR"), Some(&1));
        assert_eq!(s.click("CncelRct"), Some(Done::Back));
        assert_eq!(s.click("CnfrmRct"), Some(Done::Confirm(s.edit.clone())));
        assert_eq!(s.click("Title"), None);
    }
}
