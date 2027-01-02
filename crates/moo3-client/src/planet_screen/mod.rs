//! The planet information screen (`Planet_information`): the planet, its
//! figures, and the panels its headings open.
//!
//! The original opens one larger panel at a time over the small ones
//! (`LSACRBTN` headings), each made of a background, its content and its
//! heading, all seated so their foot stays where the small panel's was.
//! See `docs/reverse-engineering/ui-layouts.md`, "Planet information".
//!
//! Everything here is laid out as [`Layer`]s, which the drawing
//! ([`PlanetScreen::pieces`]) and the clicks ([`PlanetScreen::press`])
//! both read. Nothing here changes the game: a click gives back a
//! [`Command`].

use std::collections::{BTreeMap, HashMap};

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::layout::{Kind, Layout, Node};
use moo3_data::rules::PlanetPictures;
use moo3_sim::system::Planet;
use moo3_sim::{Command, GameState};

use crate::dropdown::{Dropdown, Item};
use crate::image::{clipped, Image, Placed};
use crate::main_screen::{self as ms, Names};
use crate::screen::{self, Align, Area, Painter, TextStyle, View};
use crate::scroll_bar::{self, Bar, Fit};
use crate::setup::{Key, TextField};
use crate::slide::Drawer;

mod economics;
mod funds;
mod info;
mod military;
mod slides;
mod structures;

pub use economics::{system_panel, SystemPanel, SystemPress};
#[cfg(test)]
mod tests;

pub use info::{row_spots, RowSpot};
pub use military::ForcePick;
pub(crate) use military::{family_of, graphic, ship_picture, unit_icon, FAMILIES, SHIP_POSE};
pub use slides::tab_sound;

/// Layouts by lowercase name.
pub type Layouts = HashMap<String, Layout>;

/// Where the screen's layout goes: the corner of the map display, as the
/// original hangs it (`0x491d30`). Every corner below counts its 2 across.
pub const ORIGIN: [f32; 2] = [2.0, 22.0];

/// Where the star's lower right quarter goes, and its size.
pub const STAR_AT: [f32; 2] = [2.0, 22.0];
pub const STAR_SIZE: f32 = 64.0;

/// The RENAME box, its field and its two buttons.
const RENAME_LAYOUT: &str = "Planet_RenameObject";

/// What the screen reads of the game.
#[derive(Clone, Copy)]
pub struct Game<'a> {
    pub state: &'a GameState,
    pub names: &'a Names,
    pub player: Option<EmpireId>,
    pub star: usize,
    pub orbit: u8,
    pub queued: &'a [Command],
    pub layouts: &'a Layouts,
    pub pictures: Option<&'a PlanetPictures>,
    /// Whether a Shift key is down.
    pub shift: bool,
    /// Who starved on the last turn ([`moo3_sim::TurnReport::starved`]).
    pub starved: &'a [(StarId, u8, Fixed)],
}

impl<'a> Game<'a> {
    /// How many people starved here on the last turn, which only a game of
    /// version 1.3 tells apart from their growth (original bug 105).
    fn starved_here(&self) -> Fixed {
        let here = |s: &&(StarId, u8, Fixed)| (s.0, s.1) == (self.star_id(), self.orbit);
        let found = self.starved.iter().find(here);
        found
            .filter(|_| !self.state.edition.is_original())
            .map_or(Fixed::ZERO, |s| s.2)
    }

    fn at(&self) -> (usize, u8) {
        (self.star, self.orbit)
    }

    fn star_id(&self) -> StarId {
        StarId(u32::try_from(self.star).unwrap_or(u32::MAX))
    }

    fn me(&self) -> Option<EmpireId> {
        ms::shown_empire(self.state, self.player)
    }

    fn system(&self) -> Option<&'a moo3_sim::system::StarSystem> {
        self.state.galaxy.systems.get(self.star)?.as_ref()
    }

    /// The planet, while it is the viewer's.
    fn planet(&self) -> Option<&'a Planet> {
        let me = self.me()?;
        let mut all = self.system()?.planets.iter();
        all.find(|p| p.orbit == self.orbit && p.owner == Some(me))
    }

    fn layout(&self, name: &str) -> Option<&'a Layout> {
        self.layouts.get(&name.to_ascii_lowercase())
    }

    fn word(&self, key: &str, or: &str) -> String {
        self.names.strings.get(key).unwrap_or(or).trim().to_owned()
    }

    fn list(&self, name: &str, i: usize) -> Option<String> {
        self.names.strings.list(name)?.get(i).cloned()
    }

    fn list_or(&self, name: &str, i: usize, or: &str) -> String {
        self.list(name, i).unwrap_or_else(|| or.to_owned())
    }

    /// A string with `%name%`s filled in; `%name:0.1%` asks for decimals,
    /// which the value already has.
    fn fill(&self, key: &str, or: &str, with: &[(&str, String)]) -> String {
        let mut out = self.names.strings.get(key).unwrap_or(or).to_owned();
        for (name, value) in with {
            for tail in ["", ":0.1", ":0.2"] {
                out = out.replace(&format!("%{name}{tail}%"), value);
            }
        }
        out
    }
}

/// The larger panels, one open at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Economics,
    Military,
    Environment,
    Classes,
    Demographics,
    Structures,
}

/// The headings that open each panel (`LSACRBTN`).
const OPENERS: [(&str, Panel); 5] = [
    ("ToPF2Btn", Panel::Economics),
    ("ToMlInf2", Panel::Military),
    ("ToPlEnv2", Panel::Environment),
    ("ToPltCl2", Panel::Classes),
    ("ToDmInf2", Panel::Demographics),
];
/// The buttons that close them again.
const CLOSERS: [&str; 4] = ["ToPF1Btn", "ToPlEnv1", "ActivBtn", "ClseBtnR"];

/// A drop-down whose list is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    /// ENVIRONMENT's View Specific to.
    Species,
    /// CLASSIFICATION 1 or 2.
    Class(u8),
    /// PLANETARY INFRASTRUCTURE's list of what to add.
    Offer,
}

/// What a click on a row or a drawn part does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Planet(u8),
    Force(ForcePick),
    /// The arrow of a force's branch: folds it up or opens it.
    Fold(ForcePick),
    Structure(structures::Line),
    /// The PLANETARY: heading of the same list.
    Planetary,
    /// An offer of the open build list, and how many.
    Build(economics::Choice, u8),
    /// A number in an available item's branch.
    Number(economics::Choice, u8),
    /// The arrow of an offer's branch of numbers.
    Branch(economics::Choice),
    /// An entry of the open build queue.
    Entry(u8),
    /// The arrow of a funding slider: up or down.
    Funding(usize, bool),
    /// A spending category's bar, and the thumb on it.
    Bar(u8),
    Thumb(u8),
}

/// Something drawn over a layer's layout.
enum Extra<'a> {
    /// A layout's rect at a place, with its own view.
    Row {
        layout: &'a Layout,
        node: &'a Node,
        at: [f32; 2],
        view: Box<View>,
    },
    Fill([u8; 4], [f32; 2], [f32; 2]),
    /// A picture at its own size, its corner there.
    Picture(String, [f32; 2]),
    /// A picture stretched to a size.
    Stretched(String, [f32; 2], [f32; 2]),
    /// A picture whose edges keep their size.
    Tile(&'static str, [f32; 2], [f32; 2]),
    Words(String, [f32; 2], [f32; 2], Box<TextStyle>),
    Map(info::ClimateMap, [f32; 2]),
    /// A tree's arrow: down while its branch is open.
    Arrow(bool, [f32; 2]),
}

impl Extra<'_> {
    fn shift(&mut self, by: [f32; 2]) {
        let at = match self {
            Extra::Row { at, .. }
            | Extra::Fill(_, at, _)
            | Extra::Picture(_, at)
            | Extra::Stretched(_, at, _)
            | Extra::Tile(_, at, _)
            | Extra::Words(_, at, ..)
            | Extra::Map(_, at)
            | Extra::Arrow(_, at) => at,
        };
        *at = [at[0] + by[0], at[1] + by[1]];
    }
}

/// A part drawn, cut to a box if one is given.
struct Part<'a> {
    what: Extra<'a>,
    clip: Option<([f32; 2], [f32; 2])>,
}

/// A scrolling box whose rows this module lays out.
struct Scroller {
    at: [f32; 2],
    size: [f32; 2],
    key: &'static str,
    bar: Bar,
    fit: Fit,
}

/// A row of a scrolling box.
struct Row<'a> {
    layout: &'a Layout,
    node: &'a Node,
    x: f32,
    height: f32,
    /// How much higher than its place it stands.
    lift: f32,
    view: View,
    /// Drawn under the row, the box's width.
    ground: Option<[u8; 4]>,
    act: Option<Act>,
    /// What a click left of the row does (its tree's arrow).
    edge: Option<Act>,
    /// Drawn over the row, from its corner.
    over: Vec<Extra<'a>>,
}

impl<'a> Row<'a> {
    fn new((layout, node): (&'a Layout, &'a Node), x: f32, height: f32) -> Row<'a> {
        Row {
            layout,
            node,
            x,
            height,
            lift: 0.0,
            view: View::default(),
            ground: None,
            act: None,
            edge: None,
            over: Vec::new(),
        }
    }

    fn text(&mut self, key: &str, words: impl Into<String>) {
        self.view.texts.insert(key.into(), words.into());
    }

    fn picture(&mut self, key: &str, name: impl Into<String>) {
        self.view.pictures.insert(key.into(), name.into());
    }

    /// Its light ground (`c4white_semi`), which shows while it is picked.
    fn lit(&mut self, name: &str, on: bool) {
        self.view.fades.insert(name.into(), f32::from(u8::from(on)));
    }
}

/// A layout on the screen, and what is drawn over it.
struct Layer<'a> {
    layout: &'a Layout,
    /// A tile drawn first, under it all.
    under: Option<(&'static str, [f32; 2], [f32; 2])>,
    at: [f32; 2],
    view: View,
    parts: Vec<Part<'a>>,
    spots: Vec<(Act, [f32; 2], [f32; 2])>,
    scrollers: Vec<Scroller>,
}

impl<'a> Layer<'a> {
    /// Where the layer is.
    fn whole(&self) -> Option<([f32; 2], [f32; 2])> {
        let first = self.areas().into_iter().next().map(|a| (a.at, a.size));
        first.or(self.under.map(|(_, at, size)| (at, size)))
    }

    /// The layout `name` with its first rect's corner at `corner`.
    fn seated(g: &Game<'a>, name: &str, corner: [f32; 2]) -> Option<Layer<'a>> {
        let layout = g.layout(name)?;
        let pos = layout.roots().next()?.position().unwrap_or_default();
        Some(Layer::new(layout, [corner[0] - pos[0], corner[1] - pos[1]]))
    }

    fn new(layout: &'a Layout, at: [f32; 2]) -> Layer<'a> {
        Layer {
            layout,
            under: None,
            at,
            view: View::default(),
            parts: Vec::new(),
            spots: Vec::new(),
            scrollers: Vec::new(),
        }
    }

    fn areas(&self) -> Vec<Area> {
        screen::areas(self.layout, self.at, &self.view)
    }

    /// A rect of the layout, hidden or not.
    fn area(&self, name: &str) -> Option<Area> {
        let all = screen::areas(self.layout, self.at, &View::default());
        all.into_iter().find(|a| a.name == name)
    }

    /// The rect called `name` inside the one called `parent`, and where.
    fn inside(&self, parent: &str, name: &str) -> Option<(&'a Node, [f32; 2])> {
        let at = self.area(parent)?.at;
        let node = screen::child_named(self.layout, parent, name)?;
        let pos = node.position().unwrap_or_default();
        Some((node, [at[0] + pos[0], at[1] + pos[1]]))
    }

    fn text(&mut self, key: &str, words: impl Into<String>) {
        self.view.texts.insert(key.into(), words.into());
    }

    fn hide(&mut self, names: &[&str]) {
        self.view.hide.extend(names.iter().map(|n| (*n).to_owned()));
    }

    /// Hides what the screen draws itself, but for its help.
    fn draw_by_hand(&mut self, names: &[&str]) {
        self.hide(names);
        let names = names.iter().map(|n| (*n).to_owned());
        self.view.drawn.extend(names);
    }

    fn part(&mut self, what: Extra<'a>) {
        self.parts.push(Part { what, clip: None });
    }

    fn row(&mut self, node: &'a Node, at: [f32; 2], view: View) {
        self.part(Extra::Row {
            layout: self.layout,
            node,
            at,
            view: Box::new(view),
        });
    }

    /// Lays `rows` in the scrolling box `name` where `bar` has them, cut to
    /// the box.
    fn rows(&mut self, name: &'static str, bar: Bar, rows: Vec<Row<'a>>) {
        let Some(b) = self.area(name) else {
            return;
        };
        let wide = b.size[0] - screen::SCROLL_ARROW;
        let heights: Vec<f32> = rows.iter().map(|r| r.height).collect();
        let fit = Fit::within(&b, heights.iter().sum());
        let (top, foot) = (b.at[1], b.at[1] + b.size[1]);
        let clip = Some((b.at, [b.at[0] + wide, foot]));
        let shown = scroll_bar::showing(&heights, bar.above(fit), fit.room);
        let skipped = shown.first().map_or(0, |s| s.0);
        for (r, (_, down)) in rows.into_iter().skip(skipped).zip(shown) {
            let y = top + down - r.lift;
            let at = [b.at[0] + r.x, y];
            if let Some(c) = r.ground {
                let what = Extra::Fill(c, [b.at[0], y], [wide, r.height]);
                self.parts.push(Part { what, clip });
            }
            // A click finds what of the row is in the box.
            let from = y.max(top);
            let tall = (y + r.height).min(foot) - from;
            if let Some(act) = r.act {
                self.spots.push((act, [b.at[0], from], [wide, tall]));
            }
            if let Some(act) = r.edge {
                self.spots.push((act, [b.at[0], from], [r.x, tall]));
            }
            let what = Extra::Row {
                layout: r.layout,
                node: r.node,
                at,
                view: Box::new(r.view),
            };
            self.parts.push(Part { what, clip });
            for mut what in r.over {
                what.shift(at);
                self.parts.push(Part { what, clip });
            }
        }
        bar.show(self.layout, name, fit, &mut self.view);
        self.scrollers.push(Scroller {
            at: b.at,
            size: b.size,
            key: name,
            bar,
            fit,
        });
    }
}

/// The layout's first rect called `name`.
fn rect_named<'a>(layout: &'a Layout, name: &str) -> Option<&'a Node> {
    let mut rects = layout.nodes.iter().filter(|n| n.kind == Kind::Rect);
    rects.find(|n| n.name.text() == name)
}

/// A template layout's own rect.
fn template<'a>(g: &Game<'a>, name: &str) -> Option<(&'a Layout, &'a Node)> {
    let layout = g.layout(name)?;
    Some((layout, layout.roots().next()?))
}

fn style(size: f32, align: Align) -> TextStyle {
    TextStyle {
        words: String::new(),
        key: None,
        size,
        font: 1,
        align,
        valign: Align::Centre,
        wrap: false,
        breaks: false,
        one_line: true,
        inset: 0.0,
        drop: 0.0,
        colour: None,
    }
}

fn inside(q: [f32; 2], at: [f32; 2], size: [f32; 2]) -> bool {
    q[0] >= at[0] && q[1] >= at[1] && q[0] < at[0] + size[0] && q[1] < at[1] + size[1]
}

fn fill(rgba: [u8; 4], at: [f32; 2], size: [f32; 2]) -> Placed {
    let image = Image {
        words: 0,
        lift: 0,
        width: 1,
        height: 1,
        rgba: rgba.to_vec(),
    };
    Placed { image, at, size }
}

/// What a click on the screen asks for besides changing the screen itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Stay,
    Order(Command),
    /// The second orders in place of the first, given before.
    Instead(Vec<Command>, Vec<Command>),
    /// Back... to the planets list.
    Back,
    /// Another planet.
    To(usize, u8),
    /// The next or previous planet, in the order of what opened the screen.
    Next {
        back: bool,
    },
    /// GO TO GROUND FORCE CREATION.
    Form,
}

impl From<Option<Command>> for Done {
    fn from(order: Option<Command>) -> Done {
        order.map_or(Done::Stay, Done::Order)
    }
}

/// What opened the screen (`0x9d9268`, set by `0x5714e0`). It says what
/// lies behind the screen, and where Back... goes (`0x5717c7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Opener {
    /// The star system view (0). The screen lies over that view, zoomed to
    /// the star and the system's planets (`0x493c50`).
    #[default]
    System,
    /// The planets list (1 and 2).
    List,
    /// A SitRep link (5).
    Sitrep,
    /// The key for the last planet (6, `0x571d80`).
    Key,
}

impl Opener {
    /// Whether the star system view is behind the screen. Behind the
    /// others is the galaxy map, darkened (`0x571c00`, `0x44b160`).
    pub fn over_system(self) -> bool {
        self == Opener::System
    }

    /// The screen Back... opens, none for the map (`0x5717c7`; the key's
    /// is `0x452f70`).
    pub fn back(self) -> Option<&'static str> {
        match self {
            Opener::List => Some(ms::PLANETS_FRAME),
            Opener::Sitrep => Some(ms::SITREP),
            Opener::System | Opener::Key => None,
        }
    }

    /// Whether the arrows to the next and previous planets show
    /// (`0x573ea8`).
    fn steps(self) -> bool {
        matches!(self, Opener::List | Opener::Key)
    }
}

/// How the screen is set.
#[derive(Debug, Clone, Default)]
pub struct PlanetScreen {
    pub opener: Opener,
    panel: Option<Panel>,
    rename: Option<TextField>,
    menu: Option<Menu>,
    /// The species ENVIRONMENT's larger maps show, the viewer's own first.
    species: Option<usize>,
    /// DEMOGRAPHIC INFO shows UNREST rather than POPULATION CHANGES.
    unrest: bool,
    /// MILITARY INFO's SPACE tab, once one of the two is picked.
    space: Option<bool>,
    force: Option<ForcePick>,
    /// The forces whose units or ships are folded away.
    folded: Vec<ForcePick>,
    /// Which of a ground unit's three lists of figures shows.
    more: u8,
    /// FUNDING LEVELS in AU rather than as shares.
    by_money: bool,
    /// The ITEMIZED BUILD LIST open: 0 the military queue, 1 the
    /// planetary one.
    queue: Option<u8>,
    /// The picked offer and how many; [`economics::GROUP`] is its own line,
    /// not one of the numbers under it.
    build: Option<(economics::Choice, u8)>,
    /// The picked entry of the open queue.
    entry: Option<u8>,
    /// The entry SCRAP ITEM just took out: its particulars stay until
    /// something else is picked.
    scrapped: Option<moo3_sim::shipyard::BuildItem>,
    /// The entry or offer the last press was on, for a double click.
    clicked: Option<Act>,
    held: Option<funds::Held>,
    /// The funding sliders, once one was moved.
    funds: Option<funds::Funds>,
    /// Production and Research Points as they were when the larger
    /// ECONOMICS opened, and the turn, until it closes by itself.
    points: Option<(u32, [i64; 2])>,
    /// The tax rate in force since the screen opened on this planet, once
    /// an arrow has moved the box's, and the turn.
    rate: Option<(u32, moo3_core::Fixed)>,
    /// The offers whose branch of numbers is open.
    opened: Vec<economics::Choice>,
    /// PLANETARY INFRASTRUCTURE's picked offer and line.
    offer: usize,
    line: Option<structures::Line>,
    foot: structures::Foot,
    /// Where the bar of each scrolling box is.
    scroll: BTreeMap<&'static str, Bar>,
    /// The larger panels and the build lists, sliding open and shut.
    panels: Drawer<Panel>,
    lists: Drawer<u8>,
}

impl PlanetScreen {
    /// The screen as it opens.
    pub fn open(opener: Opener) -> PlanetScreen {
        PlanetScreen {
            opener,
            ..Default::default()
        }
    }

    /// The screen as a SitRep link to a planet, or the system view's
    /// buttons to its build queues, open it (`0x90fb78`, read at
    /// `0x572405`): on PLANETARY INFRASTRUCTURE, on a build queue, or with
    /// no panel open.
    pub fn open_at(opener: Opener, shows: crate::sitrep::Shows) -> PlanetScreen {
        use crate::sitrep::Shows;
        let mut screen = PlanetScreen::open(opener);
        match shows {
            Shows::Planet => {}
            Shows::Infrastructure => screen.panel = Some(Panel::Structures),
            Shows::Queue(k) => screen.show_queue(k),
        }
        screen
    }

    /// The same, with FUNDING LEVELS as on the screen `before` it. The
    /// original keeps that choice (`0x958fd0`) until the program ends:
    /// neither a new planet nor a loaded game sets it.
    pub fn viewed_as(self, before: &PlanetScreen) -> PlanetScreen {
        PlanetScreen {
            by_money: before.by_money,
            ..self
        }
    }

    /// Whether FUNDING LEVELS shows AU.
    pub fn in_au(&self) -> bool {
        self.by_money
    }

    /// Shows FUNDING LEVELS in AU, or as shares.
    pub fn show_au(&mut self, on: bool) {
        self.by_money = on;
    }

    /// Opens the build list of a queue: 0 the military one, 1 the
    /// planetary one.
    fn show_queue(&mut self, which: u8) {
        self.panel = Some(Panel::Economics);
        self.queue = Some(which);
    }

    /// Opens what an arrow of the Planets list leads to.
    pub fn jump(&mut self, to: crate::main_screen::PlanetJump) {
        use crate::main_screen::PlanetJump;
        match to {
            PlanetJump::Panel(panel) => self.panel = Some(panel),
            PlanetJump::Queue(which) => self.show_queue(which),
        }
    }

    /// The task force picked on the military panel.
    pub fn task_force(&mut self) -> Option<&mut moo3_core::TaskForceId> {
        match &mut self.force {
            Some(ForcePick::Task(id)) => Some(id),
            _ => None,
        }
    }

    /// Forgets what was picked, for another planet; the open panel stays.
    pub fn moved(&mut self) {
        *self = PlanetScreen {
            opener: self.opener,
            panel: self.panel,
            unrest: self.unrest,
            by_money: self.by_money,
            panels: self.panels.clone(),
            lists: self.lists.clone(),
            ..Default::default()
        };
    }

    /// Opens `panel`, or closes the open one.
    ///
    /// Production and Research Points are worked out again only as ECONOMICS
    /// closes by itself. Folded by another panel it finds no place for them:
    /// the screen is then a still picture under that panel (`0x571f00`), and
    /// `0x5782c0` looks for them once. So the old ones stay, also when that
    /// panel closes in its turn. In a game of version 1.3 (`newer`) they are
    /// worked out again whatever closes it.
    fn show(&mut self, panel: Option<Panel>, newer: bool) {
        let alone = self.panel == Some(Panel::Economics)
            && (panel.is_none() || newer && panel != self.panel);
        let (rate, points) = (self.rate, self.points.filter(|_| !alone));
        self.moved();
        self.rate = rate;
        self.points = points;
        self.panel = panel;
    }

    /// Closes the open panel, with its build list, as Escape does: it
    /// presses the panel's own closing button (`0x9e3708`), since BACK is
    /// only a picture under a panel (`0x571f00`). Whether one was open.
    pub fn close_panel(&mut self) -> bool {
        let open = self.panel.is_some();
        if open {
            // By itself, which is the same in both versions.
            self.show(None, false);
        }
        open
    }

    /// Whether a name is being typed, so the keys go to it.
    pub fn typing(&self) -> bool {
        self.rename.is_some()
    }

    /// The RENAME box, for the mouse.
    pub fn typed_name(&mut self) -> Option<&mut TextField> {
        self.rename.as_mut()
    }

    /// A key while a name is typed: Enter accepts it. Escape is the
    /// screen's own and leaves it.
    pub fn key(&mut self, g: &Game, key: &Key) -> Done {
        match key {
            Key::Enter => return self.accept_name(g),
            k => {
                if let Some(f) = &mut self.rename {
                    f.key(k);
                }
            }
        }
        Done::Stay
    }

    /// Accepts the typed name (`0x572600`): one with no letter is refused,
    /// and its first letter is made a capital.
    fn accept_name(&mut self, g: &Game) -> Done {
        let Some(name) = self.rename.as_ref().and_then(|f| proper_name(&f.text)) else {
            return Done::Stay;
        };
        self.rename = None;
        Done::Order(Command::SetPlanetName {
            star: g.star_id(),
            orbit: g.orbit,
            name,
        })
    }

    fn bar_of(&self, key: &str) -> Bar {
        self.scroll.get(key).copied().unwrap_or_default()
    }

    /// Everything on the screen, from the bottom up. The first is the
    /// screen itself.
    fn layers<'a>(&self, g: &Game<'a>) -> Vec<Layer<'a>> {
        let mut out = Vec::new();
        out.extend(self.main(g));
        if let Some(slab) = self.sliding(g) {
            out.push(slab);
            return out;
        }
        let more = match self.held() {
            None => self.rename_layer(g).map(|l| vec![l]),
            Some(Panel::Economics) => self.economics(g),
            Some(Panel::Military) => self.military(g),
            Some(Panel::Environment) => self.environment(g),
            Some(Panel::Classes) => self.classes(g),
            Some(Panel::Demographics) => self.demographics(g),
            Some(Panel::Structures) => self.structures(g),
        };
        out.extend(more.unwrap_or_default());
        out
    }

    /// BACK and the arrows this screen has none of (`0x573ea8`).
    fn hide_ways(&self, l: &mut Layer) {
        if self.opener.over_system() {
            l.hide(&[ms::PLANET_BACK]);
        }
        if !self.opener.steps() {
            l.hide(&[ms::PLANET_PREVIOUS, ms::PLANET_NEXT]);
        }
    }

    fn rename_layer<'a>(&self, g: &Game<'a>) -> Option<Layer<'a>> {
        let field = self.rename.as_ref()?;
        let at = self.main(g)?.area("PlntStat")?.at;
        let mut l = Layer::new(g.layout(RENAME_LAYOUT)?, at);
        l.text("EUINRect/@2,3", field.shown(true));
        Some(l)
    }

    /// Draws the screen but for the planet, its star and its neighbours,
    /// which go under it ([`row_spots`]).
    pub fn pieces(&self, g: &Game, paint: &mut dyn Painter) -> Vec<Placed> {
        let mut out = Vec::new();
        let layers = self.layers(g);
        let cover = |l: &Layer| {
            if let Some((at, size)) = l.whole() {
                screen::cover_rect(at, size);
            }
        };
        for (i, l) in layers.iter().enumerate() {
            // A side panel hides the buttons and help of the screen under
            // it, not its own: its heading is its last layer, and the
            // heading's rect is as tall as the panel.
            if i == 1 {
                layers[1..].iter().for_each(cover);
                // BACK and the arrows are a picture meanwhile.
                for a in layers[0].areas() {
                    if info::stilled(&a.name) {
                        screen::cover_rect(a.at, a.size);
                    }
                }
            }
            if let Some((name, at, size)) = l.under {
                let what = Extra::Tile(name, at, size);
                draw(&Part { what, clip: None }, paint, &mut out);
            }
            out.extend(screen::lay_out(l.layout, l.at, &l.view, paint));
            for p in &l.parts {
                draw(p, paint, &mut out);
            }
            // The regions and structures are picked as the button is let go.
            let rows = l.spots.iter();
            let rows = rows.filter(|s| matches!(s.0, Act::Structure(_) | Act::Planetary));
            screen::shown(rows.map(|&(_, at, size)| screen::row("StructureR", at, size)));
        }
        if let Some(menu) = self.menu_box(g, &layers) {
            out.extend(menu.pictures(paint));
        }
        out
    }

    /// The open drop-down: its box, its items and the one it shows.
    fn menu_box(&self, g: &Game, layers: &[Layer]) -> Option<Dropdown> {
        let menu = self.menu?;
        let (name, items, picked) = match menu {
            Menu::Species => (info::SPECIES_BOX, self.species_names(g), self.species(g)),
            Menu::Class(k) => {
                let all = info::class_choices(g, k);
                let now = info::class_now(g, k);
                let i = all.iter().position(|c| *c == now).unwrap_or(0);
                let words = all.iter().map(|c| info::class_name(g, *c)).collect();
                (info::CLASS_BOXES[usize::from(k.min(1))], words, i)
            }
            Menu::Offer => (
                ms::AREA_BOX,
                structures::offer_names(g),
                structures::offer_index(g, self.offer),
            ),
        };
        let areas = layers.iter().rev().flat_map(Layer::areas);
        let a = areas
            .into_iter()
            .find(|a| a.name == name && a.size[1] < 20.0 && a.size[0] > 100.0)?;
        let items = items.into_iter().map(Item::from).collect();
        Some(Dropdown::open(a.at, a.size, items, picked))
    }

    /// Closes the open list; whether one was.
    pub fn close_list(&mut self) -> bool {
        self.menu.take().is_some()
    }

    /// A click at `q`, `double` for the second of a double click. `None`
    /// when it is on nothing of the screen's.
    pub fn press(&mut self, g: &Game, q: [f32; 2], right: bool, double: bool) -> Option<Done> {
        let last = self.clicked.take().filter(|_| double && !right);
        self.held = None;
        self.keep_points(g);
        let layers = self.layers(g);
        if self.menu.is_some() {
            // Any click closes an open list; one on an item takes it.
            let shown = self.menu_box(g, &layers);
            let menu = self.menu.take()?;
            crate::screen::set_pressed(crate::dropdown::CLOSE);
            let picked = shown.and_then(|menu| menu.line_at(q));
            return Some(picked.map_or(Done::Stay, |i| self.choose(g, menu, i)));
        }
        // A panel is several layers; what none of them takes stays with it
        // rather than going through to the screen under it.
        for (depth, l) in layers.iter().enumerate().rev() {
            let over = |l: &Layer| l.whole().is_some_and(|(at, size)| inside(q, at, size));
            if depth == 0 && layers[1..].iter().any(over) {
                return Some(Done::Stay);
            }
            if let Some(s) = l.scrollers.iter().find(|s| inside(q, s.at, s.size)) {
                if q[0] >= s.at[0] + s.size[0] - screen::SCROLL_ARROW {
                    let to = s.bar.press(q[1] - s.at[1], s.fit);
                    self.scroll.insert(s.key, to);
                    return Some(Done::Stay);
                }
            }
            let spot = l
                .spots
                .iter()
                .rev()
                .find(|(_, at, size)| inside(q, *at, *size));
            if let Some(&(act, ..)) = spot {
                screen::set_pressed(screen::LIST_PICK);
                let done = match act {
                    // The sliders take the left button alone.
                    Act::Bar(_) | Act::Thumb(_) | Act::Funding(..) if right => Done::Stay,
                    Act::Bar(k) => self.press_bar(g, usize::from(k), q),
                    Act::Thumb(k) => self.take_thumb(g, usize::from(k), q),
                    _ => self.act(g, act, right, last),
                };
                if let Act::Entry(k) = act {
                    if !right && last.is_none() && self.entry == Some(k) {
                        self.held = Some(funds::Held::Entry(k));
                    }
                }
                return Some(done);
            }
            let mut areas = l.areas();
            if depth == 0 && self.held().is_some() {
                areas.retain(|a| !info::stilled(&a.name));
            }
            if let Some(a) = screen::hit(&areas, q) {
                if let Some(done) = self.button(g, a, right) {
                    return Some(done);
                }
            }
            // A text's own scroll bar.
            let text = areas
                .iter()
                .find(|a| a.name == TEXT_BOX && inside(q, a.at, a.size));
            if let Some(a) = text {
                if q[0] >= a.at[0] + a.size[0] - screen::SCROLL_ARROW {
                    let now = self.bar_of(TEXT_LIST);
                    let to = screen::bar_pressed(q[1] - a.at[1], TEXT_LIST, now);
                    self.scroll.insert(TEXT_LIST, to);
                }
                return Some(Done::Stay);
            }
        }
        None
    }

    /// A right press at `q`: with Shift down it scraps the entry of a build
    /// queue there (`0x575a80`, and `0x574880` on the queues' pictures).
    /// `None` when it does nothing.
    pub fn right_press(&mut self, g: &Game, q: [f32; 2]) -> Option<Done> {
        if !g.shift || self.menu.is_some() {
            return None;
        }
        for l in self.layers(g).iter().rev() {
            let mut spots = l.spots.iter().rev();
            if let Some((act, ..)) = spots.find(|(_, at, size)| inside(q, *at, *size)) {
                let Act::Entry(k) = *act else {
                    return None;
                };
                screen::set_pressed(screen::LIST_PICK);
                return Some(self.entry(g, k, true, None));
            }
            if let Some((queue, k)) = economics::pictured_entry(l, q) {
                return Some(self.scrap_pictured(g, queue, k));
            }
            if l.whole().is_some_and(|(at, size)| inside(q, at, size)) {
                return None;
            }
        }
        None
    }

    /// Whether a press at `q` is on what a drag starts from: an entry of a
    /// build queue, or a spending slider.
    pub fn drags(&self, g: &Game, q: [f32; 2]) -> bool {
        self.menu.is_none()
            && self.layers(g).iter().any(|l| {
                l.spots.iter().any(|(act, at, size)| {
                    matches!(act, Act::Entry(_) | Act::Bar(_) | Act::Thumb(_))
                        && inside(q, *at, *size)
                })
            })
    }

    /// The pointer at `q` with the left button held: whether something of
    /// the screen's is held. A slider's thumb goes with it.
    pub fn drag(&mut self, g: &Game, q: [f32; 2]) -> bool {
        self.drag_thumb(g, q);
        self.held.is_some()
    }

    /// The left button let go at `q`: what was dragged there does. `None`
    /// when nothing was held.
    pub fn drop(&mut self, g: &Game, q: [f32; 2]) -> Option<Done> {
        self.drag(g, q);
        let from = match self.held.take()? {
            funds::Held::Entry(k) => k,
            funds::Held::Thumb {
                category,
                from,
                now,
                ..
            } => return Some(self.drop_thumb(g, category, from != now, now)),
            funds::Held::Bar { .. } | funds::Held::Arrow(..) => return Some(Done::Stay),
        };
        // An entry goes to the place of the one it is dropped on.
        let layers = self.layers(g);
        let to = layers.iter().flat_map(|l| &l.spots).find_map(|s| match *s {
            (Act::Entry(k), at, size) if inside(q, at, size) => Some(k),
            _ => None,
        });
        Some(match (to, self.queue) {
            (Some(to), Some(queue)) if to != from => {
                self.entry = None;
                self.clicked = None;
                Done::Order(Command::MoveBuild {
                    star: g.star_id(),
                    orbit: g.orbit,
                    queue,
                    from,
                    to,
                })
            }
            _ => Done::Stay,
        })
    }

    /// The wheel over a scrolling box, as `by` presses of its down arrow.
    pub fn wheel(&mut self, g: &Game, q: [f32; 2], by: isize) -> bool {
        for l in self.layers(g).iter().rev() {
            if let Some(s) = l.scrollers.iter().find(|s| inside(q, s.at, s.size)) {
                self.scroll.insert(s.key, s.bar.step(by, s.fit));
                return true;
            }
            let areas = l.areas();
            let text = areas.iter().find(|a| a.name == TEXT_BOX);
            if text.is_some_and(|a| inside(q, a.at, a.size)) {
                let to = screen::scroll_step(TEXT_LIST, self.bar_of(TEXT_LIST), by);
                self.scroll.insert(TEXT_LIST, to);
                return true;
            }
        }
        false
    }

    fn choose(&mut self, g: &Game, menu: Menu, i: usize) -> Done {
        match menu {
            Menu::Species => self.species = Some(i),
            Menu::Offer => self.pick_offer(i),
            Menu::Class(k) => {
                let Some(&class) = info::class_choices(g, k).get(i) else {
                    return Done::Stay;
                };
                if class != info::class_now(g, k) {
                    return Done::Order(Command::SetPlanetClass {
                        star: g.star_id(),
                        orbit: g.orbit,
                        which: k,
                        class,
                    });
                }
            }
        }
        Done::Stay
    }

    fn act(&mut self, g: &Game, act: Act, right: bool, last: Option<Act>) -> Done {
        match act {
            Act::Planet(orbit) => {
                self.moved();
                return Done::To(g.star, orbit);
            }
            // A click on the picked row leaves it picked (`0x700430`).
            Act::Force(f) => self.force = Some(f),
            Act::Fold(f) => match self.folded.iter().position(|o| *o == f) {
                Some(i) => drop(self.folded.remove(i)),
                None => self.folded.push(f),
            },
            Act::Planetary => self.pick_planetary(),
            Act::Structure(line) => {
                self.pick_line(g, line);
                self.scroll.remove(TEXT_LIST);
            }
            Act::Build(c, count) | Act::Number(c, count) => {
                let line = matches!(act, Act::Build(..));
                self.pick_build(c, if line { economics::GROUP } else { count });
                // The second press of a double click builds it, or opens or
                // folds the branch on the line that has one (`0x5756d0`).
                if last == Some(act) {
                    match (act, c) {
                        (Act::Build(..), economics::Choice::Item(_)) => self.branch_of(c),
                        _ => return self.build_or_scrap(g),
                    }
                } else if !right {
                    self.clicked = Some(act);
                }
            }
            Act::Branch(c) => self.branch_of(c),
            // Where on them the press was matters: `press` does these.
            Act::Bar(_) | Act::Thumb(_) => {}
            Act::Entry(k) => return self.entry(g, k, right, last),
            Act::Funding(k, up) => return self.press_arrow(g, k, up),
        }
        Done::Stay
    }

    /// A press on a button of the layouts; `None` for one that does
    /// nothing here.
    fn button(&mut self, g: &Game, a: &Area, right: bool) -> Option<Done> {
        let name = a.name.as_str();
        let newer = !g.state.edition.is_original();
        // The headings and the tabs do nothing while a panel is on its way
        // (`0x736700`).
        let slides = |n: &str| CLOSERS.contains(&n) || OPENERS.iter().any(|(o, _)| *o == n);
        let tab = slides(name) || economics::list_tab(name).is_some();
        if self.moving() && (tab || a.opens.is_some()) {
            return Some(Done::Stay);
        }
        if let Some((_, p)) = OPENERS.iter().find(|(n, _)| *n == name) {
            self.show(Some(*p), newer);
            return Some(Done::Stay);
        }
        if CLOSERS.contains(&name) {
            self.show(None, newer);
            return Some(Done::Stay);
        }
        if a.opens.as_deref() == Some(ms::STRUCTURES_PANEL) {
            let open = self.panel == Some(Panel::Structures);
            self.show((!open).then_some(Panel::Structures), newer);
            return Some(Done::Stay);
        }
        if let Some(k) = info::CLASS_BOXES.iter().position(|b| *b == name) {
            // The box takes the left button alone.
            if !right {
                self.menu = Some(Menu::Class(k as u8));
            }
            return Some(Done::Stay);
        }
        let done = match name {
            ms::PLANET_BACK => Done::Back,
            ms::PLANET_PREVIOUS | ms::PLANET_NEXT => {
                self.moved();
                Done::Next {
                    back: name == ms::PLANET_PREVIOUS,
                }
            }
            "RnmePltR" => {
                if self.rename.is_none() {
                    let now = info::name_now(g);
                    let field = TextField::with(&now, moo3_sim::system::MAX_PLANET_NAME);
                    self.rename = Some(match g.state.edition.is_original() {
                        true => field,
                        // Typing replaces the name (original bug 200).
                        false => field.whole(),
                    });
                }
                Done::Stay
            }
            "AccNameR" => self.accept_name(g),
            "CanNameR" => {
                self.rename = None;
                Done::Stay
            }
            ms::TAX_UP | ms::TAX_DOWN => {
                self.keep_rate(g);
                ms::tax_order(g.state, g.at(), name == ms::TAX_UP, g.queued).into()
            }
            ms::ECON_AI => ms::viceroy_order(g.state, g.at(), g.queued).into(),
            _ => return self.panel_button(g, a, right),
        };
        Some(done)
    }

    fn panel_button(&mut self, g: &Game, a: &Area, right: bool) -> Option<Done> {
        match self.held()? {
            Panel::Environment => (a.name == "EUINRect" && a.size[1] == 17.0).then(|| {
                if !right {
                    self.menu = Some(Menu::Species);
                }
                Done::Stay
            }),
            Panel::Demographics => {
                match a.name.as_str() {
                    "UnrestR" => self.unrest = true,
                    "PopChngR" => self.unrest = false,
                    _ => return None,
                }
                Some(Done::Stay)
            }
            Panel::Classes => None,
            Panel::Military => self.military_button(g, &a.name),
            Panel::Structures => self.structures_button(g, &a.name, right),
            Panel::Economics => self.economics_button(g, a),
        }
    }
}

/// A scrolling text's box and list, by the names both panels with one
/// give them.
const TEXT_BOX: &str = "IDescRct";
const TEXT_LIST: &str = "IDescLst";

/// A name as the game takes it: trimmed, its first letter a capital;
/// `None` without a letter.
fn proper_name(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let (i, c) = typed.char_indices().find(|(_, c)| c.is_alphabetic())?;
    let rest = &typed[i + c.len_utf8()..];
    Some(format!("{}{}{rest}", &typed[..i], c.to_uppercase()))
}

fn draw(p: &Part, paint: &mut dyn Painter, out: &mut Vec<Placed>) {
    let mut made = Vec::new();
    match &p.what {
        Extra::Row {
            layout,
            node,
            at,
            view,
        } => made = screen::lay_out_node_at(layout, node, *at, view, paint),
        Extra::Fill(c, at, size) => made.push(fill(*c, *at, *size)),
        Extra::Picture(name, at) => {
            made.extend(paint.picture(name).map(|i| Placed::at(i, *at)));
        }
        Extra::Stretched(name, at, size) => {
            made.extend(paint.picture(name).map(|image| Placed {
                image,
                at: *at,
                size: *size,
            }));
        }
        Extra::Tile(name, at, size) => {
            if let Some(i) = paint.picture(name) {
                made = Placed::nine_slice(&i, *at, *size);
            }
        }
        Extra::Words(words, at, size, style) => {
            screen::place_text(*at, *size, words, style, paint, &mut made);
        }
        Extra::Map(map, at) => made.push(Placed::at(map.image(paint), *at)),
        Extra::Arrow(down, at) => made.push(arrow(*down, *at)),
    }
    match p.clip {
        None => out.extend(made),
        Some((lo, hi)) => out.extend(made.into_iter().filter_map(|m| clipped(m, lo, hi))),
    }
}

/// A small black triangle, eight pixels by eight.
fn arrow(down: bool, at: [f32; 2]) -> Placed {
    let mut image = Image::new(8, 8);
    for along in 0..8u32 {
        // Four deep, its point in the middle.
        for deep in 0..along.min(7 - along) + 1 {
            let (x, y) = if down {
                (along, 2 + deep)
            } else {
                (2 + deep, along)
            };
            let i = ((y * 8 + x) * 4) as usize;
            image.rgba[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    Placed::at(image, at)
}
