//! The Master's notes box (plan 5.10): the tutorial box a screen opens
//! the first time it is shown, drawn from the `MastersNotesDialog`
//! layout the way `0x4ee2f0` fills and places it.
//!
//! Which note shows, and what the player has seen, is
//! [`moo3_sim::masters_notes::MastersNotes`]. Here is the box:
//!
//! * Its heading is the note's `MH_` text, the scrolling text its `MT_`
//!   and the black strip at the bottom its `MP_`.
//! * The box is as tall as its text needs (`0x4ee2f0` measures the `MT_`
//!   text): the text's box is that tall up to 165 pixels, and scrolls
//!   past it, and the whole box is 130 pixels taller than the text's box.
//!   The parts at its bottom (the strip, DON'T SHOW MASTER'S NOTES and the
//!   button) keep their distance from its bottom edge (their `AUTOPOS`).
//! * It stands at the left, centre or right of the screen's room by the
//!   note's `Hpos`, and at its top, centre or bottom by `Vpos`: both ends
//!   of its `AUTOPOS` get 0, a half or 1. The note's size (`WSize`) is
//!   read from the file but `0x4ee2f0` never uses it.
//! * The layout's whole-screen rect behind the box darkens the screen: its
//!   `c4white_semi` has no brightness ([`VEIL`]).
//! * The button says NEXT (`MNTXT_03`) when the note has a next note,
//!   else CLOSE (`MNTXT_02`), and the check shows whether notes are off.

use crate::screen::View;
use crate::scroll_bar::Bar;
use moo3_data::rules::masters_notes::Note;
use moo3_sim::masters_notes::Button;

pub const LAYOUT: &str = "MastersNotesDialog";
/// How opaque the black behind the box is: the alpha of `c4white_semi`,
/// which the rect draws at brightness 0 (`+0x3c`; `0x7151c0`, `0x747280`).
pub const VEIL: u8 = 128;
/// The box and where the layout puts it, inside the room it is placed in
/// (the rect at 1,20 of the 800 by 600 screen, 798 by 535).
pub const BOX: &str = "DlgRect";
const BOX_AT: [f32; 2] = [211.5, 122.0];
const BOX_SIZE: [f32; 2] = [375.0, 264.0];
const ROOM_AT: [f32; 2] = [1.0, 20.0];
const ROOM: [f32; 2] = [798.0, 535.0];
/// The scrolling text (`SR000000`, in `TxtDspl1`, in `TxtDspl0`).
pub const BODY: &str = "SR000000";
const OUTER: &str = "TxtDspl0";
const INNER: &str = "TxtDspl1";
const OUTER_AT: [f32; 2] = [12.0, 55.0];
const INNER_AT: [f32; 2] = [1.0, 1.0];
const OUTER_WIDTH: f32 = 352.0;
const INNER_WIDTH: f32 = 350.0;
/// The text's box is at most this tall (`0xa5`), the whole box this much
/// taller than it (`0x82`), and the text's two boxes 5 and 3.
const TALLEST: f32 = 165.0;
const FRAME: f32 = 130.0;
/// The other parts, by their place in the layout (they have no names).
pub const HEADING: &str = "@6,31";
pub const PROMPT: &str = "EUINRect@11.5,204";
pub const BUTTON: &str = "EUINRect@288,232";
pub const CHECK: &str = "EUINRect@10,237";
const BUTTON_AT: [f32; 2] = [288.0, 232.0];
const BUTTON_SIZE: [f32; 2] = [75.0, 25.0];
const CHECK_AT: [f32; 2] = [10.0, 237.0];
const CHECK_SIZE: [f32; 2] = [168.0, 18.0];
/// The scroll bar in the text's box: its track and its lower arrow.
const BAR_X: f32 = 335.0;
const BAR_WIDTH: f32 = 15.0;
const TRACK: &str = "@335,15";
const DOWN_ARROW: &str = "@335,122";
const DOWN_ARROW_Y: f32 = 122.0;

/// The box's words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub heading: String,
    pub body: String,
    pub prompt: String,
    pub button: String,
}

/// A note's words from the string tables, by its row's name.
pub fn words(note: &Note, button: Button, get: impl Fn(&str) -> Option<String>) -> Words {
    let text = |prefix: &str| get(&format!("{prefix}{}", note.key)).unwrap_or_default();
    Words {
        heading: text("MH_"),
        body: text("MT_"),
        prompt: text("MP_"),
        button: match button {
            Button::Next => get("MNTXT_03").unwrap_or_else(|| "NEXT".into()),
            Button::Close => get("MNTXT_02").unwrap_or_else(|| "CLOSE".into()),
        },
    }
}

/// Where the box stands and how tall it and its text are, in layout
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The box's top-left corner on the screen.
    pub at: [f32; 2],
    pub height: f32,
    /// How tall the text's box is.
    pub text: f32,
}

/// The box for `note` whose `MT_` text stands `body` pixels tall.
pub fn shape(note: &Note, body: f32) -> Shape {
    let text = body.clamp(0.0, TALLEST).floor();
    let height = text + FRAME;
    let part = |p: u8| match p {
        0 => 0.0,
        2 => 1.0,
        _ => 0.5,
    };
    Shape {
        at: [
            ROOM_AT[0] + part(note.across) * (ROOM[0] - BOX_SIZE[0]),
            ROOM_AT[1] + part(note.down) * (ROOM[1] - height),
        ],
        height,
        text,
    }
}

/// The layout's view for the box: moved, sized and filled. `off` ticks
/// DON'T SHOW MASTER'S NOTES; `bar` is the text's.
pub fn view(shape: &Shape, words: &Words, off: bool, bar: Bar) -> View {
    let mut v = View::default();
    let laid = [ROOM_AT[0] + BOX_AT[0], ROOM_AT[1] + BOX_AT[1]];
    v.shift
        .insert(BOX.into(), [shape.at[0] - laid[0], shape.at[1] - laid[1]]);
    v.sizes.insert(BOX.into(), [BOX_SIZE[0], shape.height]);
    v.sizes
        .insert(OUTER.into(), [OUTER_WIDTH, shape.text + 5.0]);
    v.sizes
        .insert(INNER.into(), [INNER_WIDTH, shape.text + 3.0]);
    // The bottom's parts keep their distance from the box's bottom.
    let down = shape.height - BOX_SIZE[1];
    for part in [PROMPT, BUTTON, CHECK] {
        v.shift.insert(part.into(), [0.0, down]);
    }
    // And the scroll bar's lower arrow from the text box's.
    let inner = shape.text + 3.0;
    v.shift
        .insert(DOWN_ARROW.into(), [0.0, inner - BAR_WIDTH - DOWN_ARROW_Y]);
    v.sizes.insert(
        TRACK.into(),
        [BAR_WIDTH, (inner - 2.0 * BAR_WIDTH).max(0.0)],
    );
    v.texts.insert(HEADING.into(), words.heading.clone());
    v.texts.insert(PROMPT.into(), words.prompt.clone());
    v.texts.insert(BUTTON.into(), words.button.clone());
    v.texts.insert(BODY.into(), words.body.clone());
    v.scroll.insert(BODY.into(), bar);
    // Its text is dark on the light tile.
    v.dark.push(BODY.into());
    v.checks.insert(format!("{BOX}/EUINRect"), off);
    v
}

/// What a click on the box asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Click {
    /// Its button: NEXT or CLOSE, by the note.
    Button,
    /// DON'T SHOW MASTER'S NOTES.
    Check,
    /// The text's scroll bar, so far down it.
    Scroll(f32),
    /// Anywhere else: nothing, but the box still takes the click.
    Nothing,
}

fn inside(at: [f32; 2], size: [f32; 2], q: [f32; 2]) -> bool {
    q[0] >= at[0] && q[1] >= at[1] && q[0] < at[0] + size[0] && q[1] < at[1] + size[1]
}

/// A click at `q` (layout coordinates) while the box is up.
pub fn click(shape: &Shape, q: [f32; 2]) -> Click {
    let down = shape.height - BOX_SIZE[1];
    let at = |p: [f32; 2]| [shape.at[0] + p[0], shape.at[1] + p[1] + down];
    if inside(at(BUTTON_AT), BUTTON_SIZE, q) {
        return Click::Button;
    }
    if inside(at(CHECK_AT), CHECK_SIZE, q) {
        return Click::Check;
    }
    let ([x, y], [_, length]) = text_box(shape);
    if inside([x + BAR_X, y], [BAR_WIDTH, length], q) {
        return Click::Scroll(q[1] - y);
    }
    Click::Nothing
}

/// The text's box, its bar included: where it is and its size.
fn text_box(shape: &Shape) -> ([f32; 2], [f32; 2]) {
    let at = [0, 1].map(|i| shape.at[i] + OUTER_AT[i] + INNER_AT[i]);
    (at, [INNER_WIDTH, shape.text + 3.0])
}

/// Whether `q` is on the text, which the wheel scrolls.
pub fn on_text(shape: &Shape, q: [f32; 2]) -> bool {
    let (at, size) = text_box(shape);
    inside(at, size, q)
}

/// The screen a Master's note belongs to (its place in
/// [`moo3_data::rules::masters_notes::SCREENS`]) that the client shows,
/// from what is up: the screen each of the original's 34 calls to
/// `0x4ed8a0` opens with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Showing<'a> {
    /// The open screen's frame, if any.
    pub open: Option<&'a str>,
    /// The star system screen is up, on its FORCES list or not.
    pub system: Option<bool>,
    /// The galaxy map's fleet panel is up.
    pub fleet: bool,
    pub encyclopedia: bool,
    /// The tabs of the screens that have them.
    pub tech_matrix: bool,
    pub finance_ledger: bool,
    pub development_plans: bool,
    pub planets_location: bool,
    pub espionage: bool,
    pub senate: bool,
    pub diplomacy: bool,
    pub ship_fleets: bool,
    pub victory_tab: usize,
    /// A battle is being watched, the ground battle window or the ground
    /// force screen is up, or the combat scheduler.
    pub battle: bool,
    pub ground: bool,
    pub army: bool,
    /// The SHIP TASK FORCE screen is up.
    pub task_force: bool,
    pub scheduler: bool,
    /// The scheduler's bombardment phase, and ORBITAL ATTACK over it.
    pub bombardment: bool,
    pub orbital_attack: bool,
    /// The scheduler's ground combat phase.
    pub ground_phase: bool,
}

/// The screen number for what is up, or none for a screen that asks for
/// no notes.
pub fn screen_of(s: &Showing<'_>) -> Option<u8> {
    use crate::main_screen::{PLANETS_FRAME, PLANET_INFO, SITREP};
    if s.battle {
        return Some(27);
    }
    if s.ground {
        return Some(29);
    }
    if s.task_force {
        return Some(30);
    }
    if s.army {
        return Some(31);
    }
    if s.scheduler {
        return Some(24);
    }
    if s.orbital_attack {
        return Some(28);
    }
    if s.bombardment {
        return Some(25);
    }
    if s.ground_phase {
        return Some(26);
    }
    if s.encyclopedia {
        return Some(8);
    }
    let Some(open) = s.open else {
        return Some(match s.system {
            Some(forces) => 2 + u8::from(forces),
            None => u8::from(s.fleet),
        });
    };
    Some(match open {
        "MainUI_TechPanel_Frame" if s.tech_matrix => 10,
        "MainUI_TechPanel_Frame" => 9,
        "MainUI_FinancePanel_Frame" if s.finance_ledger => 12,
        "MainUI_FinancePanel_Frame" => 11,
        "MainUI_EmpirePanel_Frame" => 13 + u8::from(s.development_plans),
        "MainUI_LeadersPanel_Frame" if s.espionage => 16,
        "MainUI_LeadersPanel_Frame" => 15,
        "MainUI_ForeignOfficePanel_Frame" if s.senate => 18,
        "MainUI_ForeignOfficePanel_Frame" if s.diplomacy => 17,
        "MainUI_ForeignOfficePanel_Frame" => 19,
        "MainUI_ShipDesignPanel_Frame" if s.ship_fleets => 21,
        "MainUI_ShipDesignPanel_Frame" => 20,
        // OVERVIEW and STATUS; HISTORY asks for none.
        "MainUI_VictoryPanel_Frame" => match s.victory_tab {
            0 => 22,
            2 => 23,
            _ => return None,
        },
        f if f == PLANETS_FRAME => 6 + u8::from(s.planets_location),
        f if f == SITREP => 5,
        f if f == PLANET_INFO => 4,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_data::rules::masters_notes::SCREENS;

    fn note(across: u8, down: u8) -> Note {
        Note {
            key: "GMap1".into(),
            number: 1,
            screen: 0,
            size: 1,
            across,
            down,
            min_turn: 1,
            next: 0,
        }
    }

    #[test]
    fn the_box_is_as_tall_as_its_text_up_to_a_limit() {
        // The layout's own box: 134 pixels of text.
        let s = shape(&note(1, 1), 134.0);
        assert_eq!((s.at, s.height), ([212.5, 155.5], 264.0));
        // A long text scrolls in a box 165 tall.
        let s = shape(&note(1, 1), 400.0);
        assert_eq!((s.text, s.height), (165.0, 295.0));
    }

    #[test]
    fn the_box_stands_where_the_note_says() {
        // GMap1: left and bottom, as the original shows it (its box
        // runs from 260 to 555 down the screen).
        let s = shape(&note(0, 2), 400.0);
        assert_eq!(s.at, [1.0, 260.0]);
        let s = shape(&note(2, 0), 400.0);
        assert_eq!(s.at, [424.0, 20.0]);
    }

    #[test]
    fn the_view_moves_the_bottom_with_the_box() {
        let s = shape(&note(0, 2), 400.0);
        let w = words(&note(0, 2), Button::Next, |k| Some(k.to_owned()));
        assert_eq!(
            (w.heading.as_str(), w.body.as_str(), w.prompt.as_str()),
            ("MH_GMap1", "MT_GMap1", "MP_GMap1")
        );
        assert_eq!(w.button, "MNTXT_03");
        let v = view(&s, &w, true, Bar::END);
        assert_eq!(v.shift[BOX], [1.0 - 212.5, 260.0 - 142.0]);
        assert_eq!(v.shift[BUTTON], [0.0, 31.0]);
        assert_eq!(v.sizes[INNER], [350.0, 168.0]);
        assert!(v.checks["DlgRect/EUINRect"]);
        assert_eq!(v.scroll[BODY], Bar::END);
    }

    #[test]
    fn clicks_find_the_boxs_parts() {
        let s = shape(&note(0, 2), 400.0);
        // The button sits 7 above the box's bottom, 12 from its right.
        let b = [s.at[0] + 300.0, s.at[1] + s.height - 20.0];
        assert_eq!(click(&s, b), Click::Button);
        let c = [s.at[0] + 20.0, s.at[1] + s.height - 15.0];
        assert_eq!(click(&s, c), Click::Check);
        let down = [s.at[0] + 350.0, s.at[1] + 56.0 + 168.0 - 5.0];
        assert_eq!(click(&s, down), Click::Scroll(163.0));
        let up = [s.at[0] + 350.0, s.at[1] + 60.0];
        assert_eq!(click(&s, up), Click::Scroll(4.0));
        assert_eq!(click(&s, [s.at[0] + 5.0, s.at[1] + 5.0]), Click::Nothing);
    }

    #[test]
    fn screens_ask_with_the_originals_numbers() {
        let name = |s: &Showing<'_>| screen_of(s).map(|n| SCREENS[usize::from(n)]);
        assert_eq!(name(&Showing::default()), Some("kMNGalaxyMap"));
        let system = Showing {
            system: Some(false),
            ..Default::default()
        };
        assert_eq!(name(&system), Some("kMNSystemScreen_Survey"));
        let planet = Showing {
            open: Some(crate::main_screen::PLANET_INFO),
            ..Default::default()
        };
        assert_eq!(name(&planet), Some("kMNPlanetScreen"));
        let ledger = Showing {
            open: Some("MainUI_FinancePanel_Frame"),
            finance_ledger: true,
            ..Default::default()
        };
        assert_eq!(name(&ledger), Some("kMNFinance_Ledger"));
        let senate = Showing {
            open: Some("MainUI_ForeignOfficePanel_Frame"),
            senate: true,
            ..Default::default()
        };
        assert_eq!(name(&senate), Some("kMNForeign_Senate"));
        let history = Showing {
            open: Some("MainUI_VictoryPanel_Frame"),
            victory_tab: 1,
            ..Default::default()
        };
        assert_eq!(name(&history), None);
        let battle = Showing {
            battle: true,
            ..Default::default()
        };
        assert_eq!(name(&battle), Some("kMNSpaceCombat"));
        let forces = Showing {
            system: Some(true),
            ..Default::default()
        };
        assert_eq!(name(&forces), Some("kMNSystemScreen_Forces"));
        let fleet = Showing {
            fleet: true,
            ..Default::default()
        };
        assert_eq!(name(&fleet), Some("kMNGalaxyMap_TaskForce"));
        let plans = Showing {
            open: Some("MainUI_EmpirePanel_Frame"),
            development_plans: true,
            ..Default::default()
        };
        assert_eq!(name(&plans), Some("kMNEmpire_DevPlans"));
        let location = Showing {
            open: Some(crate::main_screen::PLANETS_FRAME),
            planets_location: true,
            ..Default::default()
        };
        assert_eq!(name(&location), Some("kMNPlanetsScreen_Loc"));
        let book = Showing {
            encyclopedia: true,
            ..location
        };
        assert_eq!(name(&book), Some("kMNEncyclopedia"));
    }
}
