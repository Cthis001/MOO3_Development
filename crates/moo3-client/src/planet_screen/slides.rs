//! The larger panels unfolding from their headings, and PLANETARY
//! INFRASTRUCTURE and the build lists sliding out of their tabs.
//!
//! While one is on its way only its ground, its heading and its strut
//! show, and nothing of it takes a press.

use std::time::Instant;

use super::{economics, ms, structures, Game, Layer, Panel, PlanetScreen};
use crate::screen;
use crate::slide::{unfold, Aperture, Place, OPEN};

/// How a heading's panel unfolds: its layout, whose first rect is the
/// column that grows, the rect of the heading on it, and the column's
/// corner, its height when folded and its ground.
struct Folds {
    layout: &'static str,
    heading: &'static str,
    at: [f32; 2],
    tall: f32,
    ground: &'static str,
    /// What spreads sideways behind the column: its layout, its corner and
    /// its ground.
    behind: Option<(&'static str, [f32; 2], &'static str)>,
}

/// How each panel unfolds; `None` for the one behind a tab.
fn folds(panel: Panel) -> Option<Folds> {
    let column = Folds {
        layout: "",
        heading: "",
        at: [0.0; 2],
        tall: 20.0,
        ground: "b5iii_wb_1pb",
        behind: None,
    };
    Some(match panel {
        Panel::Structures => return None,
        Panel::Economics => Folds {
            layout: ms::ECONOMICS_PANEL,
            heading: "ToPF1Btn",
            at: economics::AT,
            tall: 173.0,
            ground: "c4iii_wb_1pb",
            ..column
        },
        Panel::Environment => Folds {
            layout: "Environment_panel2",
            heading: "ToPlEnv1",
            at: [609.0, 134.0],
            tall: 173.0,
            ..column
        },
        Panel::Military => Folds {
            layout: "Military_info_panel2",
            heading: "ToMlInf1",
            at: [384.0, 54.0],
            behind: Some(("Military_Info_background", [206.0, 54.0], "c1vii_wb_2pb")),
            ..column
        },
        Panel::Classes => Folds {
            layout: "Planet_Classifications_panel2",
            heading: "ToPltCl1",
            at: [384.0, 201.0],
            tall: 83.0,
            behind: Some((
                "Planet_Classifications_background",
                [341.0, 201.0],
                "c1vii_wb_2pb",
            )),
            ..column
        },
        Panel::Demographics => Folds {
            layout: "Demographics_info_panel2",
            heading: "ToDmInf1",
            at: [384.0, 102.0],
            behind: Some((
                "Demographics_Info_background",
                [316.0, 102.0],
                "c3iii_wb_1pb",
            )),
            ..column
        },
    })
}

/// How many parts `panel` opens in.
fn parts(panel: Panel) -> f32 {
    match folds(panel) {
        Some(f) if f.behind.is_none() => 1.0,
        _ => OPEN,
    }
}

/// The size of the first rect of the layout `name`.
fn size_of(g: &Game, name: &str) -> Option<[f32; 2]> {
    g.layout(name)?.roots().next()?.size()
}

impl PlanetScreen {
    /// Moves the panels on to `at`. A build list shuts before the panel
    /// under it does (`0x578060`), and opens once that is open. Gives the
    /// sounds that makes.
    pub fn step(&mut self, at: Instant, speed: f32) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        let mut panels = |s: &mut PlanetScreen| {
            let was = s.panels.there().copied();
            let want = s.panel.map(|p| (p, parts(p)));
            let turn = s.panels.step(want, at, speed);
            // A tab's panel sounds as it comes to rest, a heading's as it
            // starts.
            let tab = |p: Option<Panel>| p == Some(Panel::Structures);
            let now = s.panels.there().copied();
            let (done, began) = (turn.done, turn.began);
            let done = done.filter(|open| tab(if *open { now } else { was }));
            let began = began.filter(|open| !tab(if *open { now } else { was }));
            sounds.extend(done.map(tab_sound));
            sounds.extend(began.map(|open| {
                if open {
                    screen::HEADING_OPENS
                } else {
                    screen::HEADING_CLOSES
                }
            }));
        };
        let leaves = self.panel != Some(Panel::Economics);
        let waits = leaves && self.lists.there().is_some();
        if !waits {
            panels(self);
        }
        let under = !leaves && !self.panels.moving();
        let list = self.queue.filter(|_| under).map(|q| (q, OPEN));
        let done = self.lists.step(list, at, speed).done;
        if waits && self.lists.there().is_none() {
            panels(self);
        }
        sounds.extend(done.map(tab_sound));
        sounds
    }

    /// Whether a panel or a build list is on its way.
    pub fn moving(&self) -> bool {
        self.panels.moving() || self.lists.moving()
    }

    /// The panel that is there: open, on its way, or waiting for its build
    /// list to shut.
    pub(super) fn held(&self) -> Option<Panel> {
        match self.panels.way() {
            Some((panel, _)) => Some(*panel),
            None if self.lists.moving() => Some(Panel::Economics),
            None => self.panel,
        }
    }

    /// The build list that is there, open or on its way.
    pub(super) fn list_held(&self) -> Option<u8> {
        self.lists
            .way()
            .map_or(self.queue, |(which, _)| Some(*which))
    }

    /// The larger panel on its way.
    pub(super) fn sliding<'a>(&self, g: &Game<'a>) -> Option<Layer<'a>> {
        let (&panel, way) = self.panels.way()?;
        let Some(f) = folds(panel) else {
            return self.sliding_structures(g, way);
        };
        let mut l = Layer::seated(g, f.layout, f.at)?;
        let root = l.layout.roots().next()?;
        let column = (f.at, root.size()?);
        let behind = f
            .behind
            .and_then(|(name, at, _)| Some((at, size_of(g, name)?)));
        let (up, out) = unfold(column, f.tall, behind, way);
        let (heading, at) = l.inside(&root.name.text(), f.heading)?;
        l.under = Some(match (out, f.behind) {
            (Some(out), Some((.., ground))) => (ground, out.0, out.1),
            _ => (f.ground, up.0, up.1),
        });
        l.hide(&[&root.name.text()]);
        // The open ECONOMICS has its heading a little into it.
        let into = if panel == Panel::Economics { 2.0 } else { 0.0 };
        let down = up.0[1] - f.at[1] + into;
        l.row(heading, [at[0], at[1] + down], Default::default());
        Some(l)
    }

    /// PLANETARY INFRASTRUCTURE, `way` out of its tab.
    fn sliding_structures<'a>(&self, g: &Game<'a>, way: f32) -> Option<Layer<'a>> {
        let main = self.main(g)?;
        let (room, tab) = (main.area("PStrcDst")?, main.area("PStrBtnR")?);
        let strut = "Planetary_structures_strut";
        let aperture = Aperture {
            room: (room.at, room.size),
            tab: (tab.at, tab.size),
            panel: (structures::AT, size_of(g, ms::STRUCTURES_PANEL)?),
            strut: size_of(g, strut)?,
            sideways: false,
        };
        let mut l = Layer::seated(g, strut, structures::STRUT_AT)?;
        let node = l.layout.roots().next()?;
        slab(&mut l, "c5viii_wb_2pb", aperture.at(way));
        l.row(node, structures::STRUT_AT, Default::default());
        Some(l)
    }

    /// The build list on its way out of its tab, without its strut.
    pub(super) fn sliding_list<'a>(&self, g: &Game<'a>) -> Option<Layer<'a>> {
        let (&which, way) = self.lists.way()?;
        let (strut, tab) = economics::list_strut(which);
        let tab = Layer::seated(g, ms::ECONOMICS_PANEL, economics::AT)?.area(tab)?;
        let panel = (economics::LIST_AT, size_of(g, ms::BUILD_QUEUE_SCREEN)?);
        let room = self.main(g)?.area("PBldQDst")?;
        let aperture = Aperture {
            room: (room.at, room.size),
            tab: (tab.at, tab.size),
            panel,
            strut: size_of(g, strut)?,
            sideways: true,
        };
        let mut l = Layer::seated(g, ms::BUILD_QUEUE_SCREEN, economics::LIST_AT)?;
        slab(&mut l, "b17viii_wb_2pb", aperture.at(way));
        Some(l)
    }
}

/// The sound of a tab's panel once it is open or shut.
pub fn tab_sound(open: bool) -> &'static str {
    if open {
        screen::PANEL_OPENS
    } else {
        screen::PANEL_CLOSES
    }
}

/// Leaves nothing of `l` but its ground, there.
fn slab(l: &mut Layer, ground: &'static str, at: Place) {
    let roots: Vec<String> = l.layout.roots().map(|r| r.name.text()).collect();
    l.view.hide.extend(roots);
    l.under = Some((ground, at.0, at.1));
}
