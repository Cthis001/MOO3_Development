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
use moo3_sim::Edition;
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
    /// Diplomacy animations (the ambassadors talk, [`crate::clips`]), the
    /// Master's notes, space combat's control shelf and damage text.
    pub diplomacy_animations: bool,
    pub masters_notes: bool,
    pub control_shelf_up: bool,
    pub damage_text: bool,
    /// The six list boxes, each an item of its list in [`LISTS`]. The
    /// space combat detail is kept and shown, not yet acted on.
    pub lists: [u8; 6],
    /// The combat scheduler's time in seconds, -1 for none.
    pub scheduler: i32,
    /// The alarm clock's time: hour 1 to 12, minute 0 to 59, and
    /// [`ALARM_AM`], [`ALARM_PM`] or [`ALARM_OFF`].
    pub alarm_hour: u8,
    pub alarm_minute: u8,
    pub alarm_am_pm: u8,
    /// How fast the map scrolls at the window's edge (`MapScrollingSpeed`),
    /// and whether it does not (`galaxyPushScrollingDisabled`). No screen
    /// sets them, in the original either.
    pub map_scroll_speed: u32,
    pub edge_scroll_off: bool,
    /// How far a notch of the wheel goes (`MouseWheelSensitivity`): so many
    /// times as far as a click on a scroll bar's arrow (`0x706c10`), and the
    /// map's zoom with it. No screen sets it. The original's readme says 1
    /// to 10; it takes any byte (`0x6ed920`).
    pub wheel: u8,
    /// The race the person last played, numbered as the main menu's
    /// pictures are ([`crate::menu::RACES`]); -1 for none, as in a fresh
    /// `Moo3Prefs.ini` (`lastRacePlayed`, read by `0x41dc40` with -1 for
    /// a missing line, kept at `0x97a094`).
    pub last_race_played: i32,
    /// The address last typed on MULTI-PLAYER SETUP, its four boxes
    /// joined by dots (`lastIPAddress`; `...` when they were empty).
    pub last_ip_address: String,
    /// The relay that room codes go through (`relayAddress`, plan 9.66; not
    /// in the original): a name or an address, with a port when it is not
    /// the usual one. Empty until the player gives one.
    pub relay: String,
    /// The player's name in network games (`networkName`; not in the
    /// original's file). Empty until one is used.
    pub network_name: String,
    /// The version new games are played by, picked on the main menu
    /// (`gameVersion`, plan 10.0; not in the original's file).
    pub edition: Edition,
}

/// The alarm's AM, PM and Off buttons (`alarmTimeAmPm`).
pub const ALARM_AM: u8 = 0;
pub const ALARM_PM: u8 = 1;
pub const ALARM_OFF: u8 = 2;
/// The longest scheduler time the arrows reach, in minutes
/// (`0x8fa120`).
pub const SCHEDULER_MOST: i32 = 10;

/// The screen's list boxes, in the order of the original's table at
/// `0x8f9f70`: each box's rect, its arrows, the string list it shows
/// (`wsOptions.txt`), the `Moo3Prefs.ini` key that keeps it, how many of
/// the key's units an item is and the original's default. Despite its
/// name, `remindEveryXMinutes` keeps the item, not minutes (`0x41e6d0`
/// writes the prefs field at `+0x5c`, the screen's item `0x97a084`).
pub const LISTS: [(&str, &str, &str, &str, &str, u32, u8); 6] = [
    (
        "RemndTmR@239,45",
        "RemndDnR",
        "RemndUpR",
        "OPTRM",
        "remindEveryXMinutes",
        1,
        0,
    ),
    (
        "HelpSpdR",
        "HlpSpDnR",
        "HlpSpUpR",
        "OPTSP",
        "helpTextDelay",
        1,
        0,
    ),
    (
        "UIAniSpR",
        "UIASpDnR",
        "UIASpUpR",
        "OPTSP",
        "globalAnimSpeed",
        1,
        1,
    ),
    ("CursTypR", "CurTpDnR", "CurTpUpR", "OPTCR", "cursor", 1, 1),
    (
        "GfxDetlR",
        "GfxDtDnR",
        "GfxDtUpR",
        "OPTDT",
        "GraphicLevelDetail",
        1,
        2,
    ),
    (
        "SpcDetlR",
        "SpcDtDnR",
        "SpcDtUpR",
        "OPTDT",
        "spaceCombatGraphicDetail",
        1,
        2,
    ),
];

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
            lists: LISTS.map(|l| l.6),
            scheduler: -1,
            alarm_hour: 12,
            alarm_minute: 0,
            // A fresh `Moo3Prefs.ini` has `alarmTimeAmPm=2`: no alarm.
            alarm_am_pm: ALARM_OFF,
            map_scroll_speed: 50,
            edge_scroll_off: false,
            wheel: 4,
            last_race_played: -1,
            last_ip_address: "...".to_owned(),
            relay: String::new(),
            network_name: String::new(),
            edition: Edition::default(),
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
const SCHEDULER: &str = "MaxTimeAllowedForTheCombatSchedulerInSeconds";
const ALARM_HOUR: &str = "alarmTimeHour";
const ALARM_MINUTE: &str = "alarmTimeMinute";
const ALARM_AM_PM: &str = "alarmTimeAmPm";
const SCROLL_SPEED: &str = "MapScrollingSpeed";
const SCROLL_OFF: &str = "galaxyPushScrollingDisabled";
const WHEEL: &str = "MouseWheelSensitivity";
const LAST_RACE: &str = "lastRacePlayed";
const LAST_IP: &str = "lastIPAddress";
const RELAY: &str = "relayAddress";
const NETWORK_NAME: &str = "networkName";
const EDITION: &str = "gameVersion";

impl Options {
    /// Reads settings text; what is missing or does not read keeps its
    /// default.
    pub fn parse(text: &str) -> Options {
        let mut o = Options::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() == SCHEDULER {
                if let Ok(n) = value.trim().parse::<i32>() {
                    o.scheduler = n;
                }
                continue;
            }
            if key.trim() == LAST_IP {
                o.last_ip_address = value.trim().to_owned();
                continue;
            }
            if key.trim() == NETWORK_NAME {
                o.network_name = value.trim().to_owned();
                continue;
            }
            if key.trim() == EDITION {
                o.edition = Edition::from_key(value).unwrap_or_default();
                continue;
            }
            if key.trim() == RELAY {
                o.relay = value.trim().to_owned();
                continue;
            }
            if key.trim() == LAST_RACE {
                if let Ok(n) = value.trim().parse::<i32>() {
                    o.last_race_played = n;
                }
                continue;
            }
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
                SCROLL_SPEED => o.map_scroll_speed = n,
                SCROLL_OFF => o.edge_scroll_off = on,
                WHEEL => o.wheel = n as u8,
                ALARM_HOUR => o.alarm_hour = u8::try_from(n).unwrap_or(12),
                ALARM_MINUTE => o.alarm_minute = u8::try_from(n).unwrap_or(0),
                ALARM_AM_PM => o.alarm_am_pm = u8::try_from(n).unwrap_or(ALARM_OFF).min(ALARM_OFF),
                k => {
                    if let Some(i) = LISTS.iter().position(|l| l.4 == k) {
                        // Earlier ports wrote the reminder as 30 or 60.
                        let n = if i == 0 && n >= 30 { n / 30 } else { n };
                        o.lists[i] = u8::try_from(n / LISTS[i].5).unwrap_or(u8::MAX);
                    }
                }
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
            (SCROLL_SPEED, self.map_scroll_speed),
            (SCROLL_OFF, b(self.edge_scroll_off)),
            (WHEEL, u32::from(self.wheel)),
            (ALARM_HOUR, u32::from(self.alarm_hour)),
            (ALARM_MINUTE, u32::from(self.alarm_minute)),
            (ALARM_AM_PM, u32::from(self.alarm_am_pm)),
        ]
        .iter()
        .map(|(k, v)| format!("{k}={v}\n"))
        .chain(
            LISTS
                .iter()
                .zip(self.lists)
                .map(|(l, i)| format!("{}={}\n", l.4, u32::from(i) * l.5)),
        )
        .chain(std::iter::once(format!("{SCHEDULER}={}\n", self.scheduler)))
        .chain(std::iter::once(format!(
            "{LAST_RACE}={}\n",
            self.last_race_played
        )))
        .chain(std::iter::once(format!(
            "{LAST_IP}={}\n",
            self.last_ip_address
        )))
        .chain(std::iter::once(format!("{RELAY}={}\n", self.relay)))
        .chain(std::iter::once(format!(
            "{NETWORK_NAME}={}\n",
            self.network_name
        )))
        .chain(std::iter::once(format!(
            "{EDITION}={}\n",
            self.edition.key()
        )))
        .collect()
    }

    /// Minutes between play time reminders, 0 for none: the original
    /// turns the list's item into 0, 30 or 60 (`0x41efd0`).
    pub fn remind_minutes(&self) -> u32 {
        match self.lists[0] {
            0 => 0,
            1 => 30,
            _ => 60,
        }
    }

    /// The hour of the day (0 to 23) the alarm rings at, if it is set.
    /// The original compares the hour with AM/PM times 12 plus the hour
    /// shown (`0x461c50`), so 12 AM rings at noon and 12 PM never. In 1.3 12
    /// AM is midnight and 12 PM noon.
    pub fn alarm_day_hour(&self, edition: Edition) -> Option<u32> {
        let shown = u32::from(self.alarm_hour);
        let hour = match edition {
            Edition::Original => shown,
            Edition::V1_3 => shown % 12,
        };
        (self.alarm_am_pm < ALARM_OFF).then(|| u32::from(self.alarm_am_pm) * 12 + hour)
    }

    /// The settings in `path`, or the defaults when there are none.
    pub fn load(path: &Path) -> Options {
        std::fs::read_to_string(path)
            .map(|t| Options::parse(&t))
            .unwrap_or_default()
    }

    /// [`Options::save`] for what the player chose on GAME OPTIONS or a
    /// Master's note: what other screens keep in the file as they are used
    /// (the last race, address, relay and network name) stays as it is there.
    pub fn save_choices(&self, path: &Path) -> Result<(), String> {
        let kept = Options::load(path);
        Options {
            last_race_played: kept.last_race_played,
            last_ip_address: kept.last_ip_address,
            relay: kept.relay,
            network_name: kept.network_name,
            ..self.clone()
        }
        .save(path)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(path, self.text()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Whether the alarm rings now: the time of day is `hour` (0 to 23) and
/// `minute`, `day` the day of the year, and `rung` the day it last rang
/// (`0x461c50`: once a day, at the minute set).
pub fn alarm_due(
    o: &Options,
    edition: Edition,
    hour: u32,
    minute: u32,
    day: i32,
    rung: Option<i32>,
) -> bool {
    o.alarm_day_hour(edition) == Some(hour)
        && u32::from(o.alarm_minute) == minute
        && rung != Some(day)
}

/// Whether the play time reminder is due `elapsed` seconds after the
/// last (or the game's start): the original rounds the time to whole
/// minutes (`0x461c50`).
pub fn reminder_due(o: &Options, elapsed: u64) -> bool {
    let minutes = u64::from(o.remind_minutes());
    minutes > 0 && (elapsed + 30) / 60 >= minutes
}

/// The alarm's words (`ALARMACT`), with the time of day written as the
/// original writes it: `%d:%02d %s`, hours past 12 less 12 (`0x4cfd70`). The
/// hour after midnight is 0 there and 12 in 1.3.
pub fn alarm_words(template: &str, edition: Edition, hour: u32, minute: u32) -> String {
    let half = if hour < 12 { "AM" } else { "PM" };
    let shown = match hour {
        0 if !edition.is_original() => 12,
        h if h > 12 => h - 12,
        h => h,
    };
    template.replace("%currentTime%", &format!("{shown}:{minute:02} {half}"))
}

/// The reminder's words (`REMNDACT`) for its minutes (`0x4cfef0`).
pub fn reminder_words(template: &str, minutes: u32) -> String {
    template.replace("%reminderInterval%", &minutes.to_string())
}

/// The box the alarm and the reminder show (`AlarmClock_Reminder`): the
/// words go in `ALARM_TEXT`, and `ALARM_OK` closes it.
pub const ALARM_LAYOUT: &str = "AlarmClock_Reminder";
pub const ALARM_TEXT: &str = "AlarmRct";
pub const ALARM_OK: &str = "CnfrmRct";

/// The screen's radio groups, by name, and what each sets. The damage
/// text group shares the sitrep group's name, so it goes by its place.
pub const GROUPS: &[&str] = &[
    "SitrpOnR",
    "CinemOnR",
    "DipAnOnR",
    "MastNOnR",
    "CtrlShlR",
    DAMAGE_GROUP,
    ALARM_GROUP,
];
pub const DAMAGE_GROUP: &str = "SitrpOnR@85.5,287";
/// The alarm's AM, PM and Off buttons.
pub const ALARM_GROUP: &str = "AlrmSetR";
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

/// The back button.
const BACK: &str = "CncelRct";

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
    /// Each list box's items ([`LISTS`]), from the game's strings.
    pub names: Vec<Vec<String>>,
    /// The scheduler's time as its box shows it: minutes, -1 for none.
    pub scheduler_minutes: i32,
    /// `OPTSCHTF`, how the scheduler's minutes are written.
    pub minutes_text: String,
    /// `CMNNONE2`, the scheduler with no time limit.
    pub none_text: String,
    /// The back button's words: BACK TO MAIN MENU from the main menu,
    /// `OPTCNCL2` (BACK TO GAME) from a game (plan 7.14, D2).
    pub back_text: Option<String>,
}

impl Screen {
    pub fn new(now: &Options) -> Screen {
        Screen {
            edit: now.clone(),
            names: Vec::new(),
            scheduler_minutes: if now.scheduler < 0 {
                -1
            } else {
                now.scheduler / 60
            },
            minutes_text: "%minutes% min".into(),
            none_text: "None".into(),
            back_text: None,
        }
    }

    /// The screen as the game menu opens it, its back button BACK TO GAME.
    pub fn in_game(mut self, strings: Option<&moo3_data::Strings>) -> Screen {
        let words = strings
            .and_then(|s| s.get("OPTCNCL2"))
            .unwrap_or("BACK TO GAME");
        self.back_text = Some(words.trim().to_owned());
        self
    }

    /// The list boxes' items from the game's strings.
    pub fn with_names(mut self, strings: Option<&moo3_data::Strings>) -> Screen {
        self.names = LISTS
            .iter()
            .map(|l| {
                strings
                    .and_then(|s| s.list(l.3))
                    .map(<[String]>::to_vec)
                    .unwrap_or_default()
            })
            .collect();
        if let Some(s) = strings {
            if let Some(t) = s.get("OPTSCHTF") {
                self.minutes_text = t.to_owned();
            }
            if let Some(t) = s.get("CMNNONE2") {
                self.none_text = t.to_owned();
            }
        }
        self
    }

    /// The scheduler's box after one press of an arrow (`0x4553e0`):
    /// up from none is 1 minute, otherwise a minute a press up to
    /// [`SCHEDULER_MOST`]; down from 1 minute is none.
    fn step_scheduler(&mut self, step: i32) {
        let m = &mut self.scheduler_minutes;
        *m = if step > 0 && *m == -1 {
            1
        } else if *m + step < 1 {
            -1
        } else {
            (*m + step).min(SCHEDULER_MOST)
        };
        self.edit.scheduler = if *m < 0 { -1 } else { *m * 60 };
    }

    /// The alarm's hour or minute after one press of a spinner
    /// (`0x4559f0`): each wraps round, the hour 1 to 12, the minute 0 to
    /// 59.
    fn step_alarm(&mut self, minute: bool, step: i8) {
        let (value, low, high) = if minute {
            (&mut self.edit.alarm_minute, 0, 59)
        } else {
            (&mut self.edit.alarm_hour, 1, 12)
        };
        let next = *value as i8 + step;
        *value = if next > high {
            low as u8
        } else if next < low {
            high as u8
        } else {
            next as u8
        };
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
    /// `RBtnR001` (Off, or Lowered) of `group` (a [`group_key`]); the
    /// alarm's group has `RBtnR001` AM, `RBtnR002` PM and `RBtnR003` Off.
    pub fn radio(&mut self, group: &str, button: &str) {
        if group == ALARM_GROUP {
            self.edit.alarm_am_pm = match button {
                "RBtnR001" => ALARM_AM,
                "RBtnR002" => ALARM_PM,
                "RBtnR003" => ALARM_OFF,
                _ => return,
            };
            return;
        }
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
        // A list box's arrows step through its items and stop at either
        // end (`0x4556d8`).
        for (i, l) in LISTS.iter().enumerate() {
            let step: i32 = if name == l.1 {
                -1
            } else if name == l.2 {
                1
            } else {
                continue;
            };
            let count = self.names.get(i).map_or(0, Vec::len);
            let last = i32::try_from(count).unwrap_or(1).max(1) - 1;
            let now = i32::from(self.edit.lists[i]).min(last);
            self.edit.lists[i] = u8::try_from((now + step).clamp(0, last)).unwrap_or(0);
            return None;
        }
        match name {
            "SchTmDnR" => self.step_scheduler(-1),
            "SchTmUpR" => self.step_scheduler(1),
            "AlrmHUpR" => self.step_alarm(false, 1),
            "AlrmHDnR" => self.step_alarm(false, -1),
            "AlrmMUpR" => self.step_alarm(true, 1),
            "AlrmMDnR" => self.step_alarm(true, -1),
            _ => return self.volume_or_done(name),
        }
        None
    }

    fn volume_or_done(&mut self, name: &str) -> Option<Done> {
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
        if let Some(words) = &self.back_text {
            view.texts.insert(BACK.into(), words.clone());
        }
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
        // The alarm's buttons count AM, PM, Off.
        view.radio.insert(
            ALARM_GROUP.into(),
            usize::from(o.alarm_am_pm.min(ALARM_OFF)),
        );
        for (i, l) in LISTS.iter().enumerate() {
            let shown = self
                .names
                .get(i)
                .and_then(|n| n.get(usize::from(o.lists[i])))
                .cloned()
                .unwrap_or_else(|| "-".into());
            view.texts.insert(l.0.into(), shown);
            view.dark.push(l.0.split('@').next().unwrap_or(l.0).into());
        }
        // The scheduler shows "None" when it has no time limit, else its
        // minutes (`OPTSCHTF`).
        let scheduler = if self.scheduler_minutes < 0 {
            self.none_text.clone()
        } else {
            self.minutes_text
                .replace("%minutes%", &self.scheduler_minutes.to_string())
        };
        view.texts.insert("SchdTimR".into(), scheduler);
        view.texts.insert(
            "RemndTmR@213,72".into(),
            format!("{}:{:02}", o.alarm_hour, o.alarm_minute),
        );
        view.dark.push("SchdTimR".into());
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
        assert_eq!(Options::parse("MouseWheelSensitivity=9\n").wheel, 9);
        let written = Options::default().text();
        assert!(written.contains("MouseWheelSensitivity=4\n"));
        assert!(written.contains("MusicVolume=45\n") && written.contains("UISoundEffects=72\n"));
        assert!(written.contains("SpaceCombatSoundEffectsVolume=99\n"));
        assert_eq!(gain(0), 0.0);
        assert_eq!(gain(VOLUME_STEPS), 1.0);
        assert_eq!(gain(200), 1.0);
        // The last race played: -1 when the line is missing, and the
        // original's own number read as it is.
        assert_eq!(Options::default().last_race_played, -1);
        // The version for new games is the original unless 1.3 was picked.
        assert_eq!(Options::default().edition, Edition::Original);
        let newer = Options {
            edition: Edition::V1_3,
            ..Options::default()
        };
        assert!(newer.text().contains("gameVersion=1.3\n"));
        assert_eq!(Options::parse(&newer.text()), newer);
        assert_eq!(Options::parse("gameVersion=9").edition, Edition::Original);
        assert_eq!(Options::parse("lastRacePlayed=4\n").last_race_played, 4);
        assert_eq!(Options::default().last_ip_address, "...");
        let read = Options::parse("lastIPAddress=192.168.86.71\n");
        assert_eq!(read.last_ip_address, "192.168.86.71");
        assert_eq!(Options::parse(&read.text()), read);
        let o = Options {
            last_race_played: 12,
            ..Options::default()
        };
        assert_eq!(Options::parse(&o.text()), o);
    }

    #[test]
    fn settings_files_are_written_and_missing_ones_are_the_defaults() {
        let d = std::env::temp_dir().join(format!("moo3-options-{}", std::process::id()));
        let p = d.join("sub").join("Settings.ini");
        assert_eq!(Options::load(&p), Options::default());
        // The Master's Notes are on until turned off, as in the original's
        // fresh `Moo3Prefs.ini` (`showMastersNotes=1`).
        assert!(Options::load(&p).masters_notes);
        let o = Options {
            sitrep_every_turn: false,
            ..Options::default()
        };
        o.save(&p).unwrap();
        assert_eq!(Options::load(&p), o);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The player's settings are read as the program starts; the address and
    /// the name typed on MULTI-PLAYER SETUP since are not lost with a change.
    #[test]
    fn a_changed_setting_keeps_the_name_and_address_in_the_file() {
        let d = std::env::temp_dir().join(format!("moo3-options-kept-{}", std::process::id()));
        let p = d.join("Settings.ini");
        let typed = Options {
            network_name: "Bo".into(),
            last_ip_address: "192.168.1.20".into(),
            relay: "relay.test".into(),
            last_race_played: 4,
            ..Options::default()
        };
        typed.save(&p).unwrap();
        let changed = Options {
            masters_notes: false,
            ..Options::default()
        };
        changed.save_choices(&p).unwrap();
        let want = Options {
            masters_notes: false,
            ..typed
        };
        assert_eq!(Options::load(&p), want);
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
        // From a game the button says so.
        assert_eq!(s.content().view.texts.get("CncelRct"), None);
        let game = s.clone().in_game(None);
        assert_eq!(
            game.content()
                .view
                .texts
                .get("CncelRct")
                .map(String::as_str),
            Some("BACK TO GAME")
        );
        assert_eq!(s.click("CnfrmRct"), Some(Done::Confirm(s.edit.clone())));
        assert_eq!(s.click("Title"), None);
    }

    #[test]
    fn list_boxes_show_their_items_and_stop_at_the_ends() {
        let mut s = Screen::new(&Options::default());
        s.names = LISTS
            .iter()
            .map(|l| (0..3).map(|i| format!("{} {i}", l.3)).collect())
            .collect();
        let c = s.content();
        assert_eq!(
            c.view.texts.get("HelpSpdR").map(String::as_str),
            Some("OPTSP 0")
        );
        assert_eq!(
            c.view.texts.get("GfxDetlR").map(String::as_str),
            Some("OPTDT 2")
        );
        assert_eq!(
            c.view.texts.get("SchdTimR").map(String::as_str),
            Some("None")
        );
        assert_eq!(
            c.view.texts.get("RemndTmR@213,72").map(String::as_str),
            Some("12:00")
        );
        s.click("HlpSpDnR");
        assert_eq!(s.edit.lists[1], 0);
        for _ in 0..5 {
            s.click("RemndUpR");
        }
        assert_eq!(s.edit.lists[0], 2);
        // Every box is kept as the item's number, the reminder too.
        let text = s.edit.text();
        assert!(text.contains("remindEveryXMinutes=2\n"));
        assert!(text.contains("GraphicLevelDetail=2\n"));
        assert!(text.contains("MaxTimeAllowedForTheCombatSchedulerInSeconds=-1\n"));
        assert_eq!(Options::parse(&text), s.edit);
        // A fresh `Moo3Prefs.ini`'s values read as the defaults.
        let fresh = "GraphicLevelDetail=2\ncursor=1\nglobalAnimSpeed=1\nhelpTextDelay=0\nremindEveryXMinutes=0\nspaceCombatGraphicDetail=2\nalarmTimeHour=12\nMaxTimeAllowedForTheCombatSchedulerInSeconds=-1\n";
        assert_eq!(Options::parse(fresh), Options::default());
    }

    #[test]
    fn the_scheduler_steps_as_the_original() {
        let mut s = Screen::new(&Options::default());
        assert_eq!(s.content().view.texts["SchdTimR"], "None");
        // Down from none stays none; up from none is a minute.
        s.click("SchTmDnR");
        assert_eq!(s.edit.scheduler, -1);
        s.click("SchTmUpR");
        assert_eq!(s.edit.scheduler, 60);
        assert_eq!(s.content().view.texts["SchdTimR"], "1 min");
        for _ in 0..20 {
            s.click("SchTmUpR");
        }
        assert_eq!(s.edit.scheduler, SCHEDULER_MOST * 60);
        assert_eq!(s.content().view.texts["SchdTimR"], "10 min");
        for _ in 0..9 {
            s.click("SchTmDnR");
        }
        assert_eq!(s.edit.scheduler, 60);
        s.click("SchTmDnR");
        assert_eq!(s.edit.scheduler, -1);
        // Kept in seconds and read back as minutes.
        s.click("SchTmUpR");
        s.click("SchTmUpR");
        let text = s.edit.text();
        assert!(text.contains("MaxTimeAllowedForTheCombatSchedulerInSeconds=120\n"));
        let again = Screen::new(&Options::parse(&text));
        assert_eq!(again.scheduler_minutes, 2);
        assert_eq!(again.content().view.texts["SchdTimR"], "2 min");
    }

    #[test]
    fn the_alarm_is_set_and_rings_as_the_original() {
        let mut s = Screen::new(&Options::default());
        assert_eq!(s.content().view.radio.get(ALARM_GROUP), Some(&2));
        // The hour wraps 12 to 1 and 1 to 12; the minute 59 to 0.
        s.click("AlrmHUpR");
        assert_eq!(s.edit.alarm_hour, 1);
        s.click("AlrmHDnR");
        s.click("AlrmHDnR");
        assert_eq!(s.edit.alarm_hour, 11);
        s.click("AlrmMDnR");
        assert_eq!(s.edit.alarm_minute, 59);
        s.click("AlrmMUpR");
        s.click("AlrmMUpR");
        assert_eq!(s.edit.alarm_minute, 1);
        assert_eq!(
            s.content()
                .view
                .texts
                .get("RemndTmR@213,72")
                .map(String::as_str),
            Some("11:01")
        );
        s.radio(ALARM_GROUP, "RBtnR002");
        assert_eq!(s.edit.alarm_am_pm, ALARM_PM);
        assert_eq!(s.content().view.radio.get(ALARM_GROUP), Some(&1));
        let o = s.edit.clone();
        assert!(o.text().contains("alarmTimeAmPm=1\n"));
        assert_eq!(Options::parse(&o.text()), o);
        // 11:01 PM rings at 23:01, once a day.
        let (was, now) = (Edition::Original, Edition::V1_3);
        assert!(alarm_due(&o, was, 23, 1, 40, None));
        assert!(!alarm_due(&o, was, 23, 1, 40, Some(40)));
        assert!(alarm_due(&o, was, 23, 1, 41, Some(40)));
        assert!(!alarm_due(&o, was, 11, 1, 40, None));
        assert!(!alarm_due(&o, was, 23, 2, 40, None));
        // Off never rings; 12 AM rings at noon and 12 PM never, as in the
        // original.
        let off = Options {
            alarm_am_pm: ALARM_OFF,
            ..o.clone()
        };
        assert!(!alarm_due(&off, was, 23, 1, 40, None));
        let noon = Options {
            alarm_hour: 12,
            alarm_minute: 0,
            alarm_am_pm: ALARM_AM,
            ..o.clone()
        };
        assert!(alarm_due(&noon, was, 12, 0, 1, None));
        assert!(!alarm_due(&noon, was, 0, 0, 1, None));
        let pm12 = Options {
            alarm_am_pm: ALARM_PM,
            ..noon.clone()
        };
        assert!((0..24).all(|h| !alarm_due(&pm12, was, h, 0, 1, None)));
        let t = "it is now %currentTime%.";
        assert_eq!(alarm_words(t, was, 23, 1), "it is now 11:01 PM.");
        assert_eq!(alarm_words(t, was, 9, 30), "it is now 9:30 AM.");
        assert_eq!(alarm_words(t, was, 12, 0), "it is now 12:00 PM.");
        assert_eq!(alarm_words(t, was, 0, 5), "it is now 0:05 AM.");
        // In 1.3 12 AM is midnight, 12 PM noon, and the rest as it was.
        let rings = |o: &Options| -> Vec<u32> {
            let at = |h: &u32| alarm_due(o, now, *h, u32::from(o.alarm_minute), 1, None);
            (0..24).filter(at).collect()
        };
        assert_eq!((rings(&noon), rings(&pm12)), (vec![0], vec![12]));
        assert_eq!((rings(&o), rings(&off)), (vec![23], vec![]));
        for (hour, shown) in [
            (0, "12:05 AM"),
            (9, "9:05 AM"),
            (12, "12:05 PM"),
            (23, "11:05 PM"),
        ] {
            assert_eq!(alarm_words(t, now, hour, 5), format!("it is now {shown}."));
        }
    }

    #[test]
    fn the_play_time_reminder_comes_every_interval() {
        let mut s = Screen::new(&Options::default());
        s.names = LISTS
            .iter()
            .map(|_| (0..3).map(|i| i.to_string()).collect())
            .collect();
        assert_eq!(s.edit.remind_minutes(), 0);
        assert!(!reminder_due(&s.edit, 100_000));
        s.click("RemndUpR");
        assert_eq!(s.edit.remind_minutes(), 30);
        // Whole minutes, rounded.
        assert!(!reminder_due(&s.edit, 29 * 60 + 29));
        assert!(reminder_due(&s.edit, 29 * 60 + 30));
        s.click("RemndUpR");
        assert_eq!(s.edit.remind_minutes(), 60);
        // The original's file keeps the item; the port's older files the
        // minutes.
        assert_eq!(
            Options::parse("remindEveryXMinutes=1\n").remind_minutes(),
            30
        );
        assert_eq!(
            Options::parse("remindEveryXMinutes=60\n").remind_minutes(),
            60
        );
        assert!(!reminder_due(&s.edit, 45 * 60));
        assert_eq!(
            reminder_words("your friendly %reminderInterval% minute reminder", 60),
            "your friendly 60 minute reminder"
        );
    }
}
