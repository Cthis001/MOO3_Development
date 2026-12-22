//! The command panel under a space battle (`SpaceCombatScreen2`): the
//! five orders for the task force picked, the general retreat, the task
//! forces picked as pictures, and a box about the one clicked there. A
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

const UP: &str = "SpaceCombatScreen2";
const DOWN: &str = "SpaceCombatScreen";
const TILE: &str = "SpaceCombat_TaskForce_Template";
const FORCE_BOX: &str = "SpaceCombat_TaskForceInfo_Panel";
const PLANET_BOX: &str = "SpaceCombat_PlanetInfo_Panel";
/// The countdown and the words at the end.
const TIMER: &str = "timer";
const RESULTS: &str = "results";
/// The countdown is red and flashes for its last seconds.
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
/// The buttons, and the keys they stand for (the labels' letters in
/// brackets; G and the general retreat are the port's).
pub const BUTTONS: [(&str, char); 6] = [
    ("TFCMoveR", 'm'),
    ("TFCAttkR", 'a'),
    ("TFCFollR", 'p'),
    ("TFCHaltR", 'h'),
    ("TFCRetrR", 'r'),
    ("TFCGRetR", 'g'),
];
const LIST: &str = "TFrcList";
const INFO: &str = "InfoTxtR";
/// A picture's size in the list.
const TILE_SIZE: [f32; 2] = [43.0, 50.0];

/// What a click on the panel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The button for this key.
    Button(char),
    /// The picture of the task force picked.
    Tile,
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
        if a.name == LIST && on(a.at, TILE_SIZE) {
            return Some(Hit::Tile);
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

/// A task force's name, a ship's design or a planet's name.
fn name(state: &GameState, battle: &Battle, piece: usize) -> String {
    match battle.party(piece) {
        Some(Party::TaskForce(t)) => state
            .fleets
            .task_forces
            .get(t.0 as usize)
            .map_or_else(|| format!("Task Force {}", t.0), |t| t.name.clone()),
        Some(Party::Ship(s)) => state
            .fleets
            .ships
            .get(s.0 as usize)
            .and_then(|s| state.design(s.owner, s.design))
            .map_or_else(|| "Ship".to_owned(), |d| d.name.clone()),
        Some(Party::Planet(i)) => {
            crate::main_screen::planet_name(state, battle.star().0 as usize, usize::from(i))
        }
        None => String::new(),
    }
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
        let bases = state
            .galaxy
            .systems
            .get(battle.star().0 as usize)
            .and_then(|s| s.as_ref()?.planets.get(usize::from(i)))
            .map_or([0; 3], crate::system_screen::base_counts);
        for (rect, n) in ["MslBaseR", "BemBaseR", "FgtBaseR"].into_iter().zip(bases) {
            set(rect, n.to_string());
        }
        return (PLANET_BOX, view);
    }
    let mission = match battle.party(piece) {
        Some(Party::TaskForce(t)) => state
            .fleets
            .task_forces
            .get(t.0 as usize)
            .and_then(|t| {
                let rules = &state.fleet_rules.as_ref()?.task_forces;
                rules.missions.get(usize::from(t.mission))
            })
            .map(|m| m.name.clone()),
        _ => None,
    };
    set("TFrcMsnR", mission.unwrap_or_default());
    set("TFMxDmgR", f.damage.to_string());
    set("TFMxRngR", f.range.to_string());
    set("TFrcSpdR", f.speed.to_string());
    (FORCE_BOX, view)
}

/// The picture of a task force or planet (`0x4d6590`).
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
        _ => SYSTEM_SHIP_ICON.to_owned(),
    };
    view.pictures.insert("TFrcIcnR".into(), icon);
    view
}

fn fill(at: [f32; 2], size: [f32; 2], colour: [u8; 4]) -> Placed {
    let mut image = Image::new(1, 1);
    image.rgba.copy_from_slice(&colour);
    Placed { image, at, size }
}

/// The panel, in layout pixels.
pub fn pictures(
    all: &Layouts,
    up: bool,
    battle: &Battle,
    state: &GameState,
    strings: Option<&Strings>,
    painter: &mut dyn Painter,
) -> Vec<Placed> {
    let Some(layout) = find(all, if up { UP } else { DOWN }) else {
        return Vec::new();
    };
    let picked = battle.selected;
    let mut view = View::default();
    for (name, frame) in frames(battle) {
        view.buttons.insert(name.to_owned(), frame);
    }
    let mut out = screen::lay_out(layout, [0.0, 0.0], &view, painter);
    let Some(piece) = picked.filter(|&p| up && battle.stands(p)) else {
        return out;
    };
    let areas = screen::areas(layout, [0.0, 0.0], &view);
    let area = |name: &str| areas.iter().find(|a| a.name == name).map(|a| a.at);
    if let (Some(at), Some(layout)) = (area(LIST), find(all, TILE)) {
        // The template stands at (10, 10) in its file.
        let origin = at.map(|v| v - 10.0);
        out.extend(screen::lay_out(
            layout,
            origin,
            &tile(battle, state, piece),
            painter,
        ));
        let health = battle.strength(piece).1;
        let [r, g, b] = health_colour(health).map(|v| v as u8);
        let bar = [at[0] + 6.0, at[1] + 39.0];
        out.push(fill(bar, [30.0 * health, 3.0], [r, g, b, 255]));
        if battle.detail == Some(piece) {
            out.push(fill(at, TILE_SIZE, [255, 255, 255, 60]));
        }
    }
    if let (Some(at), true) = (area(INFO), battle.detail == Some(piece)) {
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
        if left > HURRY || left == 0 || battle.time.fract() < 0.5 {
            out.extend(screen::lay_out(layout, [0.0; 2], &view, painter));
        }
    }
    if let (Some(layout), Some((key, or, size))) = (find(all, RESULTS), battle.result()) {
        let mut view = View::default();
        let words = strings.and_then(|s| s.get(key)).unwrap_or(or);
        view.texts.insert(String::new(), words.to_owned());
        view.points.insert(String::new(), size);
        out.extend(screen::lay_out(layout, [0.0; 2], &view, painter));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
