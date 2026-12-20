//! The command panel under a space battle the player leads
//! (`SpaceCombatScreen2`): the five orders for the task force picked, the
//! general retreat, the player's task forces in the battle, and what the
//! one picked has left. The buttons' callbacks are `0x4d73d0` to
//! `0x4d7550`; see "Orders in a battle" in
//! `docs/reverse-engineering/combat-and-columns.md`.

use moo3_core::EmpireId;
use moo3_data::layout::Layout;
use moo3_sim::GameState;

use crate::battle_view::{Aim, Party, View as Battle};
use crate::image::{Image, Placed};
use crate::screen::{self, Align, Painter, TextStyle, View};

pub const LAYOUT: &str = "SpaceCombatScreen2";
/// Where the panel starts, in layout pixels from the top.
pub const TOP: f32 = 464.0;
/// A row of the task force list.
const ROW: f32 = 16.0;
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

/// What a click on the panel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The button for this key.
    Button(char),
    /// A row of the task force list.
    Row(usize),
}

/// What is at `q` (layout pixels) when the list has `rows` rows.
pub fn hit(layout: &Layout, q: [f32; 2], rows: usize) -> Option<Hit> {
    let areas = screen::areas(layout, [0.0, 0.0], &View::default());
    for a in areas.iter().filter(|a| a.contains(q)) {
        if let Some(&(_, key)) = BUTTONS.iter().find(|b| b.0 == a.name) {
            return Some(Hit::Button(key));
        }
    }
    let list = areas.iter().find(|a| a.name == LIST)?;
    let i = ((q[1] - list.at[1]) / ROW).floor();
    let inside = list.contains(q) && i >= 0.0 && (i as usize) < rows;
    inside.then_some(Hit::Row(i as usize))
}

/// Each button's frame: lit for the order that waits for its place or
/// enemy, greyed with no task force picked.
fn frames(battle: &Battle, picked: bool) -> Vec<(&'static str, u8)> {
    let waiting = |key| match key {
        'm' => battle.aim == Some(Aim::Move),
        'a' => battle.aim == Some(Aim::Attack),
        'p' => battle.aim == Some(Aim::Patrol),
        _ => false,
    };
    BUTTONS
        .iter()
        .map(|&(name, key)| {
            let frame = match key {
                'g' => 0,
                _ if !picked => 3,
                _ if waiting(key) => 2,
                _ => 0,
            };
            (name, frame)
        })
        .collect()
}

/// A task force's name, or what a ship on its own is.
pub fn name(state: &GameState, party: Option<Party>) -> String {
    match party {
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
        Some(Party::Planet(_)) => "Planet".to_owned(),
        None => String::new(),
    }
}

/// The lines about the task force picked, and what the order that waits
/// wants.
pub fn info(battle: &Battle, state: &GameState, picked: Option<usize>) -> Vec<String> {
    let Some(p) = picked else {
        return vec![
            "Pick a task force: click it,".to_owned(),
            "or its name, or press Tab.".to_owned(),
        ];
    };
    let (ships, health) = battle.strength(p);
    let mut out = vec![
        format!("Name: {}", name(state, battle.party(p))),
        format!("Ships: {ships}"),
        format!("Health: {}%", (health * 100.0).round()),
    ];
    out.push(
        match battle.aim {
            Some(Aim::Move) => "Click where it goes.",
            Some(Aim::Attack) => "Click the enemy to attack.",
            Some(Aim::Patrol) => "Click the far end of its patrol.",
            None => "Give it an order below or with a key.",
        }
        .to_owned(),
    );
    out
}

/// A line of words with its top-left at `at`, in layout pixels.
fn words(painter: &mut dyn Painter, text: &str, at: [f32; 2], colour: [u8; 3]) -> Option<Placed> {
    let style = TextStyle {
        words: String::new(),
        key: None,
        size: 8.0,
        font: 1,
        align: Align::Left,
        valign: Align::Left,
        wrap: false,
        breaks: false,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        colour: Some(colour),
    };
    let image = painter.text(text, &style)?;
    let size = [image.width, image.height].map(|v| v as f32 / painter.scale());
    Some(Placed { image, at, size })
}

/// The panel for `me`'s side of the battle, in layout pixels.
pub fn pictures(
    layout: &Layout,
    battle: &Battle,
    state: &GameState,
    me: EmpireId,
    painter: &mut dyn Painter,
) -> Vec<Placed> {
    let mine = battle.pieces_of(&[me]);
    let picked = battle.selected.filter(|p| mine.contains(p));
    let mut view = View::default();
    for (name, frame) in frames(battle, picked.is_some()) {
        view.buttons.insert(name.to_owned(), frame);
    }
    let mut out = screen::lay_out(layout, [0.0, 0.0], &view, painter);
    let areas = screen::areas(layout, [0.0, 0.0], &view);
    if let Some(list) = areas.iter().find(|a| a.name == LIST) {
        let rows = (list.size[1] / ROW).floor().max(1.0) as usize;
        for (k, &p) in mine.iter().enumerate().take(rows) {
            let top = [list.at[0], list.at[1] + ROW * k as f32];
            if Some(p) == picked {
                let mut lit = Image::new(1, 1);
                lit.rgba.copy_from_slice(&[40, 90, 40, 255]);
                out.push(Placed {
                    image: lit,
                    at: top,
                    size: [list.size[0], ROW],
                });
            }
            let (ships, _) = battle.strength(p);
            let line = format!("{} ({ships})", name(state, battle.party(p)));
            out.extend(words(
                painter,
                &line,
                [top[0] + 4.0, top[1] + 2.0],
                [235, 235, 220],
            ));
        }
    }
    if let Some(box_) = areas.iter().find(|a| a.name == INFO) {
        for (k, line) in info(battle, state, picked).iter().enumerate() {
            let at = [box_.at[0] + 6.0, box_.at[1] + 6.0 + ROW * k as f32];
            out.extend(words(painter, line, at, [235, 235, 220]));
        }
    }
    out
}
