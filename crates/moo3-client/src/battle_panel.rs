//! The command panel under a space battle (`SpaceCombatScreen2`): the
//! five orders for the task forces picked, the general retreat, the first
//! twelve picked as pictures, and a box about the one clicked there. A
//! click on its heading bar puts it away (`SpaceCombatScreen`) and brings
//! it back, as the CONTROL SHELF option sets it. The buttons' callbacks
//! are `0x4d73d0` to `0x4d7550`; see "The battle view" in
//! `docs/reverse-engineering/combat-and-columns.md`.

use std::collections::HashMap;

use moo3_data::layout::Layout;
use moo3_data::Strings;
use moo3_sim::GameState;

use crate::battle_view::{health_colour, Aim, Party, View as Battle};
use crate::image::{Image, Placed};
use crate::screen::{self, Painter, View};
use crate::task_force_window::MISSIONS;

const UP: &str = "SpaceCombatScreen2";
const DOWN: &str = "SpaceCombatScreen";
const TILE: &str = "SpaceCombat_TaskForce_Template";
const TILE_RECT: &str = "TFrcRect";
const FORCE_BOX: &str = "SpaceCombat_TaskForceInfo_Panel";
const PLANET_BOX: &str = "SpaceCombat_PlanetInfo_Panel";
/// The countdown and the words at the end.
const TIMER: &str = "timer";
const RESULTS: &str = "results";
/// The countdown is red and pulses for its last seconds.
const HURRY: u32 = 10;
/// Its colours (`0x4d9d80`).
const TICKING: [u8; 3] = [123; 3];
const HURRIED: [u8; 3] = [255, 0, 0];

/// The game's layouts, by name in small letters.
pub type Layouts = HashMap<String, Layout>;

fn find<'a>(all: &'a Layouts, name: &str) -> Option<&'a Layout> {
    all.get(&name.to_ascii_lowercase())
}

/// Where the panel starts, in layout pixels from the top.
const TOP: f32 = 464.0;
/// The general retreat, which no key types.
pub const GENERAL_RETREAT: char = '\0';
/// The buttons, and the keys they stand for (the labels' letters in
/// brackets).
pub const BUTTONS: [(&str, char); 6] = [
    ("TFCMoveR", 'm'),
    ("TFCAttkR", 'a'),
    ("TFCFollR", 'p'),
    ("TFCHaltR", 'h'),
    ("TFCRetrR", 'r'),
    ("TFCGRetR", GENERAL_RETREAT),
];
/// What each of [`BUTTONS`] does, in words (`wsSpaceCombat.txt`). The other
/// help its rect names (`HTSCMOVE` and the like) was not seen in the original.
const HELPS: [&str; BUTTONS.len()] = [
    "SPBDMOVE", "SPBDATTK", "SPBDFOLL", "SPBDHALT", "SPBDRETR", "SPBDGRET",
];
const LIST: &str = "TFrcList";
const INFO: &str = "InfoTxtR";
/// The titles of the two boxes' lines, which the layouts have as other words
/// ("Missile Status: ") beside these keys.
const TITLES: [(&str, &str); 10] = [
    ("TFrcNmeR", "SPBTFNME"),
    ("TFrcMsnR", "SPBTFMSN"),
    ("TFMxDmgR", "SPBTFDMG"),
    ("TFMxRngR", "SPBTFRNG"),
    ("TFMisslR", "SPBTFMSL"),
    ("TFFghtrR", "SPBTFFGT"),
    ("TFrcSpdR", "SPBTFSPD"),
    ("MslBaseR", "PIFMBASE"),
    ("BemBaseR", "PIFBBASE"),
    ("FgtBaseR", "PIFFBASE"),
];
/// A picture's size in the list.
const TILE_SIZE: [f32; 2] = [43.0, 50.0];
/// How many go side by side there, and in all.
const ACROSS: usize = 6;
const TILES: usize = 12;
/// How wide and high the icon in it is.
const ICON: u32 = 32;

/// Where the picture of the `i`th piece picked is, in a list at `at`.
fn tile_at(at: [f32; 2], i: usize) -> [f32; 2] {
    let place = [i % ACROSS, i / ACROSS];
    [0, 1].map(|k| at[k] + place[k] as f32 * TILE_SIZE[k])
}

/// What a click on the panel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The button for this key.
    Button(char),
    /// The picture of a piece picked, by its place in the list.
    Tile(usize),
    /// The heading bar.
    Bar,
    /// Elsewhere on the panel.
    Nothing,
}

/// What is at `q` (layout pixels) on the panel, up or down, if it is on it.
pub fn hit(all: &Layouts, up: bool, q: [f32; 2]) -> Option<Hit> {
    let layout = find(all, if up { UP } else { DOWN })?;
    let bar = [181.0, if up { TOP } else { 600.0 } - 22.0];
    let on = |at: [f32; 2], size: [f32; 2]| (0..2).all(|i| q[i] >= at[i] && q[i] < at[i] + size[i]);
    if on(bar, [438.0, 24.0]) {
        return Some(Hit::Bar);
    }
    if !up || q[1] < TOP {
        return None;
    }
    let areas = screen::areas(layout, [0.0, 0.0], &View::default());
    for a in areas.iter().filter(|a| a.contains(q)) {
        if let Some(&(_, key)) = BUTTONS.iter().find(|b| b.0 == a.name) {
            return Some(Hit::Button(key));
        }
        if a.name == LIST {
            if let Some(i) = (0..TILES).find(|&i| on(tile_at(a.at, i), TILE_SIZE)) {
                return Some(Hit::Tile(i));
            }
        }
    }
    Some(Hit::Nothing)
}

/// Each button's frame: down for the order that waits for its place or
/// enemy. The original does not grey them with nothing picked.
fn frames(battle: &Battle) -> Vec<(&'static str, u8)> {
    let waiting = |key| match key {
        'm' => battle.aim == Some(Aim::Move),
        'a' => battle.aim == Some(Aim::Attack),
        'p' => battle.aim == Some(Aim::Patrol),
        _ => false,
    };
    let frame = |key| if waiting(key) { 2 } else { 0 };
    BUTTONS
        .iter()
        .map(|&(name, key)| (name, frame(key)))
        .collect()
}

/// A planet's mission (`0x46b480`), which its box has no line for.
const PLANET: &str = "Planet";

/// The name and mission of ships in no task force. An empire's system ships
/// are one together (`0x525970`), and each orbital is one (`0x523300`). The
/// original has these words in the program and not in its string table.
fn unassigned(state: &GameState, ship: Option<&moo3_sim::fleet::Ship>) -> [&'static str; 2] {
    match ship {
        Some(s) if is_orbital(state, s) => ["Orbital", "Defend"],
        Some(s) if s.owner == moo3_sim::guardian::GUARDIAN => ["Guardian", "System Defense"],
        _ => ["System Defense Ships", "System Defense"],
    }
}

/// Whether a ship without a task force is an orbital.
fn is_orbital(state: &GameState, ship: &moo3_sim::fleet::Ship) -> bool {
    state
        .design(ship.owner, ship.design)
        .is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::Orbital)
}

/// What the box calls a piece (`+0x84`).
fn name(state: &GameState, battle: &Battle, piece: usize) -> String {
    match battle.party(piece) {
        Some(Party::TaskForce(t)) => state
            .fleets
            .task_forces
            .get(t.0 as usize)
            .map_or_else(|| format!("Task Force {}", t.0), |t| t.name.clone()),
        Some(Party::Ship(s)) => {
            unassigned(state, state.fleets.ships.get(s.0 as usize))[0].to_owned()
        }
        Some(Party::Planet(i)) => {
            crate::main_screen::planet_name(state, battle.star().0 as usize, usize::from(i))
        }
        None => String::new(),
    }
}

/// Task force mission `mission` as its window words it (`0x5256d0`).
fn mission_words(mission: u8, strings: Option<&Strings>) -> &str {
    let row = MISSIONS.get(usize::from(mission));
    row.map_or("Unknown mission", |[key, plain, ..]| {
        strings.and_then(|s| s.get(key)).unwrap_or(plain)
    })
}

/// The name of a piece's mission (`+0x9c`), which also tells what a double
/// click picks together. A task force's is worded as in its window, "Long Range
/// Attack", in English without `strings`.
pub fn mission(
    state: &GameState,
    battle: &Battle,
    strings: Option<&Strings>,
    piece: usize,
) -> Option<String> {
    let name = match battle.party(piece)? {
        Party::TaskForce(t) => {
            let force = state.fleets.task_forces.get(t.0 as usize)?;
            mission_words(force.mission, strings)
        }
        Party::Ship(s) => unassigned(state, state.fleets.ships.get(s.0 as usize))[1],
        Party::Planet(_) => PLANET,
    };
    Some(name.to_owned())
}

/// The box about a task force or planet (`0x4d6650`): its layout and the
/// words after each line's title.
fn details(
    battle: &Battle,
    state: &GameState,
    strings: Option<&Strings>,
    piece: usize,
) -> (&'static str, View) {
    let mut view = View::default();
    for (rect, key) in TITLES {
        if let Some(words) = strings.and_then(|s| s.get(key)) {
            view.texts.insert(rect.into(), words.to_owned());
        }
    }
    let f = battle.facts(state, piece);
    let mut set = |rect: &str, words: String| {
        view.texts.insert(format!("{rect}#2"), words);
    };
    set("TFrcNmeR", name(state, battle, piece));
    set("TFMisslR", f.volleys.to_string());
    let (key, or) = match f.fighters {
        0 => ("SPBFGT01", "None"),
        1 => ("SPBFGT00", "In Bay"),
        _ => ("SPBFGT03", "Fueling"),
    };
    let word = strings.and_then(|s| s.get(key)).unwrap_or(or);
    set("TFFghtrR", word.to_owned());
    if let Some(Party::Planet(i)) = battle.party(piece) {
        let bases = battle.bases(usize::from(i));
        for (rect, n) in ["MslBaseR", "BemBaseR", "FgtBaseR"].into_iter().zip(bases) {
            set(rect, n.to_string());
        }
        return (PLANET_BOX, view);
    }
    let mission = mission(state, battle, strings, piece);
    set("TFrcMsnR", mission.unwrap_or_default());
    set("TFMxDmgR", f.damage.to_string());
    set("TFMxRngR", f.range.to_string());
    set("TFrcSpdR", f.speed.to_string());
    (FORCE_BOX, view)
}

/// The icon of a lone ship: a station has its race's (`0x4d65d0`, table at
/// `0x905ddc`), by the owner's species group, 19 the New Orions'.
fn ship_icon(orbital: bool, species: i64) -> String {
    use crate::system_screen::{SPECIES, SYSTEM_SHIP_ICON};
    let race = match species {
        19 => Some("Ori"),
        s => usize::try_from(s)
            .ok()
            .and_then(|s| SPECIES.get(s).copied()),
    };
    match race.filter(|_| orbital) {
        Some(race) => format!("{race}OrbitalIcon"),
        None => SYSTEM_SHIP_ICON.to_owned(),
    }
}

/// The picture of a task force, planet or lone ship (`0x4d6590`).
fn tile(battle: &Battle, state: &GameState, piece: usize) -> View {
    use crate::system_screen::{MISSION_ICONS, SYSTEM_SHIP_ICON};
    let mut view = View::default();
    let icon = match battle.party(piece) {
        Some(Party::TaskForce(t)) => {
            let force = state.fleets.task_forces.get(t.0 as usize);
            let icon = force.and_then(|t| MISSION_ICONS.get(usize::from(t.mission)));
            icon.copied().unwrap_or(SYSTEM_SHIP_ICON).to_owned()
        }
        Some(Party::Planet(_)) => battle
            .planet_picture(piece)
            .map(|p| format!("{p}_s"))
            .unwrap_or_default(),
        Some(Party::Ship(s)) => {
            let ship = state.fleets.ships.get(s.0 as usize);
            let orbital = ship.is_some_and(|s| is_orbital(state, s));
            let species = ship.map_or(0, |s| crate::battle_view::family(state, s.owner));
            ship_icon(orbital, species)
        }
        None => SYSTEM_SHIP_ICON.to_owned(),
    };
    view.pictures.insert("TFrcIcnR".into(), icon);
    view
}

fn fill(at: [f32; 2], size: [f32; 2], colour: [u8; 4]) -> Placed {
    let mut image = Image::new(1, 1);
    image.rgba.copy_from_slice(&colour);
    Placed { image, at, size }
}

/// What the panel's own pictures and words go by: whether it is up, how
/// large it is drawn, each button's frame and what the pointer does to them.
#[derive(Debug, Clone, PartialEq)]
pub struct ShelfLook {
    up: bool,
    scale: f32,
    frames: Vec<(&'static str, u8)>,
    pointer: [Option<(String, [f32; 2])>; 2],
    /// The help of the button under the pointer, in the box on the right
    /// while that shows no task force (seen in the original).
    help: Option<&'static str>,
}

impl ShelfLook {
    pub fn of(up: bool, scale: f32, battle: &Battle) -> ShelfLook {
        let pointer = screen::lit_and_held();
        let lit = pointer[0]
            .as_ref()
            .filter(|_| battle.detailed_piece().is_none());
        let lit = lit.and_then(|(name, _)| BUTTONS.iter().position(|b| b.0 == name));
        ShelfLook {
            up,
            scale,
            frames: frames(battle),
            help: lit.map(|i| HELPS[i]),
            pointer,
        }
    }

    fn view(&self) -> View {
        let mut view = View::default();
        for &(name, frame) in &self.frames {
            view.buttons.insert(name.to_owned(), frame);
        }
        view
    }

    fn layout<'a>(&self, all: &'a Layouts) -> Option<&'a Layout> {
        find(all, if self.up { UP } else { DOWN })
    }

    /// Notes the panel's buttons for the pointer, drawn anew or kept.
    pub fn note(&self, all: &Layouts) {
        if let Some(l) = self.layout(all) {
            screen::shown(screen::areas(l, [0.0; 2], &self.view()));
        }
    }
}

/// The panel without what is picked, in layout pixels. Kept while its look
/// stays the same: drawing its words took longer than the whole field.
pub fn shelf(
    all: &Layouts,
    look: ShelfLook,
    strings: Option<&Strings>,
    painter: &mut dyn Painter,
) -> (ShelfLook, Vec<Placed>) {
    let mut view = look.view();
    if let Some(words) = look.help.and_then(|key| strings?.get(key)) {
        view.texts.insert(INFO.into(), words.to_owned());
    }
    let placed = look
        .layout(all)
        .map(|l| screen::lay_out(l, [0.0, 0.0], &view, painter));
    (look, placed.unwrap_or_default())
}

/// A planet's picture in its tile is the corner of its map that fits, under
/// a black mask that leaves a quarter of a disc (`ico_planet-tf`, which the
/// template keeps clear for the others).
fn round_off(parts: &mut Vec<Placed>, painter: &mut dyn Painter) {
    let large = |p: &Placed| p.image.width > ICON && p.image.height > ICON;
    let Some(i) = parts.iter().position(large) else {
        return;
    };
    let map = &mut parts[i];
    map.image = map.image.crop(0, 0, ICON, ICON);
    map.size = [ICON as f32; 2];
    let at = map.at;
    if let Some(mask) = painter.picture("ico_planet-tf") {
        parts.insert(i + 1, Placed::at(mask, at));
    }
}

/// What is picked, on the panel, in layout pixels.
pub fn pictures(
    all: &Layouts,
    up: bool,
    battle: &Battle,
    state: &GameState,
    strings: Option<&Strings>,
    painter: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    let Some(layout) = find(all, UP).filter(|_| up) else {
        return out;
    };
    let areas = screen::areas(layout, [0.0, 0.0], &View::default());
    let area = |name: &str| areas.iter().find(|a| a.name == name).map(|a| a.at);
    let detailed = battle.detailed_piece();
    if let (Some(list), Some(layout)) = (area(LIST), find(all, TILE)) {
        for (i, &piece) in battle.picked().iter().take(TILES).enumerate() {
            let at = tile_at(list, i);
            // The template stands at (10, 10) in its file.
            let origin = at.map(|v| v - 10.0);
            let mut view = tile(battle, state, piece);
            // Only the one whose figures show has the template's light ground.
            let light = f32::from(u8::from(detailed == Some(piece)));
            view.fades.insert(TILE_RECT.into(), light);
            let mut parts = screen::lay_out(layout, origin, &view, painter);
            if matches!(battle.party(piece), Some(Party::Planet(_))) {
                round_off(&mut parts, painter);
            }
            out.extend(parts);
            let health = battle.strength(piece).1;
            let [r, g, b] = health_colour(health).map(|v| v as u8);
            let bar = [at[0] + 6.0, at[1] + 39.0];
            out.push(fill(bar, [30.0 * health, 3.0], [r, g, b, 255]));
        }
    }
    if let (Some(at), Some(piece)) = (area(INFO), detailed) {
        let (name, view) = details(battle, state, strings, piece);
        if let Some(layout) = find(all, name) {
            out.extend(screen::lay_out(layout, at, &view, painter));
        }
    }
    out
}

/// The battle's countdown in the corner and, when it is over, how it
/// ended (`0x4d8af0`), in layout pixels.
pub fn clock(
    all: &Layouts,
    battle: &Battle,
    strings: Option<&Strings>,
    painter: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    if let (Some(layout), Some(left)) = (find(all, TIMER), battle.time_left()) {
        let mut view = View::default();
        let words = format!("{}:{:02}", left / 60, left % 60);
        view.texts.insert("timerR".into(), words);
        let colour = if left <= HURRY { HURRIED } else { TICKING };
        view.colours.insert("timerR".into(), colour);
        let drawn = screen::lay_out(layout, [0.0; 2], &view, painter);
        out.extend(faded(drawn, battle.countdown_lit(HURRY)));
    }
    let said = battle.result().or_else(|| battle.retreat_words());
    if let (Some(layout), Some(end)) = (find(all, RESULTS), said) {
        // They stay on their line, however wide: only "/p" breaks them.
        let mut view = View {
            unwrapped: true,
            ..View::default()
        };
        let words = strings.and_then(|s| s.get(end.key)).unwrap_or(end.english);
        let mark = if end.loud { "!" } else { "" };
        view.texts.insert(String::new(), format!("{words}{mark}"));
        view.points.insert(String::new(), end.size);
        view.colours.insert(String::new(), end.colour);
        let drawn = screen::lay_out(layout, [0.0; 2], &view, painter);
        out.extend(faded(drawn, end.lit));
    }
    out
}

/// Words drawn as opaque as `lit` says, 0 to 1.
fn faded(mut drawn: Vec<Placed>, lit: f32) -> Vec<Placed> {
    if lit < 1.0 {
        drawn.iter_mut().for_each(|p| p.fade(lit));
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_planets_map_is_cut_to_its_tile_under_a_mask() {
        struct Masks;
        impl Painter for Masks {
            fn picture(&mut self, name: &str) -> Option<Image> {
                (name == "ico_planet-tf").then(|| Image::new(32, 32))
            }
            fn text(&mut self, _: &str, _: &screen::TextStyle) -> Option<Image> {
                None
            }
        }
        let part = |w, h| Placed::at(Image::new(w, h), [5.0, 3.0]);
        let mut parts = vec![part(1, 1), part(360, 90), part(4, 4)];
        round_off(&mut parts, &mut Masks);
        let sizes: Vec<_> = parts.iter().map(|p| (p.size, p.at)).collect();
        let cut = ([32.0, 32.0], [5.0, 3.0]);
        assert_eq!(sizes.len(), 4);
        assert_eq!(sizes[1..3], [cut, cut]);
        // Nothing larger than the tile: nothing to cut.
        let mut parts = vec![part(32, 32)];
        round_off(&mut parts, &mut Masks);
        assert_eq!(parts.len(), 1);
    }

    #[test]
    fn the_bar_is_found_up_and_down() {
        let layout = || Layout {
            name: String::new(),
            nodes: Vec::new(),
            flags: 0,
        };
        let all: Layouts = [UP, DOWN]
            .map(|n| (n.to_ascii_lowercase(), layout()))
            .into_iter()
            .collect();
        assert_eq!(hit(&all, true, [400.0, 450.0]), Some(Hit::Bar));
        assert_eq!(hit(&all, false, [400.0, 590.0]), Some(Hit::Bar));
        assert_eq!(hit(&all, false, [400.0, 450.0]), None);
        assert_eq!(hit(&all, true, [50.0, 500.0]), Some(Hit::Nothing));
        assert_eq!(hit(&all, true, [50.0, 300.0]), None);
    }

    #[test]
    fn ships_in_no_task_force_are_called_as_the_originals() {
        use moo3_core::EmpireId;
        use moo3_sim::fleet::{HullKind, Ship};
        let mut s = crate::orders::tests::game();
        let design = |kind| moo3_sim::fleet::Design {
            data: None,
            name: "SysCruIF280".into(),
            kind,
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
        };
        let ship = |owner, design| Ship {
            id: moo3_core::ShipId(0),
            owner,
            design,
            star: moo3_core::StarId(0),
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        };
        let me = EmpireId(1);
        let mine = s.empires.iter_mut().find(|e| e.id == me).unwrap();
        mine.designs = vec![design(HullKind::System), design(HullKind::Orbital)];
        let of = |owner, design| unassigned(&s, Some(&ship(owner, design)));
        assert_eq!(of(me, 0), ["System Defense Ships", "System Defense"]);
        assert_eq!(of(me, 1), ["Orbital", "Defend"]);
        let guardian = moo3_sim::guardian::GUARDIAN;
        assert_eq!(of(guardian, 0), ["Guardian", "System Defense"]);
    }

    #[test]
    fn a_mission_is_worded_as_in_its_window() {
        assert_eq!(mission_words(0, None), "Long Range Attack");
        assert_eq!(mission_words(3, None), "Carrier");
        assert_eq!(mission_words(8, None), "Unknown mission");
    }

    #[test]
    fn a_station_has_its_races_icon() {
        assert_eq!(ship_icon(true, 0), "HumOrbitalIcon");
        assert_eq!(ship_icon(true, 4), "IthOrbitalIcon");
        assert_eq!(ship_icon(true, 19), "OriOrbitalIcon");
        assert_eq!(ship_icon(true, 32), "icon_tf_SysShips");
        assert_eq!(ship_icon(false, 0), "icon_tf_SysShips");
    }

    #[test]
    fn twelve_pictures_stand_in_two_rows() {
        let list = [298.0, 489.0];
        assert_eq!(tile_at(list, 0), list);
        assert_eq!(tile_at(list, 5), [513.0, 489.0]);
        assert_eq!(tile_at(list, 6), [298.0, 539.0]);
        // All within the list's 271 by 100.
        let last = tile_at(list, TILES - 1);
        assert!(last[0] + TILE_SIZE[0] <= list[0] + 271.0);
        assert!(last[1] + TILE_SIZE[1] <= list[1] + 100.0);
    }
}
