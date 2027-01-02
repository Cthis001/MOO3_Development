//! Ship Design's four item panels (`AddWeaponsPanel` and its FIGHTERS,
//! MISSILES and DIRECT FIRE tabs, `AddEnginesPanel`, `AddDefensePanel`,
//! `AddSpecialsPanel`): what is picked in the open one, its pictures, its
//! clicks and lists, and what CONFIRM adds to the design. See "Ship
//! Design: the item panels (8.7)" in
//! `docs/reverse-engineering/ui-layouts.md`.

use std::collections::HashMap;
use std::time::Duration;

use moo3_core::{EmpireId, Fixed};
use moo3_data::layout::{Kind, Layout, Node};
use moo3_data::ships::{Component, Item, Tag};
use moo3_sim::designer::{self, Catalog, HandPart};
use moo3_sim::{Edition, GameState};

use crate::dropdown::{self, Dropdown};
use crate::image::Placed;
use crate::main_screen::{self, Names, NewDesign};
use crate::screen::{self, Area, Painter, View};
use crate::scroll_bar::{showing, Bar, Fit};
use crate::setup::{Key, TextField};

/// The game's layouts, by name in small letters.
pub type Layouts = HashMap<String, Layout>;

/// The buttons that open the panels, as their `SMRTAPTR` names them, and
/// their places in the design panel's box.
pub const PANELS: [&str; 4] = [
    "AddWeaponsPanel",
    "AddEnginesPanel",
    "AddDefensePanel",
    "AddSpecialsPanel",
];
pub const PANEL_BUTTONS: [&str; 4] = [
    "EUINRect@15,34",
    "EUINRect@15,72",
    "EUINRect@15,110",
    "EUINRect@15,148",
];
/// The strips that join a panel to its button.
const STRUTS: [&str; 4] = [
    "AddWeaponStrut",
    "AddEngineStrut",
    "AddDefenseStrut",
    "AddSpecialStrut",
];
/// Where the panels go.
const PANEL_AT: &str = "ItemRect";
/// The panels' ground.
const GROUND: &str = "c1viii2_1pb";
/// The CURRENT DESIGNS tab, greyed while a panel is open, and its words.
pub const OTHER_TAB: &str = "@189,0";
pub const OTHER_TAB_WORDS: &str = "@189,0/@17,3";
/// The NEW DESIGN tab and its words, greyed so on CURRENT DESIGNS.
pub const NEW_TAB: &str = "@0,0";
pub const NEW_TAB_WORDS: &str = "@0,0/@31,3";

/// The WEAPONS panel's tabs, in the original's numbers (`0x958ebc`), each
/// with the strip that joins it to its panel, and where they go.
const TABS: [&str; 3] = ["Tab00009", "Tab10009", "Tab20009"];
const TAB_STRIPS: [&str; 3] = ["Srt00009", "Srt10009", "Srt20009"];
/// DIRECT FIRE's words, and a shut tab's colour (15855 in the layout).
const DIRECT_WORDS: &str = "@350,0/@43,3";
const SHUT_TAB: [u8; 3] = [123, 123, 123];
const TAB_AT: [f32; 2] = [12.0, 24.0];
const FIGHTERS: usize = 0;
const MISSILES: usize = 1;
const DIRECT: usize = 2;

/// CANCEL and CONFIRM, by their places in each panel.
const CANCEL: [[f32; 2]; 4] = [
    [361.0, 210.0],
    [340.0, 198.0],
    [342.0, 196.0],
    [342.0, 196.0],
];
const CONFIRM: [[f32; 2]; 4] = [
    [445.0, 210.0],
    [424.0, 198.0],
    [417.0, 196.0],
    [417.0, 196.0],
];

/// The eight check boxes: the left column's four, then the right one's.
const TICKS: [[f32; 2]; 8] = [
    [0.0, 0.0],
    [0.0, 27.0],
    [0.0, 54.0],
    [0.0, 81.0],
    [170.0, 0.0],
    [170.0, 27.0],
    [170.0, 54.0],
    [170.0, 81.0],
];
const TICKS_AT: [f32; 2] = [170.0, 26.0];
/// A spinner's arrows, from its corner.
const ARROWS: [[f32; 2]; 2] = [[36.0, 0.0], [36.0, 13.0]];
/// The most of anything (`0x51aab0`).
const MOST: u32 = 999;

/// How long a held arrow waits before its first step (`0x6ffea0`), and
/// between the others (`0x90b4ec`).
pub const HELD_WAITS: [Duration; 2] = [Duration::from_millis(1000), Duration::from_millis(40)];

/// The specials' list: its corner, a row's size, how many show, its
/// scroll bar's place, size and thumb; the description's.
const LIST_AT: [f32; 2] = [20.0, 34.0];
const ROW: [f32; 2] = [205.0, 20.0];
const LIST_BAR: [f32; 2] = [225.0, 34.0];
const LIST_BAR_TALL: f32 = 127.0;
const LIST_THUMB: &str = "SH000001";
const WORDS: &str = "SDescTxt";
const WORDS_BAR: [f32; 2] = [485.0, 57.0];
const WORDS_BAR_TALL: f32 = 104.0;
/// Where the wheel scrolls the list and the description: their hook
/// regions' corners and sizes.
const LIST_WHEEL: [[f32; 2]; 2] = [[19.0, 33.0], [222.0, 129.0]];
const WORDS_WHEEL: [[f32; 2]; 2] = [[254.0, 57.0], [246.0, 103.0]];
/// The picked row's tile (`0x51c480`).
const PICKED: &str = "c4white_semi";

/// A figure's line (`ShipDesign_AddItemInfoLine`), and how the figures'
/// box stacks them: down, then in a next column 14 further on.
const FIGURE: &str = "ShipDesign_AddItemInfoLine";
const FIGURE_NAME: &str = "sdAdItIl";
const FIGURE_SIZE: [f32; 2] = [170.0, 13.0];
const FIGURE_GAP: f32 = 14.0;
/// The figures the panels show, by their ranks in SELECTED ITEM
/// INFORMATION: the cost, space, damage, range and recharge (`0x512000`
/// leaves out the rest).
const FIGURES: [u32; 5] = [100, 200, 400, 500, 1350];

/// An open panel and what is picked in it. Every number is a place in the
/// designer's [`Catalog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    /// The version of the game ([`NewDesign::edition`]).
    edition: Edition,
    /// Which of [`PANELS`].
    pub kind: usize,
    /// Which of the WEAPONS panel's tabs.
    pub tab: usize,
    /// The technology picked in WEAPONS, and the mount or chassis.
    tech: usize,
    second: usize,
    mods: Vec<usize>,
    /// The check boxes that show ticked.
    ticks: [bool; 8],
    /// The numbers in the spinners: HOW MANY?, or MISSILES PER RACK and
    /// RACK COUNT.
    counts: [u32; 2],
    /// Direct fire's count itself, which a new technology sets back to 1
    /// while HOW MANY? keeps its number (`0x5070d0`, `original-bugs.md`).
    count: u32,
    /// ENGINES: Warp Engines, the technology, and the speed box.
    warp: bool,
    engine: usize,
    speed: TextField,
    /// The parts last put in, which the lists open on.
    last: LastParts,
    /// The engine STATISTICS shows: the last one picked that can go at
    /// [`LastParts::speed`], or none (`0x506ea0`, `original-bugs.md`).
    built: Option<usize>,
    /// The speed box takes the keys.
    pub typing: bool,
    /// DEFENSE: the armor's class and thickness, the shield's technology
    /// and generator, and ADD SHIELDS.
    armor: [usize; 2],
    shield: [usize; 2],
    shielded: bool,
    /// SPECIALS: the picked one, and where the bars of the list and of the
    /// description are.
    special: usize,
    bar: Bar,
    words: Bar,
    /// The drop-down open, a place in [`Panel::boxes`].
    open: Option<usize>,
    /// The spinner's arrow held down: which spinner, and whether up.
    held: Option<(usize, bool)>,
}

/// What the designer remembers of the parts put in by a panel's CONFIRM or
/// by AUTO-BUILD, as places in the [`Catalog`]'s lists. ENGINES and SELECT
/// SHIELDS open on these, not on the parts of the design shown. They stay
/// until SHIPYARDS is closed (`0x51d1b0`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastParts {
    /// The system drive (`+0x4b4`) and the warp drive (`+0x4b0`).
    engine: Option<usize>,
    warp: Option<usize>,
    /// The shield's technology and generator (`+0x4ac`, `+0x4a8`).
    shield: Option<(usize, usize)>,
    /// The speed the last system drive went in at (`+0x120`). Unlike the
    /// rest it goes with the design: each new or copied one starts without
    /// (`0x508d60`).
    speed: Option<Fixed>,
}

impl LastParts {
    /// Another design was started or copied (`0x508d60`).
    pub fn new_design(self) -> LastParts {
        LastParts {
            speed: None,
            ..self
        }
    }

    /// CONFIRM put `part` in (`0x508810`, `0x507060`, `0x5087c0`).
    fn put_in(&mut self, part: &HandPart) {
        match *part {
            HandPart::Engine { engine, speed } => {
                (self.engine, self.speed) = (Some(engine), Some(speed));
            }
            HandPart::Warp { warp } => self.warp = Some(warp),
            HandPart::Defense {
                shield: Some(shield),
                ..
            } => self.shield = Some(shield),
            _ => {}
        }
    }

    /// AUTO-BUILD made `d` from nothing (`0x504480`): what it has was just
    /// put in, and what it lacks stays as it was.
    pub fn auto_built(&mut self, catalog: &Catalog, d: &moo3_data::ShipDesign) {
        self.speed = None;
        for c in &d.items {
            match &c.item {
                Item::Engine { standard, values } => {
                    self.engine = place_of(&catalog.engines, &standard.base.application);
                    self.speed = Some(Fixed::from_raw(values[0].raw()));
                }
                Item::Warp { standard, .. } => {
                    self.warp = place_of(&catalog.warps, &standard.base.application);
                }
                // The part keeps its generator's technology in its tag
                // (`0x506c20`).
                Item::Shield { standard, tag, .. } => {
                    let tech = place_of(&catalog.shields, &standard.base.application);
                    self.shield = tech.zip(place_of(&catalog.shield_sizes, tag));
                }
                _ => {}
            }
        }
    }
}

/// What a check box turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tick {
    Mod(usize),
    Option(usize),
}

/// A drop-down's box: whether it is in the WEAPONS panel's tab rather than
/// the panel, its rect's key there, its place and size, and its lines.
struct ListBox {
    in_tab: bool,
    key: &'static str,
    at: [f32; 2],
    size: [f32; 2],
    lines: Vec<String>,
    picked: usize,
    greyed: bool,
}

/// The figures' box, its corner from the panel's and its height, and its
/// lines: their words and figures.
struct Figures {
    at: [f32; 2],
    tall: f32,
    lines: Vec<(String, String)>,
}

/// What a click on the panel leaves to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Nothing,
    Cancel,
    Confirm,
}

fn code(t: &Tag) -> String {
    t.as_str().trim().to_owned()
}

/// The place in `list` of the part with technology code `tag`.
fn place_of(list: &[Component], tag: &Tag) -> Option<usize> {
    list.iter()
        .position(|c| designer::base_of(&c.item).is_some_and(|b| b.application == *tag))
}

impl Panel {
    /// The speed box, for the mouse.
    pub fn typed_speed(&mut self) -> &mut TextField {
        &mut self.speed
    }

    /// Panel `kind` as its button opens it over design `d`, when `last`
    /// were the parts last put in.
    pub fn open(
        kind: usize,
        catalog: &Catalog,
        d: &moo3_data::ShipDesign,
        last: &LastParts,
        edition: Edition,
    ) -> Panel {
        let mut speed = TextField::new(6);
        speed.digits = true;
        let mut p = Panel {
            edition,
            kind,
            tab: DIRECT,
            tech: 0,
            second: 0,
            mods: Vec::new(),
            ticks: [false; 8],
            counts: [1, 1],
            count: 1,
            warp: false,
            engine: 0,
            speed,
            last: last.clone(),
            built: None,
            typing: false,
            armor: [0, 0],
            shield: [0, 0],
            shielded: true,
            special: 0,
            bar: Bar::default(),
            words: Bar::default(),
            open: None,
            held: None,
        };
        p.armor = [
            place_of(&catalog.armors, &d.armor_class).unwrap_or(0),
            place_of(&catalog.thicknesses, &d.armor_thickness).unwrap_or(0),
        ];
        // The design's own shield does not count (`0x51beb0`).
        let mut shown = last.shield;
        // In 1.3 they do: what shows is what CONFIRM leaves in.
        if !edition.is_original() {
            let own = d.items.iter().find_map(|c| match &c.item {
                Item::Shield { standard, tag, .. } => Some((&standard.base.application, tag)),
                _ => None,
            });
            p.shielded = own.is_some();
            shown = own
                .and_then(|(tech, size)| {
                    place_of(&catalog.shields, tech).zip(place_of(&catalog.shield_sizes, size))
                })
                .or(shown);
        }
        let (tech, size) = shown.unwrap_or((0, 0));
        if tech < catalog.shields.len() {
            p.shield[0] = tech;
        }
        if size < catalog.shield_sizes.len() {
            p.shield[1] = size;
        }
        p.engine_type(false, catalog);
        p
    }

    /// Opens one of the WEAPONS panel's tabs: every list on its first
    /// line and every count at 1 (`0x51abf0`, `0x51adb0`, `0x51afb0`). The
    /// chassis options still on show ticked in 1.3 alone.
    fn open_tab(&mut self, tab: usize, options: &[Vec<usize>; 2]) {
        self.tab = tab;
        (self.tech, self.second) = (0, 0);
        self.mods.clear();
        self.ticks = [false; 8];
        if let Some(on) = options.get(tab).filter(|_| !self.edition.is_original()) {
            for (i, tick) in self.ticks[4..].iter_mut().enumerate() {
                *tick = on.contains(&i);
            }
        }
        self.counts = [1, 1];
        self.count = 1;
    }

    /// ENGINE TYPE picked: the engine or warp drive last put in, else the
    /// first (`0x51b9e0`).
    fn engine_type(&mut self, warp: bool, catalog: &Catalog) {
        self.warp = warp;
        let last = if warp {
            self.last.warp
        } else {
            self.last.engine
        };
        let n = self.engines(catalog).len();
        self.engine_picked(last.filter(|i| *i < n).unwrap_or(0), catalog);
    }

    /// Engine or warp drive `line` picked (`0x51b7f0`): its best speed goes
    /// in the box. A system drive is made only at a speed one was put in
    /// at, and not above its best (`0x506ea0`); if it is not, STATISTICS
    /// keeps what it had.
    fn engine_picked(&mut self, line: usize, catalog: &Catalog) {
        self.engine = line;
        let top = self.top(catalog);
        if !self.warp && self.last.speed.zip(top).is_some_and(|(s, top)| s <= top) {
            self.built = Some(line);
        }
        self.best(catalog);
    }

    /// The picked system drive's best speed as it is, not rounded.
    fn top(&self, catalog: &Catalog) -> Option<Fixed> {
        match &catalog.engines.get(self.engine)?.item {
            Item::Engine { values, .. } => Some(Fixed::from_raw(values[0].raw())),
            _ => None,
        }
    }

    fn engines<'a>(&self, catalog: &'a Catalog) -> &'a [Component] {
        if self.warp {
            &catalog.warps
        } else {
            &catalog.engines
        }
    }

    /// The picked engine's best speed.
    fn most(&self, catalog: &Catalog) -> i64 {
        let engine = self.engines(catalog).get(self.engine);
        engine.map_or(0, designer::best_speed)
    }

    /// Puts the best speed in the speed box (`0x51b7f0`).
    fn best(&mut self, catalog: &Catalog) {
        self.speed.text = self.most(catalog).to_string();
        self.speed.cursor = self.speed.text.len();
    }

    /// A key while the speed box has them. A number
    /// above the best speed turns into it, and a warp drive's is always
    /// its best (`0x51b780`).
    fn key(&mut self, key: &Key, catalog: &Catalog) {
        if !self.speed.key(key) {
            self.typing = false;
        }
        let wanted = self.speed.text.parse::<i64>().unwrap_or(0);
        if self.warp || wanted > self.most(catalog) {
            self.best(catalog);
        }
    }

    /// The speed the engine goes in at.
    fn wanted_speed(&self, catalog: &Catalog) -> Fixed {
        let wanted = self.speed.text.parse::<i64>().unwrap_or(0);
        let best = self.top(catalog).unwrap_or(Fixed::ZERO);
        // The box shows the best speed rounded, which may be above it.
        if wanted >= self.most(catalog) {
            best
        } else {
            Fixed::from_int(wanted)
        }
    }

    /// What CONFIRM adds, with the chassis options `options` on.
    fn part(&self, catalog: &Catalog, options: &[Vec<usize>; 2]) -> HandPart {
        match (self.kind, self.tab) {
            (0, FIGHTERS) => HandPart::Fighter {
                weapon: self.tech,
                chassis: self.second,
                mods: self.mods.clone(),
                options: options[FIGHTERS].clone(),
                count: self.counts[0],
            },
            (0, MISSILES) => HandPart::Rack {
                warhead: self.tech,
                chassis: self.second,
                mods: self.mods.clone(),
                options: options[MISSILES].clone(),
                per_rack: self.counts[0],
                racks: self.counts[1],
            },
            (0, _) => HandPart::Weapon {
                weapon: self.tech,
                mount: self.second,
                mods: self.mods.clone(),
                count: self.count,
            },
            (1, _) if self.warp => HandPart::Warp { warp: self.engine },
            (1, _) => HandPart::Engine {
                engine: self.engine,
                speed: self.wanted_speed(catalog),
            },
            (2, _) => HandPart::Defense {
                armor: self.armor[0],
                thickness: self.armor[1],
                shield: (self.shielded && self.can_shield(catalog))
                    .then_some((self.shield[0], self.shield[1])),
            },
            _ => HandPart::Special {
                special: self.special,
            },
        }
    }

    fn can_shield(&self, catalog: &Catalog) -> bool {
        !catalog.shields.is_empty() && !catalog.shield_sizes.is_empty()
    }

    /// What each check box is for: direct fire fills them in order;
    /// missiles and fighters put up to four modifications on the left and
    /// the chassis's options on the right.
    fn slots(&self, catalog: &Catalog) -> [Option<Tick>; 8] {
        let mut out = [None; 8];
        let (mods, options) = match self.tab {
            FIGHTERS => (
                catalog.fighter_mods_for(self.tech),
                catalog.fighter_options.len(),
            ),
            MISSILES => (
                catalog.warhead_mods_for(self.tech),
                catalog.chassis_options.len(),
            ),
            _ => {
                let mods = catalog.weapon_mods_for(self.tech);
                for (slot, m) in out.iter_mut().zip(mods) {
                    *slot = Some(Tick::Mod(m));
                }
                return out;
            }
        };
        let (left, right) = out.split_at_mut(4);
        for (slot, m) in left.iter_mut().zip(mods) {
            *slot = Some(Tick::Mod(m));
        }
        for (slot, i) in right.iter_mut().zip(0..options) {
            *slot = Some(Tick::Option(i));
        }
        out
    }

    /// The words beside check box `slot`.
    fn slot_name(&self, slot: Tick, catalog: &Catalog, names: &Names) -> String {
        let (list, i) = match (slot, self.tab) {
            (Tick::Mod(i), FIGHTERS) => (&catalog.fighter_mods, i),
            (Tick::Mod(i), MISSILES) => (&catalog.warhead_mods, i),
            (Tick::Mod(i), _) => (&catalog.weapon_mods, i),
            (Tick::Option(i), FIGHTERS) => (&catalog.fighter_options, i),
            (Tick::Option(i), _) => (&catalog.chassis_options, i),
        };
        list.get(i)
            .map(|c| main_screen::part_name(names, c))
            .unwrap_or_default()
    }

    /// The panel's drop-downs.
    fn boxes(&self, catalog: &Catalog, names: &Names) -> Vec<ListBox> {
        let named = |list: &[Component]| -> Vec<String> {
            list.iter()
                .map(|c| main_screen::part_name(names, c))
                .collect()
        };
        let plain = |key, at, wide, lines, picked| ListBox {
            in_tab: false,
            key,
            at,
            size: [wide, 17.0],
            lines,
            picked,
            greyed: false,
        };
        match self.kind {
            0 => {
                let (first, second) = match self.tab {
                    FIGHTERS => (&catalog.fighter_weapons, &catalog.fighter_chassis),
                    MISSILES => (&catalog.warheads, &catalog.chassis),
                    _ => (&catalog.weapons, &catalog.mounts),
                };
                let keys = if self.tab == FIGHTERS {
                    ["_ddtech", "_ddchas"]
                } else {
                    ["EUINRect@7,30", "EUINRect@5,83"]
                };
                [
                    plain(keys[0], [7.0, 30.0], 148.0, named(first), self.tech),
                    plain(keys[1], [5.0, 83.0], 148.0, named(second), self.second),
                ]
                .map(|b| ListBox { in_tab: true, ..b })
                .into()
            }
            1 => {
                let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
                let types = vec![
                    word("SDSTXT62", "System Drive"),
                    word("SDSTXT63", "Warp Engines"),
                ];
                let engines = named(self.engines(catalog));
                vec![
                    plain(
                        "_ddeng",
                        [150.0, 20.0],
                        200.0,
                        types,
                        usize::from(self.warp),
                    ),
                    plain("_ddtech", [150.0, 55.0], 200.0, engines, self.engine),
                ]
            }
            2 => {
                let (tech, size) = (named(&catalog.shields), named(&catalog.shield_sizes));
                let none = tech.is_empty();
                let unsized_ = none || size.is_empty();
                vec![
                    plain(
                        "_ddtop@36,56",
                        [48.0, 66.0],
                        142.0,
                        named(&catalog.armors),
                        self.armor[0],
                    ),
                    plain(
                        "_ddbot@36,107",
                        [48.0, 117.0],
                        142.0,
                        named(&catalog.thicknesses),
                        self.armor[1],
                    ),
                    ListBox {
                        greyed: none,
                        ..plain("_ddtop@45,58", [304.0, 68.0], 142.0, tech, self.shield[0])
                    },
                    ListBox {
                        greyed: unsized_,
                        ..plain("_ddbot@44,107", [303.0, 117.0], 142.0, size, self.shield[1])
                    },
                ]
            }
            _ => Vec::new(),
        }
    }

    /// Line `line` of drop-down `k` picked.
    fn pick(&mut self, k: usize, line: usize, catalog: &Catalog) {
        match (self.kind, k) {
            // A technology clears its modifications' ticks; direct fire
            // goes back to the first mount and to one weapon as well,
            // whatever HOW MANY? shows (`0x5191b0`, `0x519550`,
            // `0x51a000`). Chassis options stay on.
            (0, 0) => {
                self.tech = line;
                self.mods.clear();
                if self.tab == DIRECT {
                    self.ticks = [false; 8];
                    self.second = 0;
                    // 1.3 keeps what HOW MANY? shows.
                    if self.edition.is_original() {
                        self.count = 1;
                    }
                } else {
                    self.ticks[..4].fill(false);
                }
            }
            (0, _) => self.second = line,
            (1, 0) => self.engine_type(line == 1, catalog),
            (1, _) => self.engine_picked(line, catalog),
            (2, 0 | 1) => self.armor[k] = line,
            (2, _) => self.shield[k - 2] = line,
            _ => {}
        }
    }

    /// Turns check box `i` on or off (`0x518b50`).
    fn tick(&mut self, i: usize, slot: Tick, options: &mut [Vec<usize>; 2]) {
        self.ticks[i] = !self.ticks[i];
        let (list, m) = match slot {
            Tick::Mod(m) => (&mut self.mods, m),
            Tick::Option(m) => (&mut options[self.tab.min(MISSILES)], m),
        };
        list.retain(|x| *x != m);
        if self.ticks[i] {
            list.push(m);
        }
    }

    /// An arrow of spinner `which` pressed: the number goes 1 up or down,
    /// from 1 to 999.
    fn spin(&mut self, which: usize, up: bool) {
        let n = self.counts[which];
        let n = if up { n + 1 } else { n.saturating_sub(1) };
        self.counts[which] = n.clamp(1, MOST);
        if which == 0 {
            self.count = self.counts[0];
        }
    }

    /// The spinners' places in the tab and their rects' keys.
    fn spinners(&self) -> &'static [([f32; 2], &'static str)] {
        match self.tab {
            FIGHTERS => &[([7.0, 132.0], "_spin@7,132")],
            MISSILES => &[
                ([7.0, 151.0], "EUINRect@7,151"),
                ([81.0, 151.0], "EUINRect@81,151"),
            ],
            _ => &[([7.0, 132.0], "EUINRect@7,132")],
        }
    }

    /// The open drop-down's list, over the panel at `at`.
    fn list(&self, at: [f32; 2], catalog: &Catalog, names: &Names) -> Option<Dropdown> {
        let k = self.open?;
        let b = self.boxes(catalog, names).into_iter().nth(k)?;
        let lines = b.lines.into_iter().map(Into::into).collect();
        let from = if b.in_tab { TAB_AT } else { [0.0; 2] };
        let at = [at[0] + from[0] + b.at[0], at[1] + from[1] + b.at[1]];
        Some(Dropdown::open(at, b.size, lines, b.picked))
    }

    /// The panel's words, ticks and greyed parts, and its tab's.
    fn views(&self, catalog: &Catalog, names: &Names) -> [View; 2] {
        let (mut v, mut tab) = (View::default(), View::default());
        for b in self.boxes(catalog, names) {
            let v = if b.in_tab { &mut tab } else { &mut v };
            let words = b.lines.get(b.picked).cloned().unwrap_or_default();
            v.texts.insert(b.key.into(), words);
            if b.greyed {
                v.buttons.insert(b.key.into(), 3);
            }
        }
        match self.kind {
            0 => {
                // The panel carries DIRECT FIRE's tab; the open tab is
                // laid out by itself.
                v.hide = vec![TABS[DIRECT].into(), TAB_STRIPS[DIRECT].into()];
                v.open = Some(TABS[self.tab].into());
                // A shut tab's words are grey (hook flag `0x40`); the layout
                // has this one, its first open, white.
                if self.tab != DIRECT {
                    v.colours.insert(DIRECT_WORDS.into(), SHUT_TAB);
                }
                let slots = self.slots(catalog);
                for (i, (slot, [x, y])) in slots.iter().zip(TICKS).enumerate() {
                    let key = format!("EUINRect@{x},{y}");
                    match slot {
                        Some(s) => {
                            let words = self.slot_name(*s, catalog, names);
                            tab.texts.insert(format!("{key}/@22,0"), words);
                            tab.checks
                                .insert(format!("EUINRect@170,26/{key}"), self.ticks[i]);
                        }
                        // Its box without a tick is no box at all; the
                        // first one's words say there is nothing.
                        None if i == 0 && slots.iter().all(Option::is_none) => {
                            let none = names.strings.get("SDSTXT38");
                            let none = none.unwrap_or("NO MODIFICATIONS AVAILABLE");
                            tab.texts.insert(format!("{key}/@22,0"), none.into());
                        }
                        None => tab.hide.push(key),
                    }
                }
                for ((_, key), n) in self.spinners().iter().zip(self.counts) {
                    tab.texts
                        .insert(format!("{key}/EUINRect@0,-1"), n.to_string());
                }
            }
            1 => {
                v.texts
                    .insert("_speed".into(), self.speed.shown(self.typing));
                v.texts.insert(
                    "_maxspd/@96,0".into(),
                    if self.engines(catalog).is_empty() {
                        String::new()
                    } else {
                        self.most(catalog).to_string()
                    },
                );
            }
            2 => {
                let can = self.can_shield(catalog);
                v.checks
                    .insert("_shields/EUINRect".into(), self.shielded && can);
                if !can {
                    v.buttons.insert("_shields/EUINRect".into(), 3);
                }
            }
            _ => {
                let picked = catalog.specials.get(self.special);
                let name = picked.map(|c| main_screen::part_name(names, c));
                v.texts
                    .insert("_shpinfo/@4,20".into(), name.unwrap_or_default());
                v.sizes.insert("@4,20".into(), [240.0, 16.0]);
                let words = picked
                    .and_then(|c| designer::base_of(&c.item))
                    .and_then(|b| names.part_words(&code(&b.application)));
                v.texts
                    .insert(WORDS.into(), words.unwrap_or_default().into());
                v.scroll.insert(WORDS.into(), self.words);
                let fit = special_fit(catalog.specials.len());
                self.bar.show_thumb(LIST_THUMB, fit, &mut v);
            }
        }
        [v, tab]
    }

    /// The figures' lines and the box they go in, from the panel's corner.
    fn figures(
        &self,
        catalog: &Catalog,
        options: &[Vec<usize>; 2],
        names: &Names,
    ) -> Option<Figures> {
        let one = if self.kind == 1 && !self.warp {
            // In 1.3 the one picked, put in before or not.
            let picked = (!self.edition.is_original()).then_some(self.engine);
            catalog.engines.get(picked.or(self.built)?)?.clone()
        } else {
            self.part(catalog, options).one(catalog)?
        };
        let lines = main_screen::part_lines(names, &one, self.edition)
            .into_iter()
            .filter(|l| FIGURES.contains(&l.0))
            .map(|l| (l.1, l.2))
            .collect();
        let (at, tall) = match self.kind {
            0 => ([TAB_AT[0] + 155.0, TAB_AT[1] + 136.0], 44.0),
            _ => ([150.0, 138.0], 54.0),
        };
        Some(Figures { at, tall, lines })
    }

    /// The layouts the panel is made of, with their corners: itself, and
    /// for WEAPONS its open tab.
    fn layers<'a>(&self, all: &'a Layouts, at: [f32; 2]) -> Vec<(&'a Layout, [f32; 2])> {
        let mut out: Vec<_> = find(all, PANELS[self.kind])
            .map(|l| (l, at))
            .into_iter()
            .collect();
        if self.kind == 0 {
            let at = [at[0] + TAB_AT[0], at[1] + TAB_AT[1]];
            out.extend(find(all, TABS[self.tab]).map(|l| (l, at)));
        }
        out
    }

    /// Closes the open list; whether one was.
    pub fn close_list(&mut self) -> bool {
        self.open.take().is_some()
    }

    /// A click at `q` on the panel at `at`: `None` when it is beside it.
    #[allow(clippy::too_many_arguments)]
    fn click(
        &mut self,
        q: [f32; 2],
        right: bool,
        all: &Layouts,
        at: [f32; 2],
        catalog: &Catalog,
        options: &mut [Vec<usize>; 2],
        names: &Names,
    ) -> Option<Act> {
        // An open list takes the click: a line is picked, anywhere else
        // closes it.
        if let Some(list) = self.list(at, catalog, names) {
            if let (Some(k), Some(line)) = (self.open, list.line_at(q)) {
                self.pick(k, line, catalog);
            }
            self.open = None;
            screen::set_pressed(dropdown::CLOSE);
            return Some(Act::Nothing);
        }
        self.open = None;
        self.typing = false;
        self.held = None;
        let views = self.views(catalog, names);
        let mut on = None;
        for (i, (layout, corner)) in self.layers(all, at).into_iter().enumerate() {
            let areas = screen::areas(layout, corner, &views[i]);
            if i == 0 && !areas.first().is_some_and(|a| a.contains(q)) {
                return None;
            }
            if let Some(a) = screen::hit(&areas, q) {
                on = Some((
                    i == 1,
                    [a.at[0] - corner[0], a.at[1] - corner[1]],
                    a.clone(),
                ));
            }
        }
        let p = [q[0] - at[0], q[1] - at[1]];
        if self.kind == 1 && inside(p, [150.0, 89.0], [122.0, 20.0]) {
            self.typing = true;
            return Some(Act::Nothing);
        }
        if self.kind == 3 {
            self.special_click(p, catalog);
        }
        let Some((in_tab, spot, area)) = on else {
            return Some(Act::Nothing);
        };
        if let Some(tab) = area
            .opens
            .as_deref()
            .and_then(|o| TABS.iter().position(|t| *t == o))
        {
            self.open_tab(tab, options);
            return Some(Act::Nothing);
        }
        if !in_tab && near(spot, CANCEL[self.kind]) {
            return Some(Act::Cancel);
        }
        if !in_tab && near(spot, CONFIRM[self.kind]) {
            return Some(Act::Confirm);
        }
        let boxes = self.boxes(catalog, names);
        let listed = boxes
            .iter()
            .position(|b| b.in_tab == in_tab && near(spot, b.at));
        if let Some(k) = listed {
            // The box takes the left button alone.
            if !right && !boxes[k].greyed && !boxes[k].lines.is_empty() {
                self.open = Some(k);
            }
            return Some(Act::Nothing);
        }
        if in_tab {
            let slots = self.slots(catalog);
            for (i, t) in TICKS.iter().enumerate() {
                if near(spot, [TICKS_AT[0] + t[0], TICKS_AT[1] + t[1]]) {
                    if let Some(slot) = slots[i] {
                        self.tick(i, slot, options);
                    }
                }
            }
            for (i, (corner, _)) in self.spinners().iter().enumerate() {
                for (arrow, up) in ARROWS.iter().zip([true, false]) {
                    if near(spot, [corner[0] + arrow[0], corner[1] + arrow[1]]) {
                        self.spin(i, up);
                        self.held = (!right).then_some((i, up));
                    }
                }
            }
        } else if self.kind == 2 && near(spot, [302.0, 149.0]) && self.can_shield(catalog) {
            self.shielded = !self.shielded;
        }
        Some(Act::Nothing)
    }

    /// Whether `q` is on the arrow held down, on the panel at `at`.
    fn on_held(&self, q: [f32; 2], all: &Layouts, at: [f32; 2]) -> bool {
        let Some((which, up)) = self.held else {
            return false;
        };
        let (Some((corner, _)), Some(&(tab, tab_at))) =
            (self.spinners().get(which), self.layers(all, at).get(1))
        else {
            return false;
        };
        let arrow = ARROWS[usize::from(!up)];
        let spot = [0, 1].map(|i| tab_at[i] + corner[i] + arrow[i]);
        let areas = screen::areas(tab, tab_at, &View::default());
        areas.iter().any(|a| near(a.at, spot) && a.contains(q))
    }

    /// The wheel turned `by` presses of an arrow at `p` from the panel's corner: whether
    /// it was over the SPECIALS list or its description.
    fn wheel(&mut self, p: [f32; 2], by: isize, specials: usize) -> bool {
        if self.kind != 3 {
            return false;
        }
        if inside(p, LIST_WHEEL[0], LIST_WHEEL[1]) {
            self.bar = self.bar.step(by, special_fit(specials));
        } else if inside(p, WORDS_WHEEL[0], WORDS_WHEEL[1]) {
            self.words = screen::scroll_step(WORDS, self.words, by);
        } else {
            return false;
        }
        true
    }

    /// A click at `p` from the SPECIALS panel's corner: a row of its list,
    /// the list's scroll bar or the description's.
    fn special_click(&mut self, p: [f32; 2], catalog: &Catalog) {
        let n = catalog.specials.len();
        let fit = special_fit(n);
        if inside(p, LIST_AT, [ROW[0], LIST_BAR_TALL]) {
            let row = ((p[1] - LIST_AT[1] + self.bar.above(fit)) / ROW[1]) as usize;
            if row < n {
                self.special = row;
                self.words = Bar::default();
                screen::set_pressed(screen::LIST_PICK);
            }
        } else if inside(p, LIST_BAR, [15.0, LIST_BAR_TALL]) {
            self.bar = self.bar.press(p[1] - LIST_BAR[1], fit);
        } else if inside(p, WORDS_BAR, [15.0, WORDS_BAR_TALL]) {
            let y = p[1] - WORDS_BAR[1];
            self.words = screen::bar_pressed(y, WORDS, self.words);
        }
    }

    /// The panel's pictures.
    fn pieces(
        &self,
        all: &Layouts,
        at: [f32; 2],
        catalog: &Catalog,
        options: &[Vec<usize>; 2],
        names: &Names,
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let views = self.views(catalog, names);
        for ((layout, corner), view) in self.layers(all, at).into_iter().zip(&views) {
            out.extend(screen::lay_out(layout, corner, view, paint));
        }
        if self.kind == 0 {
            if let Some(strip) = find(all, TAB_STRIPS[self.tab]) {
                let at = [at[0] + TAB_AT[0], at[1] + TAB_AT[1]];
                out.extend(screen::lay_out(strip, at, &View::default(), paint));
            }
        }
        let root = |name| {
            let l = find(all, name)?;
            Some((l, l.roots().next()?))
        };
        if let (Some((l, line)), Some(f)) = (root(FIGURE), self.figures(catalog, options, names)) {
            let deep = (f.tall / FIGURE_SIZE[1]) as usize;
            for (i, (title, figure)) in f.lines.into_iter().enumerate() {
                let (column, row) = ((i / deep) as f32, (i % deep) as f32);
                let spot = [
                    at[0] + f.at[0] + column * (FIGURE_SIZE[0] + FIGURE_GAP),
                    at[1] + f.at[1] + row * FIGURE_SIZE[1],
                ];
                let mut view = View::default();
                view.texts.insert(FIGURE_NAME.into(), title);
                view.texts.insert(format!("{FIGURE_NAME}#2"), figure);
                out.extend(screen::lay_out_node_at(l, line, spot, &view, paint));
            }
        }
        if let (3, Some((l, row))) = (self.kind, root("SpecialBoxEntry")) {
            let n = catalog.specials.len();
            let above = self.bar.above(special_fit(n));
            let top = at[1] + LIST_AT[1];
            let mut rows = Vec::new();
            for (i, down) in showing(&vec![ROW[1]; n], above, LIST_BAR_TALL) {
                let c = &catalog.specials[i];
                let spot = [at[0] + LIST_AT[0], top + down];
                let mut view = View::default();
                view.texts
                    .insert("@0,0".into(), main_screen::part_name(names, c));
                if i == self.special {
                    view.tiles.insert(String::new(), PICKED.into());
                }
                rows.extend(screen::lay_out_node_at(l, row, spot, &view, paint));
                // Picked as the button is let go (`0x51c480`).
                let boxed = [at[0] + LIST_AT[0], top];
                let line = screen::row("SpecialBoxEntry", spot, ROW);
                screen::shown_in(boxed, [ROW[0], LIST_BAR_TALL], [line]);
            }
            let (lo, hi) = ([f32::MIN, top], [f32::MAX, top + LIST_BAR_TALL]);
            let cut = |p| crate::image::clipped(p, lo, hi);
            out.extend(rows.into_iter().filter_map(cut));
        }
        if let Some(list) = self.list(at, catalog, names) {
            out.extend(list.pictures(paint));
        }
        out
    }
}

/// How the SPECIALS list of `n` rows fits its box.
fn special_fit(n: usize) -> Fit {
    // The rect round list and bar has an edge of a pixel.
    Fit::even(n, ROW[1], LIST_BAR_TALL + 2.0).on_track(LIST_BAR_TALL - 30.0)
}

fn find<'a>(all: &'a Layouts, name: &str) -> Option<&'a Layout> {
    all.get(&name.to_ascii_lowercase())
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5
}

fn inside(p: [f32; 2], at: [f32; 2], size: [f32; 2]) -> bool {
    (0..2).all(|i| p[i] >= at[i] && p[i] < at[i] + size[i])
}

/// Where the shipyards' screen, laid out at `origin`, has the panels.
fn panel_at(design: &Layout, origin: [f32; 2]) -> Option<[f32; 2]> {
    let areas = screen::areas(design, origin, &View::default());
    Some(areas.iter().find(|a| a.name == PANEL_AT)?.at)
}

/// Greys and lights the screen under an open panel (`0x51b170`): +, - and
/// REMOVE ITEM, AUTO-BUILD, CONFIRM DESIGN and the tab that is not open
/// (`current`: CURRENT DESIGNS is) cannot be used, and the panel's own button
/// is lit.
pub fn cover(v: &mut View, kind: usize, current: bool) {
    let (tab, words) = if current {
        (NEW_TAB, NEW_TAB_WORDS)
    } else {
        (OTHER_TAB, OTHER_TAB_WORDS)
    };
    let greyed = main_screen::PART_BUTTONS.into_iter().chain([
        main_screen::AUTO_BUILD,
        main_screen::CONFIRM_AT,
        tab,
    ]);
    for key in greyed {
        v.buttons.insert(key.into(), 3);
    }
    v.colours.insert(words.into(), screen::GREYED_WORDS);
    v.buttons.insert(PANEL_BUTTONS[kind].into(), 2);
}

/// Greys Hide Obsolete and MARK OBSOLETE in CURRENT DESIGNS' own layout
/// under an open panel. The list and its filters stay as they are; in 1.3
/// the filters are grey too, or the line picked would be another design's.
pub fn cover_list(v: &mut View, edition: Edition) {
    if !edition.is_original() {
        for filter in main_screen::DESIGN_FILTER_BOXES {
            v.buttons.insert(filter.into(), 3);
        }
    }
    for (button, words) in [
        (main_screen::HIDE_OBSOLETE, "_chStl/@21,1"),
        (main_screen::MARK_OBSOLETE, "_cbauto/@4,2"),
    ] {
        v.buttons.insert(button.into(), 3);
        v.colours.insert(words.into(), screen::GREYED_WORDS);
    }
}

/// The kind of the panel that is there, open or on its way: it covers the
/// screen until it is shut.
pub fn held(nd: &NewDesign) -> Option<usize> {
    let open = nd.panel.as_ref().map(|p| p.kind);
    nd.slide.way().map_or(open, |(kind, _)| Some(*kind))
}

/// Moves the panels on to `at`: whether one is now open, or shut.
pub fn step(nd: &mut NewDesign, at: std::time::Instant, speed: f32) -> Option<bool> {
    let want = nd.panel.as_ref().map(|p| (p.kind, crate::slide::OPEN));
    nd.slide.step(want, at, speed).done
}

/// Where the panel on its way is, laid out with the screen at `origin`.
fn sliding(
    all: &Layouts,
    (design, origin): (&Layout, [f32; 2]),
    nd: &NewDesign,
) -> Option<crate::slide::Place> {
    let (&kind, way) = nd.slide.way()?;
    let areas = screen::areas(design, origin, &View::default());
    let room = areas.iter().find(|a| a.name == PANEL_AT)?;
    let (node, at) = button(design, origin, kind)?;
    let size = |name: &str| find(all, name)?.roots().next()?.size();
    let strut = size(STRUTS[kind])?;
    let aperture = crate::slide::Aperture {
        room: (room.at, room.size),
        tab: (at, node.size()?),
        panel: (room.at, size(PANELS[kind])?),
        // The tabs' flags `0x100` and `0x200` make the slit three longer.
        strut: strut.map(|s| s + 3.0),
        sideways: true,
    };
    Some(aperture.at(way))
}

/// The open panel's pictures over its button, and over both the strut that
/// joins them, as a department's: it covers the button's arrow and the
/// panel's edge.
pub fn pieces(
    all: &Layouts,
    (design, origin): (&Layout, [f32; 2]),
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    nd: &NewDesign,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let Some(kind) = held(nd) else {
        return Vec::new();
    };
    let catalog = main_screen::shown_empire(state, player)
        .and_then(|id| state.empire(id))
        .and_then(|e| main_screen::design_catalog(state, e));
    let (Some((catalog, _)), Some(at)) = (catalog, panel_at(design, origin)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some((button, at)) = button(design, origin, kind) {
        let mut view = View::default();
        cover(&mut view, kind, nd.current);
        out.extend(screen::lay_out_node_at(design, button, at, &view, paint));
    }
    // On its way a panel is only its ground.
    if nd.slide.moving() {
        let ground = paint.picture(GROUND);
        if let Some((ground, (at, size))) = ground.zip(sliding(all, (design, origin), nd)) {
            screen::cover_rect(at, size);
            out.extend(Placed::nine_slice(&ground, at, size));
        }
    } else if let Some(panel) = &nd.panel {
        out.extend(panel.pieces(all, at, &catalog, &nd.chassis_options, names, paint));
    }
    if let Some(strut) = find(all, STRUTS[kind]) {
        let parts = screen::lay_out(strut, at, &View::default(), paint);
        out.extend(unsqueezed(parts));
    }
    out
}

/// A strut's halves at their own size: it is narrower than its picture, and
/// the original leaves out the middle, so the line down it lies on the
/// panel's edge.
fn unsqueezed(mut parts: Vec<Placed>) -> Vec<Placed> {
    let left = parts.iter().map(|p| p.at[0]).fold(f32::MAX, f32::min);
    for p in &mut parts {
        let (wide, room) = (p.image.width, p.size[0].round() as u32);
        if wide > room {
            let from = if p.at[0] > left { wide - room } else { 0 };
            p.image = p.image.crop(from, 0, room, p.image.height);
        }
    }
    parts
}

/// The button that opens panel `kind`, and where it is.
fn button(design: &Layout, origin: [f32; 2], kind: usize) -> Option<(&Node, [f32; 2])> {
    let area = screen::areas(design, origin, &View::default())
        .into_iter()
        .find(|a| a.opens.as_deref() == Some(PANELS[kind]))?;
    let node = design.nodes.iter().find(|n| {
        n.kind == Kind::Rect
            && n.position()
                .is_some_and(|[x, y]| format!("EUINRect@{x},{y}") == PANEL_BUTTONS[kind])
            && n.size() == Some(area.size)
    })?;
    Some((node, area.at))
}

/// Whether area `a` is one an open panel greys, on CURRENT DESIGNS or not.
fn greyed(a: &Area, current: bool) -> bool {
    let tab = if current {
        main_screen::NEW_DESIGN_TAB
    } else {
        main_screen::CURRENT_DESIGNS_TAB
    };
    a.opens.as_deref() == Some(tab)
        || a.name == main_screen::AUTO_BUILD
        || [main_screen::CONFIRM_DESIGN, main_screen::REMOVE_ITEM]
            .iter()
            .any(|w| a.label.eq_ignore_ascii_case(w))
        || a.name == "EUINRect" && a.size == [21.0, 21.0]
}

/// A click at `q` on SHIP DESIGN: the four buttons open and shut their
/// panels, and an open panel takes what is on it. Whether it was theirs.
#[allow(clippy::too_many_arguments)]
pub fn click(
    q: [f32; 2],
    right: bool,
    all: &Layouts,
    (design, origin): (&Layout, [f32; 2]),
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    nd: &mut NewDesign,
) -> bool {
    let catalog = main_screen::shown_empire(state, player)
        .and_then(|id| state.empire(id))
        .and_then(|e| main_screen::design_catalog(state, e));
    let (Some((catalog, _)), Some(at)) = (catalog, panel_at(design, origin)) else {
        return false;
    };
    // While a panel is on its way it takes what falls on it, and the tabs
    // and what it greys do nothing (`0x736700`, `0x51b170`).
    if nd.slide.moving() {
        let slab = sliding(all, (design, origin), nd);
        let areas = screen::areas(design, origin, &View::default());
        let on = screen::hit(&areas, q);
        let tab = |a: &Area| a.opens.as_deref().is_some_and(|o| PANELS.contains(&o));
        return slab.is_some_and(|(at, size)| inside(q, at, size))
            || on.is_some_and(|a| tab(a) || greyed(a, nd.current));
    }
    if let (Some(panel), true) = (&mut nd.panel, nd.draft.is_some()) {
        let options = &mut nd.chassis_options;
        match panel.click(q, right, all, at, &catalog, options, names) {
            Some(Act::Nothing) => return true,
            Some(Act::Cancel) => {
                nd.panel = None;
                return true;
            }
            Some(Act::Confirm) => {
                confirm(nd, &catalog);
                return true;
            }
            None => {}
        }
    }
    let areas = screen::areas(design, origin, &View::default());
    let Some(on) = screen::hit(&areas, q) else {
        return false;
    };
    let kind = on
        .opens
        .as_deref()
        .and_then(|o| PANELS.iter().position(|p| *p == o));
    let Some(kind) = kind else {
        return nd.panel.is_some() && greyed(on, nd.current);
    };
    // Greyed after CONFIRM DESIGN (`0x516950`).
    if nd.confirmed {
        return true;
    }
    if nd.panel.as_ref().is_some_and(|p| p.kind == kind) {
        nd.panel = None;
        return true;
    }
    main_screen::start_design(state, player, nd);
    // A panel notes as it opens whether CONFIRM DESIGN is grey, to leave it
    // so once shut (`0x51b31f`). Opened from another panel it is: nothing is
    // lit between the two. Not so in 1.3.
    nd.confirm_stuck |= nd.panel.is_some() && nd.edition.is_original();
    open(nd, kind, &catalog);
    true
}

/// Opens panel `kind` over the design worked on, if there is one.
fn open(nd: &mut NewDesign, kind: usize, catalog: &Catalog) {
    let edition = nd.edition;
    nd.panel = nd.draft.as_ref().map(|d| {
        if edition.is_original() {
            return Panel::open(kind, catalog, &d.design, &nd.last_parts, edition);
        }
        let known = designer::Draft::of_known(catalog, &d.design);
        Panel::open(kind, catalog, &known.design, &nd.last_parts, edition)
    });
}

/// CONFIRM on the open panel: what is picked in it goes in the design, and
/// the panel shuts.
fn confirm(nd: &mut NewDesign, catalog: &Catalog) {
    let Some(panel) = nd.panel.take() else { return };
    let part = panel.part(catalog, &nd.chassis_options);
    // ADD SHIELDS unticked takes them out in 1.3 alone.
    let bare = !panel.edition.is_original()
        && panel.can_shield(catalog)
        && matches!(part, HandPart::Defense { shield: None, .. });
    let mut done = false;
    nd.change(catalog, |d| {
        if bare {
            designer::remove_shields(d);
        }
        done = designer::add_by_hand(d, catalog, &part);
        done
    });
    if done {
        nd.last_parts.put_in(&part);
    }
    nd.part_pick = 0;
    nd.show_whole();
}

/// Whether an arrow of a count is held down.
pub fn holding(nd: &NewDesign) -> bool {
    nd.panel.as_ref().is_some_and(|p| p.held.is_some())
}

/// Whether the pointer at `q` is on the arrow held down: off it the count
/// stands still.
pub fn on_held(
    q: [f32; 2],
    all: &Layouts,
    (design, origin): (&Layout, [f32; 2]),
    nd: &NewDesign,
) -> bool {
    let at = panel_at(design, origin);
    let panel = nd.panel.as_ref().zip(at);
    panel.is_some_and(|(p, at)| p.on_held(q, all, at))
}

/// One more step of the arrow held down (`0x6fff80`).
pub fn held_step(nd: &mut NewDesign) {
    if let Some(p) = &mut nd.panel {
        if let Some((which, up)) = p.held {
            p.spin(which, up);
        }
    }
}

/// The button let go.
pub fn let_go(nd: &mut NewDesign) {
    if let Some(p) = &mut nd.panel {
        p.held = None;
    }
}

/// How many specials the player's empire can design with.
pub fn specials(state: &GameState, player: Option<EmpireId>) -> usize {
    main_screen::shown_empire(state, player)
        .and_then(|id| state.empire(id))
        .and_then(|e| main_screen::design_catalog(state, e))
        .map_or(0, |(catalog, _)| catalog.specials.len())
}

/// Whether `q` is on the item panel that is open or on its way, laid out with
/// the screen at `origin`.
pub fn over(
    q: [f32; 2],
    all: &Layouts,
    (design, origin): (&Layout, [f32; 2]),
    nd: &NewDesign,
) -> bool {
    let open = || {
        let at = panel_at(design, origin)?;
        let root = find(all, PANELS[nd.panel.as_ref()?.kind])?.roots().next()?;
        Some((at, root.size()?))
    };
    let place = if nd.slide.moving() {
        sliding(all, (design, origin), nd)
    } else {
        open()
    };
    place.is_some_and(|(at, size)| inside(q, at, size))
}

/// The wheel turned `by` presses of an arrow at `q` over an open panel: whether its
/// SPECIALS list or description took it.
pub fn wheel(
    q: [f32; 2],
    by: isize,
    (design, origin): (&Layout, [f32; 2]),
    state: &GameState,
    player: Option<EmpireId>,
    nd: &mut NewDesign,
) -> bool {
    if nd.slide.moving() {
        return false;
    }
    let (Some(at), Some(panel)) = (panel_at(design, origin), &mut nd.panel) else {
        return false;
    };
    let p = [q[0] - at[0], q[1] - at[1]];
    panel.wheel(p, by, specials(state, player))
}

/// A key while the ENGINES panel's speed box has them.
pub fn key(key: &Key, state: &GameState, player: Option<EmpireId>, nd: &mut NewDesign) {
    let catalog = main_screen::shown_empire(state, player)
        .and_then(|id| state.empire(id))
        .and_then(|e| main_screen::design_catalog(state, e));
    if let (Some(panel), Some((catalog, _))) = (&mut nd.panel, catalog) {
        panel.key(key, &catalog);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_v13;
