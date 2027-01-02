//! The star system screen (plan 7.12, QA v11): what a double click on a
//! star opens over the map (`0x4897b0` zooms in and makes the system view,
//! `tSysViewSurveyMode`, `0x4919f0`). The view draws the star, an orbit
//! ring for each planet and the planets on them with their names
//! (`0x492190`), and lays `SystemLevel_Main_Panel` along the bottom with
//! its SURVEY and FORCES tabs (`0x58bcd0`).
//!
//! SURVEY (`0x588f20`) shows the picked planet in
//! `SystemSurvey_PlanetInfo_Panel` (the player's planets and no one's) or
//! `SystemSurvey_PlanetInfoOther_Panel` (another empire's), filled by
//! `0x48ea50`, and the economics of the player's own planet in
//! `SystemSurvey_PlanetEcon_Panel` (`0x58bee0`). FORCES (`0x58b6e0`) lays
//! `SystemForces_TaskForces_Panel` on the right with MY FORCES
//! (`0x58b060`) or OTHER FORCES (`0x58b430`) inside it, each a list of
//! task forces and system ships (`0x58a290`), and the planet's forces in
//! `SystemForces_PlanetInfo_Panel` (`0x48f800`).
//!
//! Everything here reads the game's state; `main.rs` draws it.

use crate::main_screen::{planet_name, Names, ScreenContent};
use crate::scroll_bar::{Bar, Fit};
use crate::setup::TextField;
use moo3_core::{EmpireId, ShipId, StarId, TaskForceId};
use moo3_sim::targets::List;
use moo3_sim::{Command, GameState};

/// The map's rect (`StarDspR` of `MainUI_Screen`): the system screen's
/// panels are laid out from its corner, as the original attaches them to it.
pub const AREA_AT: [f32; 2] = [2.0, 22.0];
pub const AREA_SIZE: [f32; 2] = [796.0, 533.0];

/// Where the star sits: the map's top-left corner. The ring pictures
/// (`orbitring01` to `orbitring08`, `Graphics/UI/System`) are quarter
/// circles round that corner, the outermost as big as the map.
pub const STAR_AT: [f32; 2] = AREA_AT;

/// The tab bar and its tabs.
pub const MAIN_PANEL: &str = "SystemLevel_Main_Panel";
pub const SURVEY_TAB: &str = "SrveyMdR";
pub const FORCES_TAB: &str = "FrcesMdR";

/// SURVEY's panels.
pub const PLANET_INFO: &str = "SystemSurvey_PlanetInfo_Panel";
pub const PLANET_INFO_OTHER: &str = "SystemSurvey_PlanetInfoOther_Panel";
pub const SUN_INFO: &str = "SystemLevel_SunInfo_Panel";
pub const ECONOMICS: &str = "SystemSurvey_PlanetEcon_Panel";

/// FORCES' panels and buttons.
pub const TASK_FORCES: &str = "SystemForces_TaskForces_Panel";
pub const MY_FORCES: &str = "SystemForces_MyForces_Panel";
pub const OTHER_FORCES: &str = "SystemForces_EnemyForces_Panel";
pub const FORCES_PLANET: &str = "SystemForces_PlanetInfo_Panel";
pub const FORCE_TEMPLATE: &str = "SystemForces_TaskForce_Template";
/// The box MY FORCES and OTHER FORCES go in (`TFComndP`), and its tabs.
pub const FORCES_BOX: &str = "TFComndP";
pub const MY_TAB: &str = "2MyFrcsR";
pub const OTHER_TAB: &str = "2EnFrcsR";
pub const TO_CREATION: &str = "GoTFCreR";
pub const GROUND_TRANSPORT: &str = "GoGTrnsR";
pub const DISBAND: &str = "DsbndTFR";
pub const SEND_COLONY: &str = "CColonyR";
pub const SEND_OUTPOST: &str = "COutpstR";
pub const SET_MIGRATION: &str = "SetMigrR";
/// What the buttons that need a planet ask for when none is picked
/// (`0x58a7f0`), and its text.
pub const PROMPT: &str = "SystemForces_SelectionPrompt_Text";
pub const PROMPT_TEXT: &str = "TFrcMsgR";
/// The buttons that ask for a planet, with what they ask. SET MIGRATION's
/// question (`SYSSLCT3`) is never seen: it is grey while none is picked.
const NEED_PLANET: [(&str, &str, &str); 2] = [
    (SEND_COLONY, "SYSSLCT0", "SELECT A PLANET TO COLONIZE"),
    (
        SEND_OUTPOST,
        "SYSSLCT1",
        "SELECT A PLANET TO CREATE AN OUTPOST ON",
    ),
];
/// The list's box and the picked force's details.
pub const FORCE_LIST: &str = "TFrcsRct";
pub const FORCE_INFO: &str = "TFrcInfR";
/// An entry of the list is 79 by 79, two to a row (`0x58a290` adds a
/// row's height every second entry).
pub const FORCE_STEP: f32 = 79.0;
/// The forces list's scroll bar thumb.
pub const FORCE_THUMB: &str = "TFrcsShk";
pub const FORCE_ICON: &str = "TFrcIcnR";

/// What a greyed button's words look like (the original greys a disabled
/// `tCallBackButtonInt32`, `+0x8c`).
pub const GREYED: [u8; 3] = [110, 110, 110];

/// The pictures of a task force's formation and of a system ship, by
/// species group (`0x588e50`, `0x588ed0`, tables at `0x9124cc`): Humanoid,
/// Ethereal, Geodic, Cybernetic, Ithkul, Harvester, Insectoid, Sauri.
pub(crate) const SPECIES: [&str; 8] = ["Hum", "Eth", "Geo", "Cyb", "Ith", "Har", "Ins", "Sau"];
/// The system ships' picture of the Ithkul is spelt `IchSysShip`.
const SYSTEM_SHIP: [&str; 8] = [
    "HumSysShip",
    "EthSysShip",
    "GeoSysShip",
    "CybSysShip",
    "IchSysShip",
    "HarSysShip",
    "InsSysShip",
    "SauSysShip",
];
/// A mission's icon (`0x4d6590`, table at `0x905e00`); system ships have
/// `icon_tf_SysShips`.
pub const MISSION_ICONS: [&str; 8] = [
    "icon_tf_LngRngAtk",
    "icon_tf_ShtRngAtk",
    "icon_tf_IndrctFire",
    "icon_tf_Carrier",
    "icon_tf_Recon",
    "icon_tf_Transport",
    "icon_tf_Colony",
    "icon_tf_Outpost",
];
pub const SYSTEM_SHIP_ICON: &str = "icon_tf_SysShips";

/// One of the forces a FORCES list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Force {
    TaskForce(TaskForceId),
    /// A ship in no task force: the original's system ships.
    Ship(ShipId),
}

/// The system screen's state: the star, the picked planet (by orbit; none
/// is the star itself), the tab, and FORCES' choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemView {
    pub star: usize,
    pub planet: Option<u8>,
    /// Whether that planet had been asked who lives there before SURVEY
    /// showed it. Only a game just loaded from one of the original's saves
    /// goes by it ([`GameState::survey_room`]).
    pub asked: bool,
    pub forces: bool,
    pub others: bool,
    pub picked: Option<Force>,
    /// Where its forces list's bar is.
    pub bar: Bar,
    /// The star's new name, while its RENAME box is open.
    pub rename: Option<TextField>,
    /// The FORCES button that waits for a planet to be picked
    /// (`0x9e361c`).
    pub asks: Option<&'static str>,
    /// SEND COLONY and SEND OUTPOST as the planet picked before left them:
    /// a click on the star does not set them anew (`0x490db0`).
    pub kept: Option<[(String, bool); 2]>,
    /// How far the player has dragged FORCES' panel and ECONOMICS, while
    /// each is open ([`crate::panel_drag`]).
    pub forces_by: crate::panel_drag::Moved,
    pub economics_by: crate::panel_drag::Moved,
}

impl SystemView {
    /// A press on MY FORCES' `button`: the order it gives. One that needs
    /// a planet waits for one when none is picked.
    pub fn press_force_button(
        &mut self,
        state: &GameState,
        viewer: Option<EmpireId>,
        names: &Names,
        queued: &[Command],
        button: &str,
    ) -> Option<Command> {
        let b = force_buttons(state, viewer, names, self, queued);
        let lit = |n: &str| {
            if n == SEND_COLONY {
                b.colony.1
            } else {
                b.outpost.1
            }
        };
        let needs = NEED_PLANET.iter().find(|n| n.0 == button);
        self.asks = needs
            .filter(|n| self.planet.is_none() && lit(n.0))
            .map(|n| n.0);
        button_order(state, viewer, names, self, queued, button)
    }

    /// Picks the planet a button waits for, which it then does. `None`
    /// when no button waits.
    pub fn answer(
        &mut self,
        state: &GameState,
        viewer: Option<EmpireId>,
        names: &Names,
        queued: &[Command],
        orbit: u8,
    ) -> Option<Option<Command>> {
        let button = self.asks.take()?;
        self.planet = Some(orbit);
        Some(button_order(state, viewer, names, self, queued, button))
    }

    /// Shows FORCES or SURVEY. FORCES is laid anew each time it opens
    /// (`0x58b6e0`, `0x58b060`): on MY FORCES, from the top, with none
    /// picked.
    pub fn show_forces(&mut self, on: bool) {
        if on && !self.forces {
            self.kept = None;
            (self.others, self.picked, self.bar) = (false, None, Bar::default());
        }
        self.forces = on;
        if on {
            self.economics_by = [0; 2];
        } else {
            self.asks = None;
            self.forces_by = [0; 2];
        }
    }

    /// A click on the star (`0x490db0`): no planet is picked, and FORCES'
    /// SEND COLONY and SEND OUTPOST stay as they are.
    pub fn pick_star(
        &mut self,
        state: &GameState,
        viewer: Option<EmpireId>,
        names: &Names,
        queued: &[Command],
    ) {
        if self.forces && self.planet.is_some() {
            let b = force_buttons(state, viewer, names, self, queued);
            self.kept = Some([b.colony, b.outpost]);
        }
        (self.planet, self.asks) = (None, None);
    }

    /// The words over the map while a button waits for a planet.
    pub fn prompt(&self, names: &Names) -> Option<String> {
        let button = self.asks.filter(|_| self.forces)?;
        let (_, key, plain) = NEED_PLANET.iter().find(|n| n.0 == button)?;
        Some(word(names, key, plain))
    }

    /// The screen as a double click opens it: on SURVEY (`0x58bcd0`), with
    /// the viewer's main planet in the system picked
    /// (`tSysViewSurveyMode_v12`, `0x491f80`: the empire's presence's
    /// `+0x1c`), or none. That is the first it gained there, until it loses
    /// it or finishes a system seat on another ([`collects`]).
    ///
    /// [`collects`]: moo3_sim::system::collects
    pub fn open(state: &GameState, star: usize, viewer: Option<EmpireId>) -> SystemView {
        let planet = viewer.and_then(|v| {
            let system = state.galaxy.systems.get(star)?.as_ref()?;
            let held = &state.empire(v)?.holdings;
            let at = moo3_sim::system::collects(system, v, star as u32, held)?;
            system.planets.get(at).map(|p| p.orbit)
        });
        SystemView {
            star,
            planet,
            asked: false,
            forces: false,
            others: false,
            picked: None,
            bar: Bar::default(),
            rename: None,
            asks: None,
            kept: None,
            forces_by: [0; 2],
            economics_by: [0; 2],
        }
    }
}

fn star_id(star: usize) -> StarId {
    StarId(u32::try_from(star).unwrap_or(u32::MAX))
}

fn planet_at(
    state: &GameState,
    star: usize,
    orbit: u8,
) -> Option<(usize, &moo3_sim::system::Planet)> {
    state
        .galaxy
        .systems
        .get(star)?
        .as_ref()?
        .planets
        .iter()
        .enumerate()
        .find(|(_, p)| p.orbit == orbit)
}

/// Who holds a planet as `viewer` knows it.
fn seen_owner(p: &moo3_sim::system::Planet, viewer: Option<EmpireId>) -> Option<EmpireId> {
    match viewer {
        Some(v) => moo3_sim::fog::view(p, v).surface.and_then(|s| s.owner),
        None => p.owner,
    }
}

/// A planet in the orbit view: where it is drawn and what with.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitSpot {
    pub orbit: u8,
    /// Which ring picture (`orbitring01` to `orbitring08`): the orbit's
    /// place among the system's eight (`0x492190` counts them 1 to 8).
    pub ring: usize,
    /// The planet's centre and how wide it is drawn, in screen pixels.
    pub centre: [f32; 2],
    pub diameter: f32,
    pub name: String,
    /// Its holder, for the ring's and the name's colour: its owner, or on a
    /// planet nobody owns the one empire with people there, or the viewer if
    /// it is one of several. Met or not, seen or not: the original asks
    /// nothing about what the viewer knows. In 1.3 nobody on a planet the
    /// viewer has not found ([`crate::found`]).
    pub owner: Option<EmpireId>,
    /// Several empires have people there, none of them the viewer: drawn
    /// in the contested grey.
    pub contested: bool,
    pub size: u8,
    /// Its moons, by their places in its list, with their centres and
    /// widths.
    pub moons: Vec<(usize, [f32; 2], f32)>,
}

/// The colour of a planet's ring and name (`0x492190`): its holder's, grey
/// where it is contested, or white (the map's colour 6, `0x769680`) for
/// nobody's and the Guardian's, who is no empire here.
pub fn orbit_colour(state: &GameState, s: &OrbitSpot) -> [u8; 3] {
    let c = match s.owner.filter(|o| state.empire(*o).is_some()) {
        Some(o) => crate::scene::empire_color(state, o),
        None if s.contested => crate::scene::CONTESTED,
        None => crate::scene::UNHELD,
    };
    [c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The ring picture's name for ring `n` (`orbitring%02d`).
pub fn ring_picture(n: usize) -> String {
    format!("orbitring{n:02}")
}

/// The picked planet's ring (`0x48fb00`), small under size 4, medium
/// under 8, else large, after `seconds`: 15 pictures, 0.03 s each.
pub fn target_picture(size: u8, seconds: f32) -> String {
    let size = match size {
        0..=3 => "SML",
        4..=7 => "MED",
        _ => "LRG",
    };
    let frame = (seconds.max(0.0) / 0.03) as usize % 15 + 1;
    format!("target_sys{size}{frame:04}")
}

/// How wide a planet or moon of `size` (1 to 12 regions) is drawn
/// (`0x48e720`, `0x48e930`).
pub fn planet_diameter(size: u8) -> f32 {
    const WIDE: [u8; 12] = [8, 10, 13, 17, 22, 28, 35, 44, 55, 69, 79, 83];
    let wide = usize::from(size).checked_sub(1).and_then(|i| WIDE.get(i));
    f32::from(*wide.unwrap_or(&8))
}

/// The angle down from the map's top edge each planet is drawn at
/// (`0x492190`, `fpatan` of the map rect's height and width), so they lie
/// on its diagonal.
fn planet_angle(area: [f32; 2]) -> f32 {
    area[1].atan2(area[0])
}

/// Where the moons of a planet on a ring of radius `r` go (`0x492190`):
/// each is centred on the ring, at the first place up from the map's
/// diagonal, or past the top edge down from it, that is clear of the
/// planet, `wide` across, and of the moons before it. Centres, from the
/// star.
fn moon_places(area: [f32; 2], r: f32, wide: f32, moons: &[f32]) -> Vec<[f32; 2]> {
    let point = |y: f32| {
        let (sin, cos) = y.atan2(area[0]).sin_cos();
        [r * cos, r * sin]
    };
    // A rect's corner and size; the original makes each 4 taller.
    let rect = |c: [f32; 2], d: f32| ([c[0] - d / 2.0, c[1] - d / 2.0], [d, d + 4.0]);
    let mut taken = vec![rect(point(area[1]), wide)];
    let mut down = false;
    let mut out = Vec::new();
    for &d in moons {
        let mut y = area[1];
        let mut at = point(y);
        for _ in 0..5000 {
            y += if down { 1.0 } else { -1.0 };
            at = point(y);
            let (c, size) = rect(at, d);
            let clear = taken
                .iter()
                .all(|(o, big)| (0..2).any(|k| c[k] >= o[k] + big[k] || o[k] >= c[k] + size[k]));
            if clear {
                break;
            }
            if !down && c[1] < 0.0 {
                down = true;
                y = area[1];
            }
        }
        taken.push(rect(at, d));
        out.push(at);
    }
    out
}

/// Ring `n`'s radius on the screen: the original's `0x33 + 0x5f * n`
/// (`0x492190`), which is also how far the arc of picture
/// `orbitring0n` is from its corner.
pub fn ring_radius(n: usize) -> f32 {
    51.0 + 95.0 * n as f32
}

/// The planets of `star` as the orbit view draws them, each on the ring
/// of its orbit (1 to 8). An unexplored system shows no planets.
pub fn orbit_spots(state: &GameState, star: usize, viewer: Option<EmpireId>) -> Vec<OrbitSpot> {
    orbit_spots_in((STAR_AT, AREA_SIZE), state, star, viewer)
}

/// The same with the view in a rect of its own, by its corner and size: the
/// planets lie on its diagonal.
pub fn orbit_spots_in(
    (star_at, area): ([f32; 2], [f32; 2]),
    state: &GameState,
    star: usize,
    viewer: Option<EmpireId>,
) -> Vec<OrbitSpot> {
    let explored = viewer.is_none_or(|v| state.fog.is_explored(v, star_id(star)));
    let Some(system) = state.galaxy.systems.get(star).and_then(Option::as_ref) else {
        return Vec::new();
    };
    if !explored {
        return Vec::new();
    }
    let (sin, cos) = planet_angle(area).sin_cos();
    system
        .planets
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.body.destroyed)
        .map(|(index, p)| {
            let ring = usize::from(p.orbit).clamp(1, 8);
            let r = ring_radius(ring);
            // Who has people on a planet nobody owns.
            let found = crate::found::planet(state, viewer, p);
            let settlers = if found { p.settlers() } else { Vec::new() };
            let ours = viewer.filter(|v| settlers.contains(v));
            let holder = match settlers.as_slice() {
                [one] => Some(*one),
                _ => ours,
            };
            let diameter = planet_diameter(p.body.size);
            let there = p.moons.iter().enumerate().filter(|(_, m)| !m.destroyed);
            let wide: Vec<(usize, f32)> =
                there.map(|(i, m)| (i, planet_diameter(m.size))).collect();
            let sizes: Vec<f32> = wide.iter().map(|m| m.1).collect();
            let moons = wide.iter().zip(moon_places(area, r, diameter, &sizes));
            OrbitSpot {
                orbit: p.orbit,
                ring,
                centre: [star_at[0] + r * cos, star_at[1] + r * sin],
                diameter,
                name: crate::scene::held_words(
                    &planet_name(state, star, index),
                    settlers.len() > 1 && ours.is_some(),
                    !settlers.is_empty(),
                ),
                owner: p.owner.filter(|_| found).or(holder),
                contested: settlers.len() > 1 && ours.is_none(),
                size: p.body.size,
                moons: moons
                    .map(|(&(i, d), [x, y])| (i, [star_at[0] + x, star_at[1] + y], d))
                    .collect(),
            }
        })
        .collect()
}

/// The star panel's RENAME button, and the box it opens over the panel
/// with its two buttons.
pub const RENAME: &str = "RnmeStrR";
pub const RENAME_BOX: &str = "SystemSurvey_RenameObject";
pub const RENAME_ACCEPT: &str = "AccNameR";
pub const RENAME_CANCEL: &str = "CanNameR";

/// The planet under `q`, if any.
pub fn planet_under(spots: &[OrbitSpot], q: [f32; 2]) -> Option<u8> {
    spots
        .iter()
        .find(|s| {
            let r = (s.diameter / 2.0).max(9.0);
            (q[0] - s.centre[0]).hypot(q[1] - s.centre[1]) <= r
        })
        .map(|s| s.orbit)
}

/// Whether `q` is on the star (`SunButnR`, 128 by 128), in the map's
/// corner.
pub fn on_star(q: [f32; 2]) -> bool {
    (0..2).all(|k| (1.0..129.0).contains(&(q[k] - STAR_AT[k])))
}

/// The star's picture (`0x491780`), 256 by 256, by its colour.
pub fn sun_picture(spectral: &str) -> &'static str {
    match spectral.trim().chars().next() {
        Some('O') => "PurpleWhiteSun",
        Some('B') => "BlueWhiteSun",
        Some('A') => "WhiteSun",
        Some('F') => "YellowWhiteSun",
        Some('K') => "OrangeSun",
        Some('M') => "RedSun",
        _ => "YellowSun",
    }
}

/// A mark beside a planet in the orbit view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbitMark {
    Picture(&'static str),
    /// The empire's flag, in its colour.
    Flag(EmpireId),
}

/// The marks left of a planet, from the top down (`0x48de80`): it has a
/// special, it is a seat of the viewer's government, it is on the viewer's
/// list of colony targets (`0x625240`) or of outpost targets (`0x626170`),
/// and it is their migration target. Ships on their way there do not count,
/// whatever the pictures' names say: only the lists are asked.
pub fn orbit_marks(
    state: &GameState,
    star: usize,
    orbit: u8,
    viewer: Option<EmpireId>,
    queued: &[Command],
) -> Vec<OrbitMark> {
    let mut out = Vec::new();
    let Some((_, p)) = planet_at(state, star, orbit) else {
        return out;
    };
    if named_specials(p).next().is_some() {
        out.push(OrbitMark::Picture("Icon_PlanSpec"));
    }
    let Some(me) = viewer else {
        return out;
    };
    let regions = p.body.regions.iter();
    let mut built = regions
        .flat_map(|r| r.buildings.iter().chain(r.area_buildings.iter().flatten()))
        .chain(&p.buildings);
    let seat = |t: &moo3_sim::modifiers::Tag| {
        *t == moo3_sim::governor::goal::SYST_SEAT || *t == moo3_sim::governor::goal::IMPE_SEAT
    };
    if p.owner == Some(me) && built.any(seat) {
        out.push(OrbitMark::Flag(me));
    }
    let listed = |list| crate::main_screen::targeted(state, me, list, (star, orbit), queued);
    if listed(List::Colony) {
        out.push(OrbitMark::Picture("ico_sys_colshipSent"));
    }
    if listed(List::Outpost) {
        out.push(OrbitMark::Picture("ico_sys_outshipSent"));
    }
    if crate::main_screen::migration_target(p, star, me, queued) {
        out.push(OrbitMark::Picture("ico_sys_policset"));
    }
    out
}

/// The star's name with a RENAME ordered this turn.
pub fn star_name(state: &GameState, star: usize, queued: &[Command]) -> String {
    let ordered = queued.iter().rev().find_map(|c| match c {
        Command::SetStarName { star: s, name } if s.0 as usize == star => Some(name),
        _ => None,
    });
    let name = ordered.or_else(|| state.galaxy.names.get(star));
    name.cloned().unwrap_or_default()
}

/// The order an accepted name gives (`0x490660`): its first letter is made
/// a capital. None for an empty name or another star's, which leave the
/// box open.
pub fn rename_order(
    state: &GameState,
    star: usize,
    typed: &str,
    queued: &[Command],
) -> Option<Command> {
    let typed = typed.trim();
    let mut name = typed.to_owned();
    if let Some((i, c)) = typed.char_indices().find(|(_, c)| c.is_ascii_alphabetic()) {
        name.replace_range(i..=i, &c.to_ascii_uppercase().to_string());
    }
    let taken = (0..state.galaxy.names.len()).any(|i| star_name(state, i, queued) == name);
    let known = state.galaxy.names.contains(&name);
    (!name.is_empty() && !taken && !known).then(|| Command::SetStarName {
        star: star_id(star),
        name,
    })
}

fn word(names: &Names, key: &str, or: &str) -> String {
    names.strings.get(key).unwrap_or(or).to_owned()
}

fn unknown(names: &Names) -> String {
    word(names, "PIFUNKWN", "Unknown")
}

fn none(names: &Names) -> String {
    word(names, "CMNNONE2", "None")
}

pub(crate) fn list_word(names: &Names, list: &str, n: usize) -> Option<String> {
    names.strings.list(list).and_then(|l| l.get(n).cloned())
}

/// A race's name in the game's words, as `0x6cae40` returns it from the
/// race table `0x6c9c00` loads (at `0x6ca3ff`): of the eight species one
/// may play, an item of the string list `RACE0` to `RACE7`; of the others
/// the string `RACE_`, the species in two digits and the race in one
/// (`RACE_190`, the New Orions' "Antaran").
pub fn race_name(names: &Names, species: i64, race: i64) -> Option<String> {
    race_word(&names.strings, species, race)
}

/// [`race_name`] from the game's strings alone.
pub fn race_word(strings: &moo3_data::Strings, species: i64, race: i64) -> Option<String> {
    let own = if species < 8 {
        let list = strings.list(&format!("RACE{species}"));
        list.and_then(|l| l.get(usize::try_from(race).ok()?))
            .map(String::as_str)
    } else {
        strings.get(&format!("RACE_{species:02}{race}"))
    };
    own.map(|w| w.trim().to_owned())
}

/// The name of an empire's race: [`race_name`]'s, or without the game's
/// strings the rules' own, whose row for the New Orions is not named
/// after the Antarans.
pub fn empire_race(state: &GameState, names: &Names, id: EmpireId) -> Option<String> {
    let e = state.empire(id)?;
    let race = state.races.as_ref()?.race_for(id, e.race)?.race;
    let plain = || match race.species {
        moo3_sim::empire::ELDER_SPECIES => "Antaran".to_owned(),
        _ => race.name.clone(),
    };
    Some(race_name(names, race.species, race.race).unwrap_or_else(plain))
}

/// What SURVEY shows: the panel's layout name and its texts. With no
/// planet picked it is the star's (`SystemLevel_SunInfo_Panel`).
pub fn survey_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
    network: bool,
) -> Option<(&'static str, ScreenContent)> {
    let Some(orbit) = view.planet else {
        let c = star_content(state, viewer, names, view, queued, network)?;
        return Some((SUN_INFO, c));
    };
    let (index, p) = planet_at(state, view.star, orbit)?;
    let owner = seen_owner(p, viewer);
    // `0x48ea50`: the player's and no one's planets have the panel with
    // income and shipyard; another empire's the one saying who holds it.
    let own = owner.is_none() || owner == viewer;
    let layout = if own { PLANET_INFO } else { PLANET_INFO_OTHER };
    let mine = viewer.is_some() && owner == viewer;
    let mut c = ScreenContent::default();
    // The title keeps its layout place, 15 down: the middle of the
    // panel's black bar (plan 7.14, E1).
    let t = &mut c.view.texts;
    t.insert("PlntInfo".into(), planet_name(state, view.star, index));
    if !own {
        let who = owner
            .and_then(|o| state.empire(o))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| unknown(names));
        t.insert("CtrldByR#2".into(), who);
    }
    let b = &p.body;
    let rules = state.races.as_deref();
    let info = viewer
        .and_then(|v| state.empire(v))
        .zip(rules)
        .and_then(|(e, r)| r.race_for(e.id, e.race));
    let class = rules
        .zip(info.as_ref())
        .map(|(r, i)| moo3_sim::population::climate_class(&r.population, b, i.habitability));
    // Desirability: the `PLHAB` word for the climate class, from 1
    // (`Unknown` is 0).
    let desirability = class
        .and_then(|c| list_word(names, "PLHAB", usize::from(c) + 1))
        .unwrap_or_else(|| unknown(names));
    t.insert("DesirabR#2".into(), desirability);
    // The player's own planets are looked at for the people most of it are,
    // the rest for the player's (`0x48ea50`).
    let asked = dominant(state, p)
        .filter(|_| mine)
        .map(|((species, _), _)| species)
        .or(info.as_ref().map(|i| i.race.species));
    // Population: now and at most for those people, each times 1000
    // (`0x48ea50`: `fx_mul_int(.., 1000)` and rounded).
    let people: f64 = b.regions.iter().map(|r| r.population.to_f64()).sum();
    let species = asked.and_then(|s| u8::try_from(s).ok());
    let most = viewer.map_or(0.0, |v| {
        state.survey_room(p, v, species, view.asked).to_f64()
    });
    let population = if owner.is_none() && people <= 0.0 && most <= 0.0 {
        unknown(names)
    } else {
        format!(
            "{} / {}",
            (people * 1000.0).round() as i64,
            (most * 1000.0).round() as i64
        )
    };
    t.insert("PopulatR#2".into(), population);
    t.insert(
        "DomPopuR#2".into(),
        dominant_people(state, p, names).unwrap_or_else(|| none(names)),
    );
    t.insert(
        "MinrRchR#2".into(),
        list_word(names, "MINER", usize::from(b.minerals))
            .unwrap_or_else(|| b.minerals.to_string()),
    );
    // Gross income, the player's own planets only: what it makes and its
    // trade (planet slots `0x94` and `0x98`); `None` at nothing.
    let income = if mine {
        let n = p.economy.gross_product + p.economy.trade;
        if n > 0 {
            n.to_string()
        } else {
            none(names)
        }
    } else {
        unknown(names)
    };
    t.insert("GrosIncR#2".into(), income);
    t.insert("PlntSzeR#2".into(), crate::main_screen::size_words(p));
    t.insert(
        "PlntGrvR#2".into(),
        list_word(names, "PlGrv", usize::from(b.gravity)).unwrap_or_else(|| b.gravity.to_string()),
    );
    // The gravity's colour as the planets screen's: how well the
    // player's race works there.
    if let (Some(r), Some(i)) = (rules, info.as_ref()) {
        // Its green is the darker one (`0x48ea50`).
        let colour = match gravity_colour(r, b.gravity, i.gravity) {
            [0, 255, 0] => [0, 123, 0],
            other => other,
        };
        c.view.colours.insert("PlntGrvR#2".into(), colour);
    }
    let t = &mut c.view.texts;
    let fertility = asked.and_then(|s| fertility_word(state, p, s, names));
    t.insert(
        "AvgFertR#2".into(),
        fertility.unwrap_or_else(|| unknown(names)),
    );
    t.insert("SpecialR#2".into(), specials(p, names));
    // Shipyard capacity: the largest hull, the player's planets only
    // (`TAHULL%02d` of the capacity less one).
    let shipyard = if mine {
        shipyard_word(state, p, names)
    } else {
        unknown(names)
    };
    t.insert("SYrdCapR#2".into(), shipyard);
    Some((layout, c))
}

/// The people most of a planet are (species and race), and their share.
pub fn dominant(state: &GameState, p: &moo3_sim::system::Planet) -> Option<((i64, i64), f64)> {
    let rules = state.races.as_deref()?;
    let mut groups: Vec<((i64, i64), f64)> = Vec::new();
    for r in &p.body.regions {
        let n = r.population.to_f64();
        if n <= 0.0 {
            continue;
        }
        // A region's own people, or its holder's race.
        let key = match r.people {
            Some(people) => rules
                .people(people)
                .map_or((i64::from(people.species), i64::from(people.race)), |i| {
                    (i.race.species, i.race.race)
                }),
            None => {
                let e = p.owner.and_then(|o| state.empire(o))?;
                let race = rules.race_for(e.id, e.race)?.race;
                (race.species, race.race)
            }
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some(g) => g.1 += n,
            None => groups.push((key, n)),
        }
    }
    let total: f64 = groups.iter().map(|g| g.1).sum();
    let (people, n) = groups.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some((people, n / total))
}

/// [`dominant`] in words: `%raceName% - %percent%%`.
fn dominant_people(
    state: &GameState,
    p: &moo3_sim::system::Planet,
    names: &Names,
) -> Option<String> {
    let ((species, race), share) = dominant(state, p)?;
    let name = race_name(names, species, race).unwrap_or_else(|| format!("{species}_{race}"));
    let pct = (share * 100.0).round() as i64;
    Some(format!("{name} - {pct}%"))
}

/// A planet's gravity in the colour of how well a race of gravity
/// `race` works there: green, yellow or red.
pub fn gravity_colour(rules: &moo3_sim::RaceRules, gravity: u8, race: u8) -> [u8; 3] {
    let f = moo3_sim::economy::gravity_factor(&rules.dea, gravity, race).to_f64();
    if f >= 0.9 {
        [0, 255, 0]
    } else if f >= 0.7 {
        [255, 255, 0]
    } else {
        [255, 0, 0]
    }
}

/// A planet's climate class for `species`, 0 (Paradise) to 7.
pub fn class_for(state: &GameState, p: &moo3_sim::system::Planet, species: i64) -> Option<u8> {
    let rules = state.races.as_deref()?;
    let ideal = rules.habitability.iter().find(|h| h.species == species)?;
    Some(moo3_sim::population::climate_class(
        &rules.population,
        &p.body,
        ideal,
    ))
}

/// The species living in each region (region `+0x18`): its own people, or
/// its holder's where the port names none; nobody in an empty one.
fn region_species(state: &GameState, p: &moo3_sim::system::Planet) -> Vec<Option<i64>> {
    let holders = p
        .owner
        .and_then(|o| state.empire(o))
        .and_then(|e| state.races.as_deref()?.race_for(e.id, e.race))
        .map(|i| i.race.species);
    let regions = p.body.regions.iter();
    regions
        .map(|r| match r.people {
            _ if r.population <= moo3_core::Fixed::ZERO => None,
            Some(who) => Some(i64::from(who.species)),
            None => holders,
        })
        .collect()
}

/// The average the original gives of its regions' levels: the lower half
/// of them (the middle one too), rounded, a half up.
fn lower_half(mut levels: Vec<usize>) -> usize {
    levels.sort_unstable();
    levels.truncate(levels.len().div_ceil(2));
    let n = levels.len().max(1);
    (2 * levels.iter().sum::<usize>() + n) / (2 * n)
}

/// A planet's average fertility for `species` (slot 26 of its body,
/// `0x6aed90`). A region someone lives in goes by its own people, so
/// `species` counts for the empty ones only (`0x6bc3c0`).
pub fn average_fertility(
    state: &GameState,
    p: &moo3_sim::system::Planet,
    species: i64,
) -> Option<usize> {
    let rules = state.races.as_deref()?;
    let asked = class_for(state, p, species)?;
    let levels = p.body.regions.iter().zip(region_species(state, p));
    let levels = levels.map(|(g, living)| {
        let class = living.and_then(|s| class_for(state, p, s));
        let class = class.unwrap_or(asked);
        moo3_sim::economy::fertility_level(&rules.population, g.ecosystem, class)
    });
    Some(lower_half(levels.collect()))
}

/// A planet's average mineral rating (slot 28 of its body, `0x6aef00`):
/// its rating as each region's people find it on that region's terrain.
pub fn average_minerals(state: &GameState, p: &moo3_sim::system::Planet) -> usize {
    let raw = p.body.minerals;
    let Some(rules) = state.races.as_deref() else {
        return usize::from(raw);
    };
    let levels = p.body.regions.iter().zip(region_species(state, p));
    let levels = levels.map(|(g, living)| {
        moo3_sim::economy::mineral_rating(&rules.dea, raw, living.unwrap_or(-1), g.terrain)
    });
    lower_half(levels.collect())
}

/// The `PLFRT` word for a planet's [`average_fertility`].
pub fn fertility_word(
    state: &GameState,
    p: &moo3_sim::system::Planet,
    species: i64,
    names: &Names,
) -> Option<String> {
    list_word(names, "PLFRT", average_fertility(state, p, species)?)
}

/// Shipyard capacity: the largest hull (`TAHULL%02d` of the capacity
/// less one) the planet's modules allow.
pub fn shipyard_word(state: &GameState, p: &moo3_sim::system::Planet, names: &Names) -> String {
    let rules = state.races.as_deref();
    let hull = rules.map(|r| moo3_sim::planet_buildings::max_hull(&r.research, p));
    match hull {
        Some(h) if h > 0 => word(names, &format!("TAHULL{:02}", h - 1), &format!("{h}")),
        _ => unknown(names),
    }
}

/// The specials whose names the planet keeps (`+0x138`, two at most, its
/// regions' first): one that has lost its name (a found splinter colony) or
/// is being removed is not among them, but a ruin run dry is (`0x693ee0`
/// is not called for it).
pub fn named_specials(
    p: &moo3_sim::system::Planet,
) -> impl Iterator<Item = &moo3_sim::specials::Special> {
    use moo3_sim::specials::{name_tag, Class};
    let regional = p.body.regions.iter().flat_map(|r| r.specials.iter());
    regional
        .chain(&p.specials)
        .filter(|s| s.name != name_tag(""))
        .filter(|s| s.flags[1] == 0 || s.class == Class::Ruins)
}

/// A planet's specials by their words, the first two (`0x48ea50`), or
/// `None`.
pub fn specials(p: &moo3_sim::system::Planet, names: &Names) -> String {
    let mut out: Vec<String> = Vec::new();
    for s in named_specials(p) {
        let key = s.name.to_string();
        let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
        let name = names.strings.get(key).unwrap_or(key).to_owned();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out.truncate(2);
    if out.is_empty() {
        none(names)
    } else {
        // A second special goes on a line of its own under the first: the
        // rect is one line high and its words would run over its label.
        out.join(",/p")
    }
}

/// The star's panel (`SystemLevel_SunInfo_Panel`, `0x490db0`): its class,
/// temperature, size, mass and age, and RENAME. Both tabs show it while no
/// planet is picked; `None` with one.
pub fn star_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
    network: bool,
) -> Option<ScreenContent> {
    if view.planet.is_some() {
        return None;
    }
    let system = state.galaxy.systems.get(view.star)?.as_ref()?;
    let s = &system.star;
    let mut c = ScreenContent::default();
    let t = &mut c.view.texts;
    t.insert("PlntInfo".into(), star_name(state, view.star, queued));
    t.insert("SunClssR#2".into(), crate::main_screen::star_class(s));
    let mut figure = |rect: &str, key: &str, plain: &str, name: &str, value: String| {
        t.insert(rect.into(), word(names, key, plain).replace(name, &value));
    };
    figure(
        "SunTempR#2",
        "SUNTMP_D",
        "%solarTemp% deg K",
        "%solarTemp%",
        s.temperature.to_string(),
    );
    figure(
        "SunSizeR#2",
        "SUNSZE_D",
        "%solarRadius:0.1% Solar Radii",
        "%solarRadius:0.1%",
        format!("{:.1}", s.radius.to_f64()),
    );
    figure(
        "SunMassR#2",
        "SUNMSS_D",
        "%solarMass:0.1% Solar Masses",
        "%solarMass:0.1%",
        format!("{:.1}", s.mass.to_f64()),
    );
    figure(
        "SunAge_R#2",
        "SUNAGE_D",
        "%starAge% Million Years",
        "%starAge%",
        s.age.to_string(),
    );
    // `0x491374`: not in a network game, and only with a planet there.
    let mine = |p: &moo3_sim::system::Planet| viewer.is_some() && p.owner == viewer;
    if network || !system.planets.iter().any(mine) {
        c.view.hide.push(RENAME.into());
    } else if view.rename.is_some() {
        c.view.buttons.insert(RENAME.into(), 3);
    }
    Some(c)
}

/// The forces at the star the FORCES tab lists (`0x58b060`,
/// `0x58b430`): the viewer's own, or everyone else's, task forces first,
/// then the system's own ships (`tSystemImp` slots `0x6dc4b0`, `0x6dc4d0`),
/// each on its own. The orbitals are their planets' and the reserve is the
/// empire's: neither is here. Task forces on their way through are not at
/// the star. The original lists everyone's, seen or not; in 1.3 only those
/// the viewer sees ([`crate::found`]).
pub fn forces(
    state: &GameState,
    star: usize,
    viewer: Option<EmpireId>,
    others: bool,
) -> Vec<Force> {
    let at = star_id(star);
    let whose = |owner: EmpireId| match viewer {
        Some(v) => (owner == v) != others,
        None => others,
    };
    let sees = crate::found::task_forces(state, viewer);
    let sees_ship = crate::found::system_ships(state, viewer, at);
    let mut out: Vec<Force> = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.active() && t.star == at && t.travel.is_none() && whose(t.owner))
        .filter(|t| sees(t))
        .map(|t| Force::TaskForce(t.id))
        .collect();
    out.extend(
        state
            .fleets
            .ships
            .iter()
            .filter(|s| !s.gone && s.star == at && s.task_force.is_none() && whose(s.owner))
            .filter(|s| !moo3_sim::battle::in_reserve(state, s))
            .filter(|s| {
                let design = state.design(s.owner, s.design);
                design.is_none_or(|d| d.kind != moo3_sim::fleet::HullKind::Orbital)
            })
            .filter(|s| sees_ship(s))
            .map(|s| Force::Ship(s.id)),
    );
    out
}

/// Whether OTHER FORCES has anything to show (`0x58b6e0` greys it
/// otherwise): another empire's task forces or ships at the star. Its
/// planets do not count.
pub fn others_here(state: &GameState, star: usize, viewer: Option<EmpireId>) -> bool {
    viewer.is_some() && !forces(state, star, viewer, true).is_empty()
}

/// Whether GO TO TASK FORCE CREATION and CREATE GROUND TRANSPORT can be
/// pressed (`0x58b6e0`): where the viewer's forces gather, as on the star's
/// panel ([`crate::main_screen::gathers`]). Planets or ships there are not
/// enough.
pub fn makes_forces(state: &GameState, star: usize, viewer: Option<EmpireId>) -> bool {
    viewer.is_some_and(|v| crate::main_screen::gathers(state, star, v))
}

/// Whether the viewer may open the star's system with a double click on the
/// map (`0x567c00`, star slot `0xcc`): only one it has explored. The SitRep's
/// links do not ask.
pub fn enters(state: &GameState, star: StarId, viewer: Option<EmpireId>) -> bool {
    viewer.is_none_or(|v| state.fog.is_explored(v, star))
}

/// SEND COLONY and SEND OUTPOST as FORCES lays them with no planet picked
/// (`0x58b060`): lit where there are planets, SEND COLONY only with no
/// hostile empire's force there.
fn settling_unpicked(state: &GameState, star: usize, me: EmpireId) -> [bool; 2] {
    let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
    let planets = system.is_some_and(|s| !s.planets.is_empty());
    let hostile = forces(state, star, Some(me), true).iter().any(|f| {
        let owner = match f {
            Force::TaskForce(id) => {
                let mut all = state.fleets.task_forces.iter();
                all.find(|t| t.id == *id).map(|t| t.owner)
            }
            Force::Ship(id) => state.fleets.ships.get(id.0 as usize).map(|s| s.owner),
        };
        owner.is_some_and(|o| state.diplomacy.hostile(me, o))
    });
    [planets && !hostile, planets]
}

/// An empire's species, 0 to 7, which picks its pictures (the empire's
/// `0x174`): the `Species` column, not the order of the race selection
/// screen (`UISpecies`). `None` for the New Orions and the monsters.
pub fn species_of(state: &GameState, owner: EmpireId) -> Option<usize> {
    let e = state.empire(owner)?;
    let race = state.races.as_deref()?.race_for(e.id, e.race)?.race;
    usize::try_from(race.species).ok().filter(|s| *s < 8)
}

/// The galaxy map's picture of an empire's task forces, by its species
/// (`0x565150`, the table at `0x90f1e0`).
pub fn nav_icon(state: &GameState, owner: EmpireId) -> Option<&'static str> {
    const SHIPS: [&str; 8] = [
        "HumNavIcon",
        "EthNavIcon",
        "GeoNavIcon",
        "CybNavIcon",
        "IchNavIcon",
        "HarNavIcon",
        "InsNavIcon",
        "SauNavIcon",
    ];
    if state.empire(owner)?.race == moo3_sim::empire::ELDER_RACE {
        return Some("OriNavIcon");
    }
    Some(species_of(state, owner).map_or("FleetIcon_Bogus", |s| SHIPS[s]))
}

/// A force's two pictures (`0x58a290`): its formation, by its holder's
/// species (circle under size 4, delta from there, `0x588e50`), or
/// the system ship's (`0x588ed0`); and its mission's icon. The New Orions
/// and the monsters (no species of these) have the Orion pictures.
pub fn force_pictures(state: &GameState, force: Force) -> Option<(String, &'static str)> {
    match force {
        Force::TaskForce(id) => {
            let t = state.fleets.task_forces.iter().find(|t| t.id == id)?;
            let formation = match species_of(state, t.owner) {
                Some(g) if t.size < 4 => format!("{}CircleCombat", SPECIES[g]),
                Some(g) => format!("{}DeltaCombat", SPECIES[g]),
                None => "OriDeltaCombat".to_owned(),
            };
            let icon = MISSION_ICONS
                .get(usize::from(t.mission))
                .copied()
                .unwrap_or(SYSTEM_SHIP_ICON);
            Some((formation, icon))
        }
        Force::Ship(id) => {
            let s = state.fleets.ships.get(id.0 as usize)?;
            let picture = match species_of(state, s.owner) {
                Some(g) => SYSTEM_SHIP[g].to_owned(),
                None => "OriGuardianCombat".to_owned(),
            };
            Some((picture, SYSTEM_SHIP_ICON))
        }
    }
}

/// The mark over a force in the list (`0x58a160`): the player's task
/// force that is to break up, one sent to settle a planet, or a
/// system ship to be scrapped.
pub fn force_mark(state: &GameState, force: Force, queued: &[Command]) -> Option<&'static str> {
    let id = match force {
        Force::TaskForce(id) => id,
        Force::Ship(id) => {
            let marks = crate::main_screen::scrap_marks(queued);
            return marks.contains(&id).then_some("pic_tfdisbanded");
        }
    };
    let t = state.fleets.task_forces.iter().find(|t| t.id == id)?;
    if crate::main_screen::fleet_marks(state, id, queued).0 {
        return Some("pic_tfdisbanded");
    }
    let settling = crate::main_screen::settles_at(t, queued);
    settling.map(|_| "System_Forc_colon")
}

/// The picked force's details (`0x589460`): `SYSTFDET` for a task force,
/// `SYSSSDET` for a system ship. This turn's orders count at once. The
/// destination is the planet it is sent to settle by name, else the end of
/// the task force's route, unless that is the star on show (`star`). That of
/// another's force is not known (`CMNUNKNW`).
pub fn force_details(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    force: Force,
    star: usize,
    queued: &[Command],
) -> Option<String> {
    let empire_name = |o: EmpireId| state.empire(o).map(|e| e.name.clone()).unwrap_or_default();
    let planet = |(at, orbit): (StarId, u8)| {
        let at = at.0 as usize;
        let system = state.galaxy.systems.get(at)?.as_ref()?;
        let index = system.planets.iter().position(|p| p.orbit == orbit)?;
        Some(planet_name(state, at, index))
    };
    let unknown = || word(names, "CMNUNKNW", "Unknown");
    match force {
        Force::TaskForce(id) => {
            let t = state.fleets.task_forces.iter().find(|t| t.id == id)?;
            let mission = list_word(names, "TFRCM", usize::from(t.mission)).unwrap_or_default();
            let destination = if viewer == Some(t.owner) {
                let settles = crate::main_screen::settles_at(t, queued).and_then(planet);
                let route = || {
                    let (to, _) = crate::orders::heading(state, id, queued)?;
                    (to != star_id(star))
                        .then(|| crate::fleet_box::star_name(state, viewer, names, to))
                };
                settles.or_else(route).unwrap_or_else(|| none(names))
            } else {
                unknown()
            };
            let text = word(
                names,
                "SYSTFDET",
                "Name: %name% /pMission: %mission% /pCore: %numCore%, Escort: %numEscort%, Picket: %numPicket% /pBelongs to: %empireName% /pDestination: %dest%",
            );
            Some(
                text.replace("%name%", &t.name)
                    .replace("%mission%", &mission)
                    .replace("%numCore%", &t.rings.core.len().to_string())
                    .replace("%numEscort%", &t.rings.escorts.len().to_string())
                    .replace("%numPicket%", &t.rings.pickets.len().to_string())
                    .replace("%empireName%", &empire_name(t.owner))
                    .replace("%dest%", &destination),
            )
        }
        Force::Ship(id) => {
            let s = state.fleets.ships.get(id.0 as usize)?;
            let design = state
                .empire(s.owner)
                .and_then(|e| e.designs.get(usize::from(s.design)));
            let mission = design
                .and_then(|d| list_word(names, "MISNL", d.mission as usize))
                .unwrap_or_default();
            let destination = if viewer == Some(s.owner) {
                let to = ship_settles(state, id, queued).and_then(|o| planet((s.star, o)));
                to.unwrap_or_else(|| none(names))
            } else {
                unknown()
            };
            let text = word(
                names,
                "SYSSSDET",
                "Design: %design% /pMission: %mission% /pBelongs to: %empireName% /pDestination: %dest%",
            );
            Some(
                text.replace(
                    "%design%",
                    &design.map(|d| d.name.clone()).unwrap_or_default(),
                )
                .replace("%mission%", &mission)
                .replace("%empireName%", &empire_name(s.owner))
                .replace("%dest%", &destination),
            )
        }
    }
}

/// What MY FORCES' buttons are: each's words and whether it can be
/// pressed (`0x58b060`, then `0x589100` for the picked planet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForceButtons {
    pub disband: bool,
    pub colony: (String, bool),
    pub outpost: (String, bool),
    pub migration: (String, bool),
}

/// The orbit a system ship is sent to settle in its own system, with this
/// turn's orders.
fn ship_settles(state: &GameState, ship: ShipId, queued: &[Command]) -> Option<u8> {
    let ordered = queued.iter().rev().find_map(|c| match c {
        Command::SettleInSystem { ship: s, orbit } if *s == ship => Some(*orbit),
        _ => None,
    });
    let now = state.fleets.ships.get(ship.0 as usize);
    ordered.or(now.map(|s| s.settle)).flatten()
}

/// What SEND COLONY or SEND OUTPOST does with a planet (`0x58a7f0`).
struct SettleButton {
    /// The picked force goes itself, rather than the planet onto a list.
    itself: bool,
    /// It is sent there already, or the planet is on the list.
    sent: bool,
    order: Option<Command>,
}

/// A picked task force or system ship of the viewer's with the right pods is
/// sent to the planet, or called back when it was; otherwise the planet
/// goes on the viewer's list of targets, or off it.
fn settle_button(
    state: &GameState,
    me: EmpireId,
    view: &SystemView,
    list: List,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> SettleButton {
    let carries = |id: ShipId| {
        let s = state.fleets.ships.get(id.0 as usize);
        let s = s.filter(|s| s.owner == me && !s.gone);
        let design = s.and_then(|s| state.empire(me)?.designs.get(usize::from(s.design)));
        design.is_some_and(|d| match list {
            List::Colony => d.colony_pods > 0,
            List::Outpost => d.outpost_pods > 0,
        })
    };
    let at = star_id(star);
    match view.picked {
        Some(Force::TaskForce(id)) => {
            let mut all = state.fleets.task_forces.iter();
            let mine = all.find(|t| t.id == id && t.owner == me && t.active());
            let mine = mine.filter(|t| {
                let rings = t.rings.core.iter().chain(&t.rings.escorts);
                rings.chain(&t.rings.pickets).any(|&s| carries(s))
            });
            if let Some(t) = mine {
                let sent = crate::main_screen::settles_at(t, queued) == Some((at, orbit));
                let order = if sent {
                    // One in retreat is not called back, though the button
                    // can be pressed.
                    (!t.blocked).then_some(Command::CallBackSettlers { task_force: id })
                } else {
                    Some(Command::Colonize {
                        task_force: id,
                        star: at,
                        orbit,
                    })
                };
                return SettleButton {
                    itself: true,
                    sent,
                    order,
                };
            }
        }
        Some(Force::Ship(ship)) if carries(ship) => {
            let now = ship_settles(state, ship, queued);
            let sent = now == Some(orbit);
            return SettleButton {
                itself: true,
                sent,
                order: Some(Command::SettleInSystem {
                    ship,
                    orbit: (!sent).then_some(orbit),
                }),
            };
        }
        _ => {}
    }
    SettleButton {
        itself: false,
        sent: crate::main_screen::targeted(state, me, list, (star, orbit), queued),
        order: Some(crate::main_screen::target_order(
            state,
            me,
            list,
            (star, orbit),
            queued,
        )),
    }
}

/// The buttons' state: DISBAND SELECTED TASK FORCE needs one of the
/// viewer's task forces or system ships picked, and pressed again takes the
/// order back (`0x58a8ae`); SEND COLONY and
/// SEND OUTPOST a picked planet that is not the viewer's, and SEND OUTPOST
/// one with no outpost on it either (`0x589100`). Each says CANCEL ... when
/// the planet is on the viewer's list of such targets (`0x625240`,
/// `0x626170`), and CREATE ... when the picked force carries the pods and
/// would be sent itself; SET MIGRATION a planet
/// the viewer may make a migration target (CANCEL MIGRATION once it is).
/// With no planet picked the first two stay as the last planet left them
/// ([`SystemView::kept`]), or are as FORCES opens.
pub fn force_buttons(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
) -> ForceButtons {
    let disband = match (view.picked, viewer) {
        (Some(Force::TaskForce(id)), Some(v)) => {
            let mut all = state.fleets.task_forces.iter();
            all.any(|t| t.id == id && t.owner == v)
        }
        (Some(Force::Ship(id)), Some(v)) => {
            let mut all = state.fleets.ships.iter();
            all.any(|s| s.id == id && s.owner == v)
        }
        _ => false,
    };
    let planet = view.planet.and_then(|o| planet_at(state, view.star, o));
    let (mut colony, mut outpost, mut migration) = (
        (word(names, "SYSSDCNY", "SEND COLONY"), false),
        (word(names, "SYSSDOUT", "SEND OUTPOST"), false),
        (word(names, "SYSMIGRT", "SET MIGRATION"), false),
    );
    if let (None, Some(me)) = (view.planet, viewer) {
        // They ask for the planet. SET MIGRATION is always grey.
        if let Some([c, o]) = &view.kept {
            (colony, outpost) = (c.clone(), o.clone());
        } else {
            [colony.1, outpost.1] = settling_unpicked(state, view.star, me);
        }
    }
    if let (Some((_, p)), Some(v)) = (planet, viewer) {
        let mine = p.owner == Some(v);
        let at = (view.star, p.orbit);
        let button = |list| settle_button(state, v, view, list, at, queued);
        let words = |b: &SettleButton, cancel, create, send: String| match b {
            b if b.sent => word(names, cancel, send.replace("SEND", "CANCEL").as_str()),
            b if b.itself => word(names, create, send.replace("SEND", "CREATE").as_str()),
            _ => send,
        };
        let b = button(List::Colony);
        colony.0 = words(&b, "SYSCNCLY", "SYSCOLON", colony.0);
        colony.1 = !mine;
        let b = button(List::Outpost);
        outpost.0 = words(&b, "SYSCNOUT", "SYSOUTPS", outpost.0);
        outpost.1 = !mine && p.outpost_of().is_none();
        let at = star_id(view.star);
        if state.may_target(at, p.orbit, v) {
            migration.1 = true;
            if crate::main_screen::migration_target(p, view.star, v, queued) {
                migration.0 = word(names, "SYSCNMIG", "CANCEL MIGRATION");
            }
        }
    }
    ForceButtons {
        disband,
        colony,
        outpost,
        migration,
    }
}

/// The order a MY FORCES button gives, if it can be pressed.
pub fn button_order(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
    button: &str,
) -> Option<Command> {
    let me = viewer?;
    let b = force_buttons(state, viewer, names, view, queued);
    match button {
        DISBAND if b.disband => match view.picked? {
            Force::TaskForce(id) => {
                Some(crate::main_screen::fleet_button_order(state, id, 0, queued))
            }
            Force::Ship(id) => Some(Command::ScrapShips {
                ships: vec![id],
                on: !crate::main_screen::scrap_marks(queued).contains(&id),
            }),
        },
        SEND_COLONY | SEND_OUTPOST => {
            let k = usize::from(button == SEND_OUTPOST);
            let on = if k == 0 { b.colony.1 } else { b.outpost.1 };
            let orbit = view.planet?;
            let list = [List::Colony, List::Outpost][k];
            let at = (view.star, orbit);
            on.then(|| settle_button(state, me, view, list, at, queued).order)
                .flatten()
        }
        SET_MIGRATION if b.migration.1 => {
            let orbit = view.planet?;
            let (_, p) = planet_at(state, view.star, orbit)?;
            Some(Command::SetMigrationTarget {
                star: star_id(view.star),
                orbit,
                on: !crate::main_screen::migration_target(p, view.star, me, queued),
            })
        }
        _ => None,
    }
}

/// What the first MY FORCES button says of the picked force
/// (`0x589b60`): a task force is disbanded, a system ship scrapped, and a
/// marked one let off.
fn disband_words(
    state: &GameState,
    names: &Names,
    picked: Option<Force>,
    queued: &[Command],
) -> String {
    let marked = picked.and_then(|f| force_mark(state, f, queued)) == Some("pic_tfdisbanded");
    let (key, plain) = match (picked, marked) {
        (Some(Force::Ship(_)), false) => ("SYSSHSCR", "SCRAP SELECTED SYSTEM SHIP"),
        (Some(Force::Ship(_)), true) => ("SYSSHUSC", "CANCEL SYSTEM SHIP SCRAP"),
        (_, true) => ("SYSREBND", "CANCEL TASK FORCE DISBAND"),
        _ => ("SYSDSBND", "DISBAND SELECTED TASK FORCE"),
    };
    word(names, key, plain)
}

/// The forces panel's texts: the title, the picked force's details and
/// the buttons' words. One that cannot be pressed has its strip's fourth
/// picture and grey words (`0x734790`).
pub fn forces_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
) -> (ScreenContent, ScreenContent) {
    let mut panel = ScreenContent::default();
    let name = state
        .galaxy
        .names
        .get(view.star)
        .cloned()
        .unwrap_or_default();
    panel.view.texts.insert(
        "TFSystmR".into(),
        word(names, "SYSTFRCS", "TASK FORCES - %systemName%").replace("%systemName%", &name),
    );
    if !others_here(state, view.star, viewer) {
        panel.view.buttons.insert(OTHER_TAB.into(), 3);
    }
    if !makes_forces(state, view.star, viewer) {
        panel.view.buttons.insert(TO_CREATION.into(), 3);
        panel.view.buttons.insert(GROUND_TRANSPORT.into(), 3);
    }
    let mut list = ScreenContent::default();
    let details = view
        .picked
        .and_then(|f| force_details(state, viewer, names, f, view.star, queued))
        .unwrap_or_default();
    list.view.texts.insert(FORCE_INFO.into(), details);
    if !view.others {
        let b = force_buttons(state, viewer, names, view, queued);
        let mut set = |rect: &str, (words, on): (String, bool)| {
            list.view.texts.insert(rect.into(), words);
            if !on {
                list.view.buttons.insert(rect.into(), 3);
            }
        };
        set(
            DISBAND,
            (disband_words(state, names, view.picked, queued), b.disband),
        );
        set(SEND_COLONY, b.colony);
        set(SEND_OUTPOST, b.outpost);
        set(SET_MIGRATION, b.migration);
    }
    (panel, list)
}

/// The planet's forces (`SystemForces_PlanetInfo_Panel`, `0x48f800`):
/// the viewer's ground units on it, its missile, beam and fighter bases
/// and the orbitals at it.
pub fn planet_forces_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    view: &SystemView,
) -> Option<ScreenContent> {
    planet_forces(state, viewer, (view.star, view.planet?))
}

/// The same for the planet at a star's orbit, for the combat scheduler's
/// SYSTEM VIEW too.
pub fn planet_forces(
    state: &GameState,
    viewer: Option<EmpireId>,
    (star, orbit): (usize, u8),
) -> Option<ScreenContent> {
    let (index, p) = planet_at(state, star, orbit)?;
    let mut c = ScreenContent::default();
    c.view.top.push("PlntInfo".into());
    let t = &mut c.view.texts;
    t.insert("PlntInfo".into(), planet_name(state, star, index));
    let units: usize = p
        .troops
        .iter()
        .filter(|f| Some(f.empire) == viewer)
        .map(|f| f.units.len())
        .sum();
    t.insert("GrdUnitR#2".into(), units.to_string());
    let bases = base_counts(p);
    for (rect, n) in ["MslBaseR", "BemBaseR", "FgtBaseR"].into_iter().zip(bases) {
        t.insert(format!("{rect}#2"), n.to_string());
    }
    // Orbitals: the holder's ships with orbital hulls at the planet.
    let orbitals = orbitals_at(state, p.owner, (star, p.orbit)).len();
    t.insert("OrbitalR#2".into(), orbitals.to_string());
    Some(c)
}

/// An empire's orbitals at a planet: its ships on an orbital hull there.
pub fn orbitals_at(
    state: &GameState,
    owner: Option<EmpireId>,
    (star, orbit): (usize, u8),
) -> Vec<moo3_core::ShipId> {
    let ships = state.fleets.ships.iter();
    ships
        .filter(|s| !s.gone && Some(s.owner) == owner && s.guards(star_id(star), orbit))
        .filter(|s| {
            let design = state.design(s.owner, s.design);
            design.is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::Orbital)
        })
        .map(|s| s.id)
        .collect()
}

/// A planet's missile, beam and fighter bases, by their buildings' names
/// (the original reads the planet's ` MisBase`, `FireBase` and `FightBas`
/// counts, `+0x78`).
pub fn base_counts(p: &moo3_sim::system::Planet) -> [usize; 3] {
    let count = |prefixes: &[&str]| {
        p.buildings
            .iter()
            .filter(|b| {
                let name = b.to_string();
                let name = name.trim();
                prefixes.iter().any(|x| name.starts_with(x))
            })
            .count()
    };
    [
        count(&["MisBase"]),
        count(&["BeamBase", "FireBase"]),
        count(&["FightBas", "SpaceBas"]),
    ]
}

/// A forces list in its box: two entries to a row. A row at the box's edge shows as much as fits.
#[derive(Debug, Clone, Copy)]
pub struct ForceRows {
    /// The box's corner and size, its scroll bar with it.
    pub at: [f32; 2],
    pub size: [f32; 2],
    /// How many entries, and where the bar is.
    pub n: usize,
    pub bar: Bar,
}

impl ForceRows {
    /// How the list fits its box.
    pub fn fit(&self) -> Fit {
        Fit::even(self.n.div_ceil(2), FORCE_STEP, self.size[1]).on_track(self.size[1] - 29.0)
    }

    /// The box's far corner, the scroll bar left out.
    pub fn end(&self) -> [f32; 2] {
        let bar = crate::screen::SCROLL_ARROW;
        [self.at[0] + self.size[0] - bar, self.at[1] + self.size[1]]
    }

    /// Where entry `k` goes.
    pub fn entry_at(&self, k: usize) -> [f32; 2] {
        [
            self.at[0] + (k % 2) as f32 * 80.0,
            self.at[1] + (k / 2) as f32 * FORCE_STEP - self.bar.above(self.fit()),
        ]
    }

    /// Which entry `q` is on, if any.
    pub fn under(&self, q: [f32; 2]) -> Option<usize> {
        let end = self.end();
        if q[0] < self.at[0] || q[1] < self.at[1] || q[0] >= end[0] || q[1] >= end[1] {
            return None;
        }
        let col = ((q[0] - self.at[0]) / 80.0) as usize;
        let row = ((q[1] - self.at[1] + self.bar.above(self.fit())) / FORCE_STEP) as usize;
        let k = row * 2 + col.min(1);
        (k < self.n).then_some(k)
    }

    /// The bar after a press on it; none off it.
    pub fn bar_pressed(&self, q: [f32; 2]) -> Option<Bar> {
        let end = self.end();
        let on = q[0] >= end[0]
            && q[0] < self.at[0] + self.size[0]
            && q[1] >= self.at[1]
            && q[1] < end[1];
        on.then(|| self.bar.press(q[1] - self.at[1], self.fit()))
    }
}

/// `image` in the colour `c`: the picture gives only how bright each pixel
/// is, and how solid (`0x747280`), in the original's 32 steps. A solid pixel
/// goes by its blue; any other by its red, green and blue ORed together, each
/// already times its alpha (`0x745ed0`), and is added to what is under it.
pub fn coloured(mut image: crate::image::Image, c: [u8; 3]) -> crate::image::Image {
    let c = c.map(|v| u32::from(v) >> 3);
    let byte = |step: u32| step * 255 / 31;
    for px in image.rgba.chunks_exact_mut(4) {
        let alpha = u32::from(px[3]);
        let lift = |v: u8| u32::from(v).saturating_add(4).min(255);
        let (level, solid) = if alpha >= 249 {
            (lift(px[2]) >> 3, 255)
        } else {
            let bits = px[..3].iter().fold(0, |b, &v| b | (lift(v) * alpha) >> 11);
            (bits + 1, ((alpha + 4) >> 3) * 255 / 32)
        };
        // A clear pixel keeps the colour: stretching mixes it with the next.
        if solid == 0 {
            px[..3].copy_from_slice(&c.map(|v| byte(v) as u8));
            px[3] = 0;
            continue;
        }
        let light = c.map(|v| byte(v * level / 32));
        // The window adds no more than the alpha lets through.
        let solid = light.into_iter().fold(solid, u32::max);
        for (to, v) in px.iter_mut().zip(light) {
            *to = ((v * 255 + solid / 2) / solid) as u8;
        }
        px[3] = solid as u8;
    }
    image
}

/// `image` in an empire's colour, as [`coloured`].
pub fn in_colour(image: crate::image::Image, c: [f32; 4]) -> crate::image::Image {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    coloured(image, [c[0], c[1], c[2]].map(byte))
}

/// The top-left `w` by `h` pixels of `image`.
pub fn cropped(image: crate::image::Image, w: u32, h: u32) -> crate::image::Image {
    let (w, h) = (w.min(image.width), h.min(image.height));
    if (w, h) == (image.width, image.height) {
        return image;
    }
    let mut out = crate::image::Image::new(w, h);
    for y in 0..h as usize {
        let from = y * image.width as usize * 4;
        let to = y * w as usize * 4;
        out.rgba[to..to + w as usize * 4].copy_from_slice(&image.rgba[from..from + w as usize * 4]);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Three empires and star 0 with planets, by orbit: 1 held by empire 1
    /// (or no one), 2 nobody's, 3 empire 2's.
    pub(crate) fn three_planets(mine: bool) -> GameState {
        use crate::main_screen::tests::planet;
        let mut s = crate::orders::tests::game();
        let me = mine.then_some(EmpireId(1));
        let f = |n, d| moo3_core::Fixed::from_ratio(n, d).unwrap();
        s.galaxy.systems[0] = Some(moo3_sim::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star: moo3_sim::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "M".into(),
                temperature: 2300,
                luminosity: moo3_core::Fixed::ONE,
                mass: f(14, 100),
                radius: f(983, 100),
                first_orbit: 1,
                age: 14100,
            },
            planets: vec![planet(1, me), planet(2, None), planet(3, Some(EmpireId(2)))],
        });
        s.fleets.task_forces.clear();
        s.fleets.ships.clear();
        s
    }

    /// QA at Drakka, Tarsin, Hapi and Alahain-B: with no planet picked SEND
    /// COLONY and SEND OUTPOST are as the last planet left them, or as
    /// FORCES opens; SET MIGRATION is grey.
    #[test]
    fn the_star_leaves_the_forces_buttons_as_they_are() {
        let me = Some(EmpireId(1));
        let names = Names::default();
        let lit = |s: &GameState, v: &SystemView| {
            let b = force_buttons(s, me, &names, v, &[]);
            [b.colony.1, b.outpost.1, b.migration.1]
        };
        let s = three_planets(true);
        let mut v = SystemView::open(&s, 0, me);
        assert_eq!(v.planet, Some(1));
        v.show_forces(true);
        v.pick_star(&s, me, &names, &[]);
        assert_eq!(lit(&s, &v), [false; 3], "after one's own");
        // A grey button asks for nothing.
        assert_eq!(v.press_force_button(&s, me, &names, &[], SEND_COLONY), None);
        assert_eq!(v.asks, None);
        // The star again changes nothing; SURVEY and back lays them anew.
        v.pick_star(&s, me, &names, &[]);
        assert_eq!(lit(&s, &v), [false; 3]);
        v.show_forces(false);
        v.show_forces(true);
        assert_eq!(lit(&s, &v), [true, true, false]);

        // A planet on the list keeps its CANCEL COLONY, which then asks.
        v.planet = Some(2);
        let sent = v.press_force_button(&s, me, &names, &[], SEND_COLONY);
        let queued = [sent.expect("a free planet")];
        v.pick_star(&s, me, &names, &queued);
        let b = force_buttons(&s, me, &names, &v, &queued);
        assert_eq!(b.colony, ("CANCEL COLONY".into(), true));
        assert_eq!(b.outpost, ("SEND OUTPOST".into(), true));
        v.press_force_button(&s, me, &names, &queued, SEND_OUTPOST);
        assert_eq!(v.asks, Some(SEND_OUTPOST));

        // None of one's own: nothing is picked as it opens. A hostile
        // empire's force there greys SEND COLONY alone.
        let mut s = three_planets(false);
        let mut v = SystemView::open(&s, 0, me);
        assert_eq!(v.planet, None);
        v.show_forces(true);
        assert_eq!(lit(&s, &v), [true, true, false]);
        let foe = crate::orders::tests::force(EmpireId(2), StarId(0));
        s.fleets.task_forces.push(foe);
        assert!(s.diplomacy.hostile(EmpireId(1), EmpireId(2)));
        assert_eq!(lit(&s, &v), [false, true, false]);
    }

    /// QA at Pinell: another empire's planet leaves OTHER FORCES grey, its
    /// task force lights it (`0x58b6e0`).
    #[test]
    fn other_forces_needs_a_force_there() {
        let me = Some(EmpireId(1));
        let mut s = three_planets(true);
        let v = SystemView::open(&s, 0, me);
        let grey = |s: &GameState| {
            let (panel, _) = forces_content(s, me, &Names::default(), &v, &[]);
            panel.view.buttons.get(OTHER_TAB) == Some(&3)
        };
        assert!(grey(&s));
        let theirs = crate::orders::tests::force(EmpireId(2), StarId(0));
        s.fleets.task_forces.push(theirs);
        assert!(!grey(&s));
    }

    /// FORCES opens on MY FORCES from the top with none picked, however it
    /// was left (`0x58b6e0`).
    #[test]
    fn forces_opens_anew() {
        let s = three_planets(true);
        let mut v = SystemView::open(&s, 0, Some(EmpireId(1)));
        v.show_forces(true);
        let opened = v.clone();
        let fit = crate::scroll_bar::Fit::new(100.0, 400.0);
        v.bar = v.bar.step(3, fit);
        v.picked = Some(Force::Ship(ShipId(0)));
        v.others = true;
        assert!(v.bar != opened.bar);
        v.show_forces(false);
        v.show_forces(true);
        assert_eq!(v, opened);
    }

    /// A picked task force with colony pods goes itself, is called back by a
    /// second press, and can be sent again, all in one turn.
    #[test]
    fn a_colony_task_force_is_sent_and_called_back() {
        use moo3_sim::fleet::{Design, HullKind, Ship};
        let me = EmpireId(1);
        let names = Names::default();
        let mut s = three_planets(true);
        let empire = s.empires.iter_mut().find(|e| e.id == me).unwrap();
        empire.designs = vec![Design {
            data: None,
            name: String::new(),
            kind: HullKind::Star,
            mission: moo3_sim::fleet::COLONY_TASK_FORCE.into(),
            warp_speed: moo3_core::Fixed::ONE,
            colony_pods: 1,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: moo3_core::Fixed::ZERO,
            cost: moo3_core::Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        }];
        let mut force = crate::orders::tests::force(me, StarId(0));
        force.rings.core.push(ShipId(0));
        let task_force = force.id;
        s.fleets.task_forces.push(force);
        s.fleets.ships.push(Ship {
            id: ShipId(0),
            owner: me,
            design: 0,
            star: StarId(0),
            task_force: Some(task_force),
            gone: false,
            regroup: 0,
            settle: None,
            orbit: None,
            people: None,
        });
        let mut v = SystemView::open(&s, 0, Some(me));
        v.show_forces(true);
        v.picked = Some(Force::TaskForce(task_force));
        v.planet = Some(2);
        let mut press = |s: &GameState, queued: &[Command]| {
            let words = force_buttons(s, Some(me), &names, &v, queued).colony;
            let mark = force_mark(s, Force::TaskForce(task_force), queued);
            let order = v.press_force_button(s, Some(me), &names, queued, SEND_COLONY);
            (words, mark.is_some(), order)
        };
        let send = Command::Colonize {
            task_force,
            star: StarId(0),
            orbit: 2,
        };
        let back = Command::CallBackSettlers { task_force };
        let create = ("CREATE COLONY".to_owned(), true);
        let cancel = ("CANCEL COLONY".to_owned(), true);
        let mut queued = Vec::new();
        assert_eq!(
            press(&s, &queued),
            (create.clone(), false, Some(send.clone()))
        );
        queued.push(send.clone());
        assert_eq!(
            press(&s, &queued),
            (cancel.clone(), true, Some(back.clone()))
        );
        queued.push(back.clone());
        assert_eq!(press(&s, &queued), (create.clone(), false, Some(send)));
        // Sent in an earlier turn.
        s.fleets.task_forces[0].colonize = Some((StarId(0), 2));
        assert_eq!(press(&s, &[]), (cancel, true, Some(back.clone())));
        assert_eq!(press(&s, std::slice::from_ref(&back)).0, create);
        assert!(!crate::main_screen::settling(&s, 0, 2, me, &[back]));
    }

    /// CREATE GROUND TRANSPORT and GO TO TASK FORCE CREATION need the
    /// capital or a Mobilization Center at the star, not planets or ships.
    #[test]
    fn forces_are_made_where_they_gather() {
        let mut s = three_planets(true);
        let me = EmpireId(1);
        s.fleets
            .task_forces
            .push(crate::orders::tests::force(me, StarId(0)));
        for e in &mut s.empires {
            (e.home, e.capital) = (None, None);
        }
        let names = Names::default();
        let v = SystemView::open(&s, 0, Some(me));
        let grey = |s: &GameState| {
            let (panel, _) = forces_content(s, Some(me), &names, &v, &[]);
            [TO_CREATION, GROUND_TRANSPORT].map(|b| panel.view.buttons.get(b) == Some(&3))
        };
        assert_eq!(grey(&s), [true; 2]);
        let system = s.galaxy.systems[0].as_mut().unwrap();
        let centre = moo3_sim::modifiers::Tag::new("MoblCent");
        system.planets[0].buildings.push(centre);
        assert_eq!(grey(&s), [false; 2]);
    }

    /// The star's box as QA saw the original's at Alahain-B.
    #[test]
    fn the_stars_box_has_its_class_and_units() {
        let me = Some(EmpireId(1));
        let names = Names::default();
        let s = three_planets(true);
        let mut v = SystemView::open(&s, 0, me);
        let shown = |v: &SystemView, network| star_content(&s, me, &names, v, &[], network);
        assert!(shown(&v, false).is_none(), "a planet is picked");
        v.planet = None;
        let c = shown(&v, false).unwrap();
        for (rect, words) in [
            ("SunClssR#2", "M8 V (Red Dwarf)"),
            ("SunTempR#2", "2300 deg K"),
            ("SunSizeR#2", "9.8 Solar Radii"),
            ("SunMassR#2", "0.1 Solar Masses"),
            ("SunAge_R#2", "14100 Million Years"),
        ] {
            assert_eq!(c.view.texts[rect], words);
        }
        // RENAME goes away in a network game.
        assert!(c.view.hide.is_empty());
        assert_eq!(shown(&v, true).unwrap().view.hide, [RENAME]);
    }

    /// A game started from the install's rules, or none without one.
    fn state() -> Option<GameState> {
        let s = crate::orders::tests::real_game();
        if s.is_none() {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        }
        s
    }

    /// Half the regions rounded up, the poorest ones, a half rounded up.
    #[test]
    fn ratings_average_the_poorer_half_of_the_regions() {
        // Alsafi II's minerals, 2 on five regions: 3, 2, 1, 3, 1.
        assert_eq!(lower_half(vec![3, 2, 1, 3, 1]), 1);
        assert_eq!(lower_half(vec![4, 1, 2, 9]), 2);
        assert_eq!(lower_half(vec![6]), 6);
        assert_eq!(lower_half(Vec::new()), 0);
    }

    #[test]
    fn races_are_named_from_the_originals_strings() {
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::strings::StringTable::parse_str(
            "wsTest.txt",
            "\\!RACE0\r\n\\-Human\r\n\\-Evon\r\n\r\n\\*RACE_080 Darlok\r\n\\*RACE_190 Antaran\r\n",
        ));
        let names = Names {
            strings,
            ..Names::default()
        };
        let name = |species, race| race_name(&names, species, race);
        assert_eq!(name(0, 1).as_deref(), Some("Evon"));
        assert_eq!(name(8, 0).as_deref(), Some("Darlok"));
        assert_eq!(name(19, 0).as_deref(), Some("Antaran"));
        assert_eq!(name(0, 2), None);
        assert_eq!(name(19, 1), None);
    }

    /// The New Orions are "Antaran" from the install's strings and, when
    /// there are none, from the port's own word.
    #[test]
    fn the_new_orions_are_antaran() {
        let Some(mut s) = state() else {
            return;
        };
        let install = moo3_data::Install::from_env().unwrap().unwrap();
        let strings = install.strings("English").unwrap();
        let real = Names {
            strings,
            ..Names::default()
        };
        assert_eq!(race_name(&real, 19, 0).as_deref(), Some("Antaran"));
        assert_eq!(race_name(&real, 6, 0).as_deref(), Some("Klackon"));
        let id = EmpireId(2);
        let first = empire_race(&s, &real, id).unwrap();
        s.empires.iter_mut().find(|e| e.id == id).unwrap().race = moo3_sim::empire::ELDER_RACE;
        for names in [&real, &Names::default()] {
            assert_eq!(empire_race(&s, names, id).as_deref(), Some("Antaran"));
        }
        assert_ne!(first, "Antaran");
    }

    fn home(s: &GameState) -> (EmpireId, usize) {
        let me = EmpireId(1);
        (me, s.empire(me).unwrap().home.unwrap().0 as usize)
    }

    #[test]
    fn opens_on_survey_with_the_players_planet_picked() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let v = SystemView::open(&s, star, Some(me));
        assert!(!v.forces);
        let p = v.planet.expect("a planet of the player's is picked");
        let (_, planet) = planet_at(&s, star, p).unwrap();
        assert_eq!(planet.owner, Some(me));
        // Another empire's home: none of the player's, nothing picked.
        let other = s
            .empires
            .iter()
            .find(|e| e.alive && e.id.0 > 0 && e.id != me)
            .and_then(|e| e.home)
            .unwrap();
        assert_eq!(
            SystemView::open(&s, other.0 as usize, Some(me)).planet,
            None
        );
    }

    /// The original opens on the empire's main planet in the system
    /// (`0x491f80`), here its first there, not its innermost.
    #[test]
    fn opens_on_the_main_planet_on_the_turn_200_save() {
        let Some((s, me, _)) = crate::main_screen::tests::turn_200() else {
            return;
        };
        let opens = |name: &str| {
            let star = s.galaxy.names.iter().position(|n| n == name).unwrap();
            let orbit = SystemView::open(&s, star, Some(me)).planet.unwrap();
            let (i, _) = planet_at(&s, star, orbit).unwrap();
            crate::main_screen::planet_name(&s, star, i)
        };
        assert_eq!(
            ["Drakka", "Tania"].map(opens),
            ["Drakka V".to_owned(), "Tania IV".to_owned()]
        );
    }

    /// A ring has its holder's colour whether or not the viewer has met it
    /// or seen the planet (`0x492190` asks neither), and the Guardian's
    /// (slot 32) is white.
    #[test]
    fn a_rings_colour_goes_by_the_true_holder() {
        let (me, them) = (EmpireId(1), EmpireId(2));
        let mut s = three_planets(true);
        s.fog.explored[0] |= 1 << me.0;
        let third = &s.galaxy.systems[0].as_ref().unwrap().planets[2];
        assert!(moo3_sim::fog::scan(third, me) < moo3_sim::fog::Scan::Surface);
        let theirs = crate::scene::empire_color(&s, them);
        let theirs = [0, 1, 2].map(|k| (theirs[k] * 255.0).round() as u8);
        let spots = orbit_spots(&s, 0, Some(me));
        assert_eq!(spots[2].owner, Some(them));
        assert_eq!(orbit_colour(&s, &spots[2]), theirs);
        assert_eq!(orbit_colour(&s, &spots[1]), [255; 3]);

        let planets = &mut s.galaxy.systems[0].as_mut().unwrap().planets;
        planets[1].owner = Some(moo3_sim::guardian::GUARDIAN);
        let spots = orbit_spots(&s, 0, Some(me));
        assert_eq!(orbit_colour(&s, &spots[1]), [255; 3]);
    }

    /// In 1.3 a ring and a name tell only of a planet the viewer has found:
    /// white and as it is written until then.
    #[test]
    fn a_ring_in_1_3_tells_only_of_planets_found() {
        let (me, them) = (EmpireId(1), EmpireId(2));
        let mut s = three_planets(true);
        s.fog.explored[0] |= 1 << me.0;
        // The second planet has empire 2's outpost alone.
        let region = &mut s.galaxy.systems[0].as_mut().unwrap().planets[1]
            .body
            .regions[0];
        region.population = moo3_core::Fixed::ONE;
        region.holder = Some(them);
        let spots = |s: &GameState, who| {
            let spots = orbit_spots(s, 0, who).into_iter();
            spots.map(|x| (x.owner, x.name)).collect::<Vec<_>>()
        };
        let old = spots(&s, Some(me));
        s.edition = moo3_sim::Edition::V1_3;
        let new = spots(&s, Some(me));
        assert_eq!(new[0], old[0], "the viewer's own");
        assert_eq!((old[1].0, old[2].0), (Some(them), Some(them)));
        assert_eq!((new[1].0, new[2].0), (None, None));
        assert_eq!(old[1].1, new[1].1.to_ascii_lowercase());
        assert_eq!(spots(&s, None), old, "someone who only watches");
        // Once scanned it is as in the original.
        s.fog.explored[0] = 0;
        let GameState { fog, galaxy, .. } = &mut s;
        assert!(fog.explore(galaxy, me, star_id(0)));
        assert_eq!(spots(&s, Some(me)), old);
    }

    /// OTHER FORCES in 1.3 lists only what the viewer sees: a task force by
    /// the last scan, system ships where the viewer is or its scan reaches.
    #[test]
    fn other_forces_in_1_3_are_those_seen() {
        let (me, them) = (EmpireId(1), EmpireId(2));
        let mut s = three_planets(false);
        let mut tf = crate::orders::tests::force(them, star_id(0));
        tf.id = moo3_core::TaskForceId(0);
        s.fleets.task_forces.push(tf);
        s.fleets.ships.push(moo3_sim::fleet::Ship {
            id: ShipId(0),
            owner: them,
            design: 0,
            star: star_id(0),
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            orbit: None,
            people: None,
        });
        let e = s.empires.iter_mut().find(|e| e.id == them).unwrap();
        e.designs = vec![moo3_sim::fleet::Design {
            data: None,
            name: String::new(),
            kind: moo3_sim::fleet::HullKind::System,
            mission: 0,
            warp_speed: moo3_core::Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: moo3_core::Fixed::ZERO,
            cost: moo3_core::Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        }];
        s.fleets.seen = vec![1 << them.0];
        let n = |s: &GameState, who| forces(s, 0, who, true).len();
        assert_eq!(n(&s, Some(me)), 2, "the original lists all");
        s.edition = moo3_sim::Edition::V1_3;
        assert_eq!(n(&s, Some(me)), 0);
        assert!(!others_here(&s, 0, Some(me)));
        assert_eq!(forces(&s, 0, Some(them), false).len(), 2, "one's own");
        // The scan saw the task force.
        s.fleets.seen = vec![1 << them.0 | 1 << me.0];
        let task_force = Force::TaskForce(moo3_core::TaskForceId(0));
        assert_eq!(forces(&s, 0, Some(me), true), [task_force]);
        // A colony of one's own there sees the system ship.
        s.galaxy.systems[0].as_mut().unwrap().planets[1].owner = Some(me);
        assert_eq!(n(&s, Some(me)), 2);
    }

    /// People on a planet nobody owns give it their colour too, unseen or
    /// not; several are grey, unless the viewer is one of them.
    #[test]
    fn settlers_colour_a_ring_unseen() {
        let me = EmpireId(1);
        let mut s = three_planets(true);
        s.fog.explored[0] |= 1 << me.0;
        let mut held = |who: [Option<EmpireId>; 2]| {
            let p = &mut s.galaxy.systems[0].as_mut().unwrap().planets[1];
            let mut region = p.body.regions[0].clone();
            region.population = moo3_core::Fixed::ONE;
            p.body.regions = who
                .map(|holder| moo3_sim::system::Region {
                    holder,
                    ..region.clone()
                })
                .to_vec();
            let spot = orbit_spots(&s, 0, Some(me)).remove(1);
            (spot.owner, spot.contested)
        };
        let [a, b, mine] = [2, 3, 1].map(|e| Some(EmpireId(e)));
        assert_eq!(held([a, None]), (a, false));
        assert_eq!(held([a, b]), (None, true));
        assert_eq!(held([a, mine]), (mine, false));
    }

    /// A planet nobody has people on is white (`0x492190`, the map's
    /// colour 6), not the grey of a contested one.
    #[test]
    fn an_unheld_planets_ring_is_white() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let mut spot = orbit_spots(&s, star, Some(me)).remove(0);
        (spot.owner, spot.contested) = (None, false);
        assert_eq!(orbit_colour(&s, &spot), [255; 3]);
        spot.contested = true;
        assert_eq!(orbit_colour(&s, &spot), [123; 3]);
    }

    /// The save's Achird V has a splinter colony already found: its name
    /// is gone, and so are the mark and the word.
    #[test]
    fn specials_without_a_name_do_not_show() {
        use moo3_sim::specials::{name_tag, Class, Extra, Special};
        let Some(mut s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let orbit = SystemView::open(&s, star, Some(me)).planet.unwrap();
        let special = |name: &str, removed: u8| Special {
            class: Class::Generic,
            name: name_tag(name),
            description: name_tag(""),
            guard: 0,
            durable: 50,
            outreach: 0,
            effect: Vec::new(),
            discover: Vec::new(),
            flags: [1, removed],
            extra: Extra::None,
        };
        let names = Names::default();
        let mut shown = |regional: Option<Special>, own: Vec<Special>| {
            let system = s.galaxy.systems[star].as_mut().unwrap();
            let p = system.planets.iter_mut().find(|p| p.orbit == orbit);
            let p = p.unwrap();
            for r in &mut p.body.regions {
                r.specials.clear();
            }
            p.body.regions[0].specials.extend(regional);
            p.specials = own;
            let words = specials(p, &names);
            let marks = orbit_marks(&s, star, orbit, Some(me), &[]);
            (marks.contains(&OrbitMark::Picture("Icon_PlanSpec")), words)
        };
        let nothing = (false, none(&names));
        assert_eq!(shown(None, vec![]), nothing);
        assert_eq!(shown(None, vec![special("", 0)]), nothing);
        // One paid off this turn is forgotten at once.
        assert_eq!(shown(Some(special("spVolc", 1)), vec![]), nothing);
        let volcano = (true, "spVolc".to_owned());
        assert_eq!(
            shown(Some(special("spVolc", 0)), vec![special("", 0)]),
            volcano
        );
        // A region's comes before the planet's own.
        assert_eq!(
            shown(Some(special("spVolc", 0)), vec![special("spBtlDm", 0)]).1,
            "spVolc,/pspBtlDm"
        );
        // A ruin run dry keeps its name.
        let mut ruin = special("spRuin4", 1);
        ruin.class = Class::Ruins;
        assert_eq!(shown(Some(ruin), vec![]), (true, "spRuin4".to_owned()));
    }

    #[test]
    fn moons_keep_clear_on_their_planets_ring() {
        let r = ring_radius(3);
        let wide = [22.0, 10.0, 10.0, 13.0];
        let at = moon_places(AREA_SIZE, r, wide[0], &wide[1..]);
        let (sin, cos) = planet_angle(AREA_SIZE).sin_cos();
        let mut all = vec![[r * cos, r * sin]];
        all.extend(&at);
        for (i, a) in all.iter().enumerate() {
            assert!((a[0].hypot(a[1]) - r).abs() < 0.01);
            for (j, b) in all.iter().enumerate().skip(i + 1) {
                let room = (wide[i] + wide[j]) / 2.0;
                let clear = |k: usize| (a[k] - b[k]).abs() >= room;
                assert!(clear(0) || clear(1), "{i} {j}");
            }
        }
        // Up the ring first.
        assert!(at[0][1] < all[0][1]);
        // Many moons run past the top edge and on below the planet.
        let many = moon_places(AREA_SIZE, ring_radius(1), 83.0, &[40.0; 4]);
        assert!(many.iter().any(|m| m[1] > ring_radius(1) * sin));
    }

    #[test]
    fn a_star_is_renamed_from_its_panel() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let named = |typed: &str| rename_order(&s, star, typed, &[]);
        let order = named(" new sol ").unwrap();
        assert_eq!(
            order,
            Command::SetStarName {
                star: star_id(star),
                name: "New sol".into()
            }
        );
        assert_eq!(star_name(&s, star, &[order]), "New sol");
        assert_eq!(named("  "), None);
        assert_eq!(named(&s.galaxy.names[star]), None);
        // Only with a planet there, and in no network game.
        let names = Names::default();
        let hidden = |star, network| {
            let mut view = SystemView::open(&s, star, Some(me));
            view.planet = None;
            let (_, c) = survey_content(&s, Some(me), &names, &view, &[], network).unwrap();
            c.view.hide.iter().any(|h| h == RENAME)
        };
        assert!(!hidden(star, false));
        assert!(hidden(star, true));
        let theirs = s.empires.iter().filter(|e| e.alive && e.id != me);
        let other = theirs.filter_map(|e| e.home).find(|h| h.0 as usize != star);
        assert!(hidden(other.unwrap().0 as usize, false));
    }

    #[test]
    fn planets_lie_on_their_rings_and_take_clicks() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let spots = orbit_spots(&s, star, Some(me));
        assert!(!spots.is_empty());
        let n = s.galaxy.systems[star].as_ref().unwrap().planets.len();
        assert_eq!(spots.len(), n);
        for w in spots.windows(2) {
            // Further orbits are further out.
            assert!(w[1].centre[0] >= w[0].centre[0]);
            assert!(w[1].ring > w[0].ring);
        }
        let first = &spots[0];
        assert_eq!(planet_under(&spots, first.centre), Some(first.orbit));
        assert_eq!(planet_under(&spots, [0.0, 0.0]), None);
        assert!(on_star([STAR_AT[0] + 10.0, STAR_AT[1] + 10.0]));
        // The home planet's name and holder.
        assert!(spots.iter().any(|p| p.owner == Some(me)));
    }

    #[test]
    fn survey_fills_the_planets_figures() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let names = Names::default();
        let v = SystemView::open(&s, star, Some(me));
        let (layout, c) = survey_content(&s, Some(me), &names, &v, &[], false).unwrap();
        assert_eq!(layout, PLANET_INFO);
        let t = &c.view.texts;
        for k in [
            "PlntInfo",
            "DesirabR#2",
            "PopulatR#2",
            "DomPopuR#2",
            "MinrRchR#2",
            "GrosIncR#2",
            "PlntSzeR#2",
            "PlntGrvR#2",
            "AvgFertR#2",
            "SpecialR#2",
            "SYrdCapR#2",
        ] {
            assert!(t.contains_key(k), "{k} missing");
        }
        // Population now and at most, each times 1000.
        assert!(t["PopulatR#2"].contains(" / "));
        // The star's own panel with nothing picked.
        let sun = SystemView { planet: None, ..v };
        let (layout, c) = survey_content(&s, Some(me), &names, &sun, &[], false).unwrap();
        assert_eq!(layout, SUN_INFO);
        assert!(c.view.texts["SunTempR#2"].ends_with(" deg K"));
    }

    /// QA read these off the original on the save just loaded (row 7.14):
    /// the most people on a planet nobody owns leaves out what the player's
    /// technologies add, on its moons too (`0x48ea50` asks for the planet's
    /// owner).
    #[test]
    fn survey_most_people_match_the_original_on_the_turn_200_save() {
        let Some((state, me, names)) = crate::main_screen::tests::turn_200() else {
            return;
        };
        let at = |name: &str| {
            let star = state.galaxy.names.iter().position(|n| n == name);
            let star = star.expect("the star");
            (star, state.galaxy.systems[star].as_ref().unwrap())
        };
        // The last is the Muror's: with no limit remembered in the save, all
        // its regions go by the player's species at first (QA 321).
        let seen = [
            ("Drakka I", "0 / 31029"),
            ("Drakka II", "0 / 9760"),
            ("Drakka V", "37833 / 41868"),
            ("Alahain-B I", "18759 / 66020"),
        ];
        let port = seen.map(|(name, _)| {
            let (star, system) = at(name.rsplit_once(' ').unwrap().0);
            let mut planets = system.planets.iter().enumerate();
            let p = planets.find(|(i, _)| planet_name(&state, star, *i) == name);
            let mut view = SystemView::open(&state, star, Some(me));
            view.planet = Some(p.expect(name).1.orbit);
            let (_, c) = survey_content(&state, Some(me), &names, &view, &[], false).unwrap();
            (name, c.view.texts["PopulatR#2"].clone())
        });
        assert_eq!(port, seen.map(|(name, most)| (name, most.to_owned())));
        // The Guardian is no empire, so its planets go by the same people.
        let mut p = at("Drakka").1.planets[0].clone();
        p.owner = Some(moo3_sim::guardian::GUARDIAN);
        let own = Some(state.races.as_ref().unwrap().race(1).unwrap().race.species as u8);
        assert!(state.survey_room(&p, me, own, false) > moo3_core::Fixed::ZERO);
    }

    #[test]
    fn a_force_names_where_its_route_ends() {
        let mut s = crate::orders::tests::game();
        let me = EmpireId(1);
        let id = moo3_core::TaskForceId(0);
        let mut t = crate::orders::tests::force(me, StarId(0));
        t.travel = Some(moo3_sim::travel::Leg {
            to: StarId(1),
            progress: moo3_core::Fixed::from_int(2),
            total: moo3_core::Fixed::from_int(4),
        });
        s.fleets.task_forces = vec![t].into();
        s.galaxy.names = ["Drakka", "Keoan", "Pinell"].map(String::from).to_vec();
        let names = Names::default();
        let details = |s: &GameState, who, queued: &[Command]| {
            force_details(s, Some(who), &names, Force::TaskForce(id), 0, queued).unwrap()
        };
        // A star not explored yet has no name.
        assert!(details(&s, me, &[]).ends_with("Destination: Unexplored"));
        for star in 0..3 {
            s.fog.explore(&mut s.galaxy, me, StarId(star));
        }
        assert!(details(&s, me, &[]).ends_with("Destination: Keoan"));
        // Another's is not known, and a route goes on to its last star.
        assert!(details(&s, EmpireId(0), &[]).ends_with("Unknown"));
        s.fleets.task_forces[0].route = vec![StarId(2)];
        assert!(details(&s, me, &[]).ends_with("Destination: Pinell"));
        // At the star on show with nowhere to go it has none, and this
        // turn's orders count at once.
        s.fleets.task_forces[0].route.clear();
        s.fleets.task_forces[0].travel = None;
        assert!(details(&s, me, &[]).ends_with("Destination: None"));
        let goes = Command::AddWaypoint {
            task_force: id,
            star: Some(StarId(2)),
        };
        assert!(details(&s, me, &[goes]).ends_with("Destination: Pinell"));
    }

    /// CREATE COLONY and CANCEL COLONY change the picked force's destination
    /// at once (QA, play30: it stayed "None").
    #[test]
    fn a_force_sent_to_settle_names_the_planet() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let names = Names::default();
        let pods = |id: &TaskForceId| {
            let t = s.fleets.task_forces.iter().find(|t| t.id == *id).unwrap();
            t.rings.core.iter().any(|x| {
                let ship = &s.fleets.ships[x.0 as usize];
                s.empire(me).unwrap().designs[usize::from(ship.design)].colony_pods > 0
            })
        };
        let forces = forces(&s, star, Some(me), false);
        let mut all = forces.iter().filter_map(|f| match f {
            Force::TaskForce(id) => Some(*id),
            Force::Ship(_) => None,
        });
        let system = s.galaxy.systems[star].as_ref().unwrap();
        let free = system.planets.iter().position(|p| p.owner.is_none());
        let (id, index) = (all.find(pods).unwrap(), free.unwrap());
        let mut v = SystemView::open(&s, star, Some(me));
        v.forces = true;
        v.picked = Some(Force::TaskForce(id));
        v.planet = Some(system.planets[index].orbit);
        let says = |q: &[Command]| {
            let list = forces_content(&s, Some(me), &names, &v, q).1;
            list.view.texts[FORCE_INFO].clone()
        };
        assert!(says(&[]).ends_with("Destination: None"));
        let press = |q: &[Command]| button_order(&s, Some(me), &names, &v, q, SEND_COLONY);
        let mut queued = vec![press(&[]).unwrap()];
        let planet = planet_name(&s, star, index);
        assert!(says(&queued).ends_with(&format!("Destination: {planet}")));
        queued.push(press(&queued).unwrap());
        assert!(says(&queued).ends_with("Destination: None"));
    }

    #[test]
    fn forces_list_the_players_own_and_disband_orders() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let names = Names::default();
        let mine = forces(&s, star, Some(me), false);
        assert!(!mine.is_empty(), "a home system starts with ships");
        let theirs = forces(&s, star, Some(me), true);
        assert!(theirs.iter().all(|f| !mine.contains(f)));
        let mut v = SystemView::open(&s, star, Some(me));
        v.forces = true;
        // The first button's words go by what is picked and marked
        // (`0x589b60`).
        let says = |v: &SystemView, q: &[Command]| {
            let list = forces_content(&s, Some(me), &names, v, q).1;
            list.view.texts[DISBAND].clone()
        };
        assert_eq!(says(&v, &[]), "DISBAND SELECTED TASK FORCE");
        // Nothing picked: DISBAND is greyed and gives no order.
        assert_eq!(button_order(&s, Some(me), &names, &v, &[], DISBAND), None);
        let tf = mine.iter().find_map(|f| match f {
            Force::TaskForce(id) => Some(*id),
            Force::Ship(_) => None,
        });
        if let Some(id) = tf {
            v.picked = Some(Force::TaskForce(id));
            assert_eq!(
                button_order(&s, Some(me), &names, &v, &[], DISBAND),
                Some(Command::DisbandTaskForce { task_force: id })
            );
            let queued = [Command::DisbandTaskForce { task_force: id }];
            assert_eq!(
                force_mark(&s, Force::TaskForce(id), &queued),
                Some("pic_tfdisbanded")
            );
            assert_eq!(
                button_order(&s, Some(me), &names, &v, &queued, DISBAND),
                Some(Command::KeepTaskForce { task_force: id }),
                "the second press takes it back"
            );
            assert_eq!(says(&v, &[]), "DISBAND SELECTED TASK FORCE");
            assert_eq!(says(&v, &queued), "CANCEL TASK FORCE DISBAND");
            let details =
                force_details(&s, Some(me), &names, Force::TaskForce(id), star, &[]).unwrap();
            assert!(details.starts_with("Name: "));
        }
        // A system ship is marked to be scrapped, and unmarked.
        if let Some(f @ Force::Ship(id)) = mine.iter().find(|f| matches!(f, Force::Ship(_))) {
            v.picked = Some(*f);
            let order = |q: &[Command]| button_order(&s, Some(me), &names, &v, q, DISBAND);
            let scraps = |on| {
                let ships = vec![*id];
                Some(Command::ScrapShips { ships, on })
            };
            assert_eq!(order(&[]), scraps(true));
            let queued = [scraps(true).unwrap()];
            assert_eq!(force_mark(&s, *f, &queued), Some("pic_tfdisbanded"));
            assert_eq!(order(&queued), scraps(false));
            assert_eq!(says(&v, &[]), "SCRAP SELECTED SYSTEM SHIP");
            assert_eq!(says(&v, &queued), "CANCEL SYSTEM SHIP SCRAP");
            v.picked = None;
        }
        for f in &mine {
            assert!(force_pictures(&s, *f).is_some());
        }
        // The player's own planet: no colony or outpost to send there.
        let b = force_buttons(&s, Some(me), &names, &v, &[]);
        assert!(!b.colony.1 && !b.outpost.1);
        assert_eq!(
            button_order(&s, Some(me), &names, &v, &[], SEND_COLONY),
            None
        );
        // With none picked SEND COLONY asks for one, and the next picked
        // gets the order; the player's own gets none.
        let mut asking = SystemView {
            planet: None,
            ..v.clone()
        };
        assert!(force_buttons(&s, Some(me), &names, &asking, &[]).colony.1);
        let press =
            |v: &mut SystemView| v.press_force_button(&s, Some(me), &names, &[], SEND_COLONY);
        assert_eq!(press(&mut asking), None);
        let words = asking.prompt(&names).unwrap();
        assert!(words.contains("COLONIZE"), "{words}");
        let own = v.planet.unwrap();
        let answer = asking.answer(&s, Some(me), &names, &[], own);
        assert_eq!((answer, asking.planet), (Some(None), Some(own)));
        assert_eq!(asking.prompt(&names), None);
        let system = s.galaxy.systems[star].as_ref().unwrap();
        let free = system.planets.iter().find(|p| p.owner.is_none());
        if let Some(free) = free.map(|p| p.orbit) {
            asking.planet = None;
            press(&mut asking);
            let order = asking.answer(&s, Some(me), &names, &[], free).unwrap();
            assert!(order.is_some(), "a planet nobody owns");
        }
        let (panel, list) = forces_content(&s, Some(me), &names, &v, &[]);
        assert_eq!(
            panel.view.texts["TFSystmR"],
            format!("TASK FORCES - {}", s.galaxy.names[star])
        );
        // Their greyed picture and words.
        for b in [SEND_COLONY, SEND_OUTPOST] {
            assert_eq!(list.view.buttons.get(b), Some(&3), "{b}");
        }
        // Orbitals are their planet's, not the system's (`0x6dc4b0`).
        let mut s = s;
        let ship = mine.iter().find_map(|f| match f {
            Force::Ship(id) => Some(*id),
            Force::TaskForce(_) => None,
        });
        if let Some(id) = ship {
            let one = s.fleets.ships[id.0 as usize].clone();
            let empire = s.empires.iter_mut().find(|e| e.id == me).unwrap();
            empire.designs[usize::from(one.design)].kind = moo3_sim::fleet::HullKind::Orbital;
            assert!(!forces(&s, star, Some(me), false).contains(&Force::Ship(id)));
        }
    }

    #[test]
    fn planet_forces_count_the_players_units() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let v = SystemView::open(&s, star, Some(me));
        let c = planet_forces_content(&s, Some(me), &v).unwrap();
        for k in [
            "GrdUnitR#2",
            "MslBaseR#2",
            "BemBaseR#2",
            "FgtBaseR#2",
            "OrbitalR#2",
        ] {
            assert!(c.view.texts[k].parse::<usize>().is_ok(), "{k}");
        }
    }

    /// Every empire's pictures go by its species, which for all but the
    /// Humanoids and the Insectoids is not its race's place on the race
    /// selection screen. QA saw Trghugu's (Silicoid) ship on the map.
    #[test]
    fn an_empires_pictures_go_by_its_species_on_turn_200() {
        let Some((s, ..)) = crate::main_screen::tests::turn_200() else {
            return;
        };
        let mut seen = 0;
        for e in &s.empires {
            let race = s.races.as_deref().unwrap().race_for(e.id, e.race);
            let Some(at) = race.and_then(|r| usize::try_from(r.race.species).ok()) else {
                continue;
            };
            if at >= 8 {
                assert_eq!(species_of(&s, e.id), None);
                continue;
            }
            let icon = crate::planet_screen::FAMILIES[at];
            let nav = nav_icon(&s, e.id).unwrap();
            assert_eq!(nav, format!("{icon}NavIcon"), "{}", e.name);
            assert_eq!(crate::planet_screen::family_of(&s, e.id), at);
            seen += 1;
        }
        assert!(seen > 5);
        let them = s.empires.iter().find(|e| e.name == "Trghugu").unwrap().id;
        assert_eq!(nav_icon(&s, them), Some("GeoNavIcon"));
        let mut all = s.fleets.task_forces.iter();
        let t = all.find(|t| t.owner == them).unwrap();
        let (formation, _) = force_pictures(&s, Force::TaskForce(t.id)).unwrap();
        assert!(formation.starts_with("Geo"), "{formation}");
    }

    /// The colour `image`'s first pixel leaves on black, in the original's
    /// 32 steps.
    fn on_black(image: &crate::image::Image) -> [u32; 3] {
        let p = &image.rgba;
        [p[0], p[1], p[2]].map(|v| (u32::from(v) * u32::from(p[3]) * 31 + 32512) / 65025)
    }

    fn dot(rgba: [u8; 4], c: [u8; 3]) -> crate::image::Image {
        let mut image = crate::image::Image::new(1, 1);
        image.rgba = rgba.to_vec();
        coloured(image, c)
    }

    /// The arrow on a map ship is in its owner's colour, whatever the
    /// picture's own is: 22 of 31 blue for the Klackons' in QA's picture.
    #[test]
    fn a_coloured_picture_gives_only_how_bright_it_is() {
        let arrow = dot([59, 133, 184, 255], [0, 0, 255]);
        assert_eq!((on_black(&arrow), arrow.rgba[3]), ([0, 0, 22], 255));
        // A white flag in a colour is that colour, one step down.
        let flag = dot([255; 4], [255, 0, 181]);
        assert_eq!(on_black(&flag), [30, 0, 21]);
    }

    /// The frame of a base that is not the player's (`ico_TFframe_base`,
    /// see-through teal) is light grey: the two shades QA's picture of the
    /// original has, 15 inside and 14 along its edge. What lies under it
    /// shows as through the picture itself.
    #[test]
    fn another_empires_frame_is_light_grey() {
        for (alpha, shade) in [(179, 15), (149, 15), (176, 14)] {
            let frame = dot([110, 203, 250, alpha], [123; 3]);
            assert_eq!(on_black(&frame), [shade; 3], "{alpha}");
            assert!(frame.rgba[3].abs_diff(alpha) <= 5, "{alpha}");
        }
    }

    /// A clear pixel stays clear, and keeps the colour so that a stretched
    /// picture gets no dark edge.
    #[test]
    fn a_coloured_picture_keeps_its_clear_parts() {
        assert_eq!(dot([255, 255, 255, 0], [0, 0, 255]).rgba, [0, 0, 255, 0]);
    }

    #[test]
    fn list_entries_go_two_to_a_row() {
        let list = |n, bar| ForceRows {
            at: [10.0, 20.0],
            size: [174.0, 155.0],
            n,
            bar,
        };
        let top = Bar::default();
        assert_eq!(list(4, top).entry_at(0), [10.0, 20.0]);
        assert_eq!(list(4, top).entry_at(3), [90.0, 99.0]);
        assert_eq!(list(4, top).under([95.0, 100.0]), Some(3));
        assert_eq!(list(3, top).under([95.0, 100.0]), None);
        assert!(list(2, top).fit().fits());
        // Two rows are three pixels taller than the box, and an arrow goes
        // to their end; of seven it moves 398 by 5 of 90.
        let arrow = [180.0, 170.0];
        let down = |n| list(n, top).bar_pressed(arrow).unwrap();
        let then = |n| ForceRows {
            bar: down(n),
            ..list(n, top)
        };
        assert_eq!(then(4).entry_at(2), [10.0, 96.0]);
        assert_eq!(then(14).entry_at(0), [10.0, 20.0 - 22.0]);
        assert_eq!(then(14).under([95.0, 80.0]), Some(3));
        assert_eq!(list(4, top).bar_pressed([95.0, 170.0]), None);
        assert_eq!(target_picture(3, 0.0), "target_sysSML0001");
        assert_eq!(target_picture(4, 0.1), "target_sysMED0004");
        assert_eq!(target_picture(9, 0.46), "target_sysLRG0001");
        assert_eq!(
            [0, 1, 5, 12, 13].map(planet_diameter),
            [8.0, 8.0, 22.0, 83.0, 8.0]
        );
        assert_eq!(ring_picture(3), "orbitring03");
    }
}
