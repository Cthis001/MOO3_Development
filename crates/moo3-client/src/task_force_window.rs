//! The SHIP TASK FORCE screen (ASSEMBLY): the player picks a size, a
//! mission and the ships of a new task force.
//!
//! The original's `tGameStateTaskForceScreen` (`TaskForceScreen.dat`,
//! `taskBase`, `0x4dd6f0` to `0x4e02a0`) opens from DEPLOY TASK FORCE, from
//! GO TO TASK FORCE CREATION, and after the Ground Forces screen for an army
//! that is to go aboard ships. It works on a task force builder
//! (`0x5a10d0` to `0x5a4270`), here [`Window`]. What it shows is redrawn part
//! by part, and not always when it changes; [`Drawn`] keeps what is on the
//! screen, so that it goes stale where the original's does
//! (`docs/original-bugs.md`, 111 to 114 and 119). In a game of 1.3
//! ([`corrected`]) it always shows what is in the rings.

use crate::dropdown::{Dropdown, Item};
use crate::formation_window::{rule_words, Game, Piece};
use crate::main_screen::ScreenContent;
use crate::planet_screen::{graphic, ship_picture, FAMILIES, SHIP_POSE};
use crate::screen::{self, Area, View};
use crate::scroll_bar::{showing, Bar, Fit};
use crate::setup::{Key, TextField};
use moo3_core::{ShipId, StarId};
use moo3_data::rules::fleet::TaskForceRules;
use moo3_sim::command::Army;
use moo3_sim::fleet::{self, Design, HullKind, RingRule, Rings, Ship};
use moo3_sim::Command;

pub const LAYOUT: &str = "taskBase";
/// Where its top-left corner goes.
pub const AT: [f32; 2] = [2.0, 22.0];

/// The rings' boxes: core, escort, picket.
const RINGS: [&str; 3] = ["shpCore", "shpEscrt", "shipPkt"];
/// A ring's slots (`0x5a1a90`): two rows of six.
const SLOTS: usize = 12;
/// A slot in its ring's box, and how far apart they are.
const SLOT: ([f32; 2], f32, f32) = ([2.0, 2.0], 30.0, 32.0);

const LIST: &str = "shpAvail";
/// Where the list's lines start in its box, how high its window is, and
/// how far across its scroll bar is.
const LIST_AT: [f32; 2] = [2.0, 2.0];
const LIST_HIGH: f32 = 276.0;
/// How high its bar's track is.
const LIST_TRACK: f32 = 249.0;
const LIST_BAR: f32 = 203.0;
/// A hull's heading and a ship's line: their layouts and heights.
const HEADING: (&str, f32) = ("availEnt", 49.0);
const LINE: (&str, f32) = ("textShip", 14.0);
const LINE_SIZE: [f32; 2] = [201.0, 14.0];
/// The most ships listed of one hull (`0x4ddbc0`).
const MOST_OF_HULL: usize = 99;
/// The most ships ADD takes at once (`0x4dd900`).
const MOST_ADDED: usize = 10;
/// A ship in a slot.
const ICON: &str = "shipIcon";
const ICON_SIZE: [f32; 2] = [28.0, 28.0];

const NAME: &str = "tskFName";
const NAME_WORDS: &str = "editBox";
const TOTAL: &str = "shpTotal";
const FORMATION: &str = "FormatnR";
const STEALTH: &str = "ReservsR/stealth";
const MODEL: &str = "ShipVoxR";
/// How far the pointer goes, across and down together, before a pressed
/// ship is dragged.
const DRAG: f32 = 2.0;

const ACCEPT: &str = "CnfrmRct";
const CANCEL: &str = "CncelRct";
const AUTO_BUILD: &str = "AutoBldR";
const ADD: &str = "AddShipR";
const REMOVE: &str = "ScrapRct";
const CLEAR: &str = "ClearBtn";

/// The most characters typed in either ASSEMBLY screen's name (`SRTXTEDT`).
pub const MAX_NAME: usize = 17;

/// The sizes, by their row: their words, and the short ones of a name
/// (`0x5a37b0`).
const SIZES: [[&str; 4]; 6] = [
    ["TSKSIZE0", "Detachment", "TSKNADET", "Det"],
    ["TSKSIZE1", "Squadron", "TSKSQUAD", "Squad"],
    ["TSKSIZE2", "Flotilla", "TSKNFLOT", "Flot"],
    ["TSKSIZE3", "Wave", "TSKNWAVE", "Wave"],
    ["TSKSIZE4", "Pack", "TSKNPACK", "Pack"],
    ["TSKSIZE5", "Armada", "TSKARMAD", "Armad"],
];
/// The missions, the same way.
pub(crate) const MISSIONS: [[&str; 4]; 8] = [
    ["TASKLRSS", "Long Range Attack", "TSKNLONG", "Long"],
    ["TASKSRSS", "Short Range Attack", "TSKSHORT", "Short"],
    ["TASKIFSS", "Indirect Fire", "TASKNAIF", "I.F."],
    ["TASKCASS", "Carrier", "TSKNCARR", "Carr"],
    ["TSKRCNSC", "Reconnaissance", "TSKNAREC", "Recon"],
    ["TSKTRNSP", "Transport", "TSKTRANS", "Trans"],
    ["TASKCLNY", "Colony", "TSKNACOL", "Col"],
    ["TASKOUTP", "Outpost", "TSKNOUTP", "Out"],
];
/// The ship missions (`MissionShipRules`).
pub(crate) const SHIP_MISSIONS: [[&str; 2]; 10] = [
    ["SHPMLRSS", "Long Range Attack"],
    ["SHPMSRSS", "Short Range Attack"],
    ["SHPMPLDS", "Planet Destroyer"],
    ["SHPMINDF", "Indirect Fire"],
    ["SHPMCARR", "Carrier"],
    ["SHPMPDEF", "Point Defense"],
    ["SHPMRCON", "Reconnaissance"],
    ["SHPMTRNS", "Transport"],
    ["SHPMCLNY", "Colony"],
    ["SHPMOUTP", "Outpost"],
];

/// The three dropdowns: their panels, rects and places in the panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Size,
    Mission,
    Reserves,
}

const MENUS: [(Menu, &str, [f32; 2]); 3] = [
    (Menu::Size, "CreateTF", [60.0, 31.0]),
    (Menu::Mission, "CreateTF", [60.0, 59.0]),
    (Menu::Reserves, "ReservsR", [7.0, 30.0]),
];
const MENU_BOX: &str = "dropDown";

/// A line of the ship list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// A hull's heading, with the first ship under it.
    Hull(ShipId),
    Ship(ShipId),
}

impl Line {
    fn layout(self) -> (&'static str, f32) {
        match self {
            Line::Hull(_) => HEADING,
            Line::Ship(_) => LINE,
        }
    }
}

/// What the original has put on the screen, which it redraws in three
/// parts: the list (`0x4ddbc0`), the rings (`0x4de250`), and the rules with
/// the total and two buttons (`0x4de7c0`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Drawn {
    list: Vec<Line>,
    rings: Slots,
    rules: Vec<(String, bool)>,
    total: usize,
    /// ACCEPT can be pressed.
    accept: bool,
}

/// The ships in each slot of each ring.
type Slots = [[Vec<ShipId>; SLOTS]; 3];

/// What a click on the screen does to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Stay,
    Close,
    /// ACCEPT: give the order and close.
    Order(Command),
    /// ACCEPT with Shift held: give the order and start another
    /// ([`Window::again`]), after an army with the Ground Forces screen.
    Again(Command),
}

/// The keys held at a click.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
}

/// A ship of the rings under a button held down: where it was pressed, and
/// where the pointer is once it has moved far enough to drag it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    ship: ShipId,
    from: [f32; 2],
    at: Option<[f32; 2]>,
}

/// The screen, open for one star.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub star: usize,
    /// The size and mission picked, rows of `TaskForceRules.txt`.
    size: usize,
    mission: usize,
    /// The mission the dropdown shows. With an army the mission stays
    /// Transport whatever is picked, but the words change (`0x5a1760`).
    /// In 1.3 it is always the mission.
    mission_words: usize,
    army: Option<Army>,
    /// The empire's star ships in no task force and no ring, those still
    /// waiting too.
    pool: Vec<ShipId>,
    /// How many ground units the ready ships carry when it opens.
    carry: i64,
    slots: Slots,
    /// The rules as the builder last worked them out, which may be before
    /// its last change.
    rules: Vec<(String, bool)>,
    drawn: Drawn,
    /// CLEAR ALL SHIPS takes the army's picture away too, but not the army
    /// (not in 1.3).
    army_shown: bool,
    /// Which ships the list shows: 0 all, then a ship mission, then the
    /// delay box.
    reserves: usize,
    stealth: bool,
    /// The list's lit lines, the last one clicked first of a Shift click.
    lit: Vec<ShipId>,
    from: Option<ShipId>,
    /// The lit ship in the rings.
    lit_slot: Option<ShipId>,
    /// The ship last clicked, whose figures show, and whether REMOVE has
    /// it still (`0x958c70`).
    picked: Option<ShipId>,
    removing: bool,
    add_on: bool,
    remove_on: bool,
    name: TextField,
    typing: bool,
    /// The task force's number, for its name.
    number: usize,
    menu: Option<Menu>,
    /// Why a ship could not be added, in the box over the screen.
    pub error: Option<String>,
    bar: Bar,
    drag: Option<Drag>,
    /// A ship was clicked since [`Window::posed`]: its model starts turning
    /// from its first pose.
    pose: bool,
}

fn word(game: Game<'_>, [key, plain]: [&str; 2]) -> String {
    game.word(key, plain)
}

fn task_rules<'a>(game: Game<'a>) -> Option<&'a TaskForceRules> {
    Some(&game.state.fleet_rules.as_deref()?.task_forces)
}

fn designs(game: Game<'_>) -> &[Design] {
    let e = game.state.empire(game.viewer);
    e.map_or(&[], |e| &e.designs[..])
}

fn ship(game: Game<'_>, id: ShipId) -> Option<&Ship> {
    game.state.fleets.ships.get(id.0 as usize)
}

fn design(game: Game<'_>, id: ShipId) -> Option<&Design> {
    designs(game).get(usize::from(ship(game, id)?.design))
}

/// Whether the screen's faults are put right (`docs/original-bugs.md`, 111
/// to 114 and 119): in a game of 1.3.
fn corrected(game: Game<'_>) -> bool {
    !game.state.edition.is_original()
}

/// The turns a ship still waits before it may serve.
fn waits(game: Game<'_>, id: ShipId) -> u8 {
    ship(game, id).map_or(0, |s| s.regroup)
}

/// Whether a ship of this mission may be in a ring (`0x5a0940`).
fn allowed(rules: &TaskForceRules, mission: u32, ring: usize) -> bool {
    let row = rules.ships.get(mission as usize);
    row.is_some_and(|r| [r.core, r.escort, r.picket][ring] != 0)
}

impl Window {
    /// Opens the screen (`0x4e0000`): with nothing in the rings on the size
    /// and mission `last` picked, or, for an army, filled for it at once.
    pub fn open(game: Game<'_>, star: usize, army: Option<Army>, last: (usize, usize)) -> Window {
        let mut w = Window {
            star,
            size: last.0,
            mission: last.1,
            mission_words: last.1,
            army,
            pool: Vec::new(),
            carry: 0,
            slots: Slots::default(),
            rules: Vec::new(),
            drawn: Drawn::default(),
            army_shown: true,
            reserves: 0,
            stealth: false,
            lit: Vec::new(),
            from: None,
            lit_slot: None,
            picked: None,
            removing: false,
            add_on: false,
            remove_on: false,
            name: TextField::new(MAX_NAME),
            typing: false,
            number: 0,
            menu: None,
            error: None,
            bar: Bar::default(),
            drag: None,
            pose: false,
        };
        let fleets = crate::main_screen::fleets_after(game.state, game.viewer, game.queued);
        if let Some(fleets) = fleets {
            let mine = |s: &&Ship| s.owner == game.viewer && !s.gone && s.task_force.is_none();
            let star_ship = |s: &&Ship| {
                let d = designs(game).get(usize::from(s.design));
                d.is_some_and(|d| d.kind == HullKind::Star)
            };
            let waiting = fleets.ships.iter().filter(mine).filter(star_ship);
            w.pool = waiting.map(|s| s.id).collect();
            sort_pool(game, &mut w.pool);
            // The length of the empire's list, empty places too.
            w.number = fleets.places_of(game.viewer) as usize;
        }
        let ready = w.pool.iter().filter(|&&id| waits(game, id) == 0);
        let room = ready.filter_map(|&id| design(game, id));
        w.carry = room.map(|d| d.troop_capacity).sum();
        if w.army.is_some() {
            w.mission = usize::from(fleet::TRANSPORT_TASK_FORCE);
            w.mission_words = w.mission;
            w.size = 2;
            w.fill(game);
        }
        w.work_out_rules(game);
        w.rename(game);
        w.draw_list(game);
        w.draw_rings();
        w.draw_rules(game);
        w
    }

    /// The screen for another task force after one accepted with Shift held
    /// (`0x4dd6f0`): the same size, mission, list and name.
    pub fn again(&self, game: Game<'_>) -> Window {
        let mut w = Window::open(game, self.star, None, (self.size, self.mission));
        w.reserves = self.reserves;
        w.name = self.name.clone();
        w.draw_list(game);
        w
    }

    /// The size and mission the next one opens on (`0x958c80`, `0x958c84`):
    /// the last ones picked, but for an army's.
    pub fn remembered(&self) -> Option<(usize, usize)> {
        (!self.for_army()).then_some((self.size, self.mission))
    }

    pub fn for_army(&self) -> bool {
        self.aboard().is_some()
    }

    /// The army that goes aboard. With another mission than Transport,
    /// which only 1.3 lets an army's task force have, it stays behind.
    fn aboard(&self) -> Option<&Army> {
        let transport = self.mission == usize::from(fleet::TRANSPORT_TASK_FORCE);
        self.army.as_ref().filter(|_| transport)
    }

    /// How many ground units go aboard.
    fn troops(&self) -> Option<i64> {
        self.aboard().map(|a| a.units.len() as i64)
    }

    /// The rings as the turn keeps them, slot after slot.
    fn rings(&self) -> Rings {
        let ring = |k: usize| self.slots[k].iter().flatten().copied().collect();
        Rings {
            core: ring(0),
            escorts: ring(1),
            pickets: ring(2),
        }
    }

    /// Takes every ship out of the rings (`0x5a2c80`), back into the pool
    /// where it was at first.
    fn empty(&mut self, game: Game<'_>) {
        let out = self.slots.iter_mut().flatten().flat_map(std::mem::take);
        let out: Vec<ShipId> = out.collect();
        self.pool.extend(out);
        sort_pool(game, &mut self.pool);
    }

    /// The rules in words, and whether the task force keeps each
    /// (`0x5a2d70`). An army the empire's ships cannot carry empties the
    /// rings and leaves one rule.
    fn work_out_rules(&mut self, game: Game<'_>) -> bool {
        if self.troops().is_some_and(|t| self.carry < t) {
            self.empty(game);
            self.rules = vec![("insufficient transports available".to_owned(), false)];
            return false;
        }
        let Some(rules) = task_rules(game) else {
            self.rules = Vec::new();
            return false;
        };
        let kept = fleet::ring_rules(
            rules,
            designs(game),
            &game.state.fleets.ships,
            self.mission as u8,
            self.size as u8,
            &self.rings(),
            self.troops(),
        );
        // The original has these words in its program, in English only.
        let words = |r: RingRule| match r {
            RingRule::Capacity(n) => format!("transport capacity needed: {n}"),
            RingRule::Ships { min, max } => format!("minimum ships: {min}, maximum ships {max}"),
            RingRule::Mission(n) => format!("minimum mission ships: {n}"),
            RingRule::Escorts(n) => format!("minimum ships in escort ring: {n}"),
            RingRule::Pickets(n) => format!("minimum ships in picket ring: {n}"),
        };
        self.rules = kept.iter().map(|&(r, kept)| (words(r), kept)).collect();
        !kept.is_empty() && kept.iter().all(|r| r.1)
    }

    /// The list redrawn (`0x4ddbc0`): the ships in the pool the dropdown
    /// and the Stealth box let through, under their hulls, the largest
    /// first. Its lit lines go dark.
    fn draw_list(&mut self, game: Game<'_>) {
        let delay_box = SHIP_MISSIONS.len() + 1;
        let mut hulls: Vec<(i64, Vec<ShipId>)> = Vec::new();
        for &id in &self.pool {
            let Some(d) = design(game, id) else { continue };
            let shown = match self.reserves {
                0 => waits(game, id) == 0,
                k if k == delay_box => waits(game, id) > 0,
                k => waits(game, id) == 0 && d.mission as usize == k - 1,
            };
            if !shown || (self.stealth && !d.stealthy()) {
                continue;
            }
            match hulls.iter_mut().find(|h| h.0 == d.hull_size) {
                Some(h) => h.1.push(id),
                None => hulls.push((d.hull_size, vec![id])),
            }
        }
        hulls.sort_by_key(|h| std::cmp::Reverse(h.0));
        self.drawn.list.clear();
        for (_, ships) in hulls {
            self.drawn.list.push(Line::Hull(ships[0]));
            let ships = ships.into_iter().take(MOST_OF_HULL);
            self.drawn.list.extend(ships.map(Line::Ship));
        }
        self.lit.clear();
        self.from = None;
    }

    /// The rings redrawn (`0x4de250`).
    fn draw_rings(&mut self) {
        self.drawn.rings = self.slots.clone();
        self.lit_slot = None;
    }

    /// The total, the rules and the buttons that go by them redrawn
    /// (`0x4de7c0`): the rules as last worked out, and only then worked out
    /// again for ACCEPT.
    fn draw_rules(&mut self, game: Game<'_>) {
        self.drawn.rules = self.rules.clone();
        self.drawn.total = self.slots.iter().flatten().map(Vec::len).sum();
        self.drawn.accept = self.work_out_rules(game);
    }

    /// Fills the rings from the pool as AUTO-BUILD does (`0x5a2170`, and
    /// `0x5a3190` for an army), whatever the list shows. Whether it could;
    /// if not, the rings are left empty.
    fn fill(&mut self, game: Game<'_>) -> bool {
        self.empty(game);
        let Some(rules) = task_rules(game) else {
            return false;
        };
        let ready = |id: &ShipId| waits(game, *id) == 0;
        let mut ships: Vec<ShipId> = self.pool.iter().copied().filter(ready).collect();
        let (all, designs) = (&game.state.fleets.ships, designs(game));
        let order = fleet::ShipOrder::FastestFirst;
        let built = if let Some(troops) = self.troops() {
            fleet::build_transport(rules, order, designs, all, &mut ships, troops).map(
                |(rings, size)| {
                    self.size = usize::from(size);
                    rings
                },
            )
        } else {
            let (mission, size) = (self.mission as u8, self.size as u8);
            let spread = fleet::SIZE_SETTINGS;
            fleet::build(
                rules, order, designs, all, &mut ships, mission, size, spread,
            )
        };
        let Some(rings) = built else {
            self.rules = vec![(self.shortage(game).to_owned(), false)];
            return false;
        };
        for (k, ring) in [rings.core, rings.escorts, rings.pickets]
            .iter()
            .enumerate()
        {
            for &id in ring {
                if let Some(slot) = self.slot_for(game, id, k) {
                    self.slots[k][slot].push(id);
                    self.pool.retain(|&p| p != id);
                }
            }
        }
        self.work_out_rules(game);
        true
    }

    /// Which ships AUTO-BUILD is short of (`0x5a3f50`).
    fn shortage(&self, game: Game<'_>) -> &'static str {
        let (mission, escort, picket) = (
            "insufficient mission ships to build taskforce",
            "insufficient escort ships to build taskforce",
            "insufficient picket ships to build taskforce",
        );
        let Some((sizes, row, rules)) = task_rules(game).and_then(|r| {
            let sizes = r.sizes.get(self.size)?;
            Some((sizes, r.missions.get(self.mission)?, r))
        }) else {
            return mission;
        };
        let ready = self.pool.iter().filter(|&&id| waits(game, id) == 0);
        let ready: Vec<u32> = ready
            .filter_map(|&id| Some(design(game, id)?.mission))
            .collect();
        let fits = |m: &&u32| row.ships.get(**m as usize) == Some(&1);
        let count = |ring: usize| ready.iter().filter(|&&m| allowed(rules, m, ring)).count();
        if ready.iter().filter(fits).count() < usize::from(sizes.mission) {
            mission
        } else if row.escort_rules && count(1) < usize::from(sizes.escorts) {
            escort
        } else if count(2) < usize::from(sizes.pickets) {
            picket
        } else {
            mission
        }
    }

    /// The slot a ship goes to in a ring: its design's, else the first
    /// empty one (`0x5a1a90`).
    fn slot_for(&self, game: Game<'_>, id: ShipId, ring: usize) -> Option<usize> {
        let of = |id: ShipId| ship(game, id).map(|s| s.design);
        let slots = &self.slots[ring];
        let same = |s: &Vec<ShipId>| s.first().is_some_and(|&f| of(f) == of(id));
        let own = slots.iter().position(same);
        own.or_else(|| slots.iter().position(Vec::is_empty))
    }

    /// Puts a ship of the pool in the first ring its mission allows
    /// (`0x5a19e0`), or says why it cannot be.
    fn add(&mut self, game: Game<'_>, id: ShipId) {
        let (Some(rules), Some(d)) = (task_rules(game), design(game, id)) else {
            return;
        };
        let Some(ring) = (0..3).find(|&k| allowed(rules, d.mission, k)) else {
            self.error = Some("INTERNAL: No valid ring for this ship".to_owned());
            return;
        };
        if waits(game, id) > 0 {
            self.error = Some("Ship is in delay box".to_owned());
            return;
        }
        let Some(slot) = self.slot_for(game, id, ring) else {
            self.error = Some("no empty slots in ring".to_owned());
            return;
        };
        let Some(i) = self.pool.iter().position(|&p| p == id) else {
            self.error = Some("INTERNAL: couldn't find ship".to_owned());
            return;
        };
        self.pool.remove(i);
        self.slots[ring][slot].push(id);
        self.work_out_rules(game);
    }

    /// Takes a ship out of the rings, to the end of the pool (`0x5a1d10`),
    /// or in 1.3 to where it was.
    fn remove(&mut self, game: Game<'_>, id: ShipId) {
        for slot in self.slots.iter_mut().flatten() {
            if let Some(i) = slot.iter().position(|&s| s == id) {
                slot.remove(i);
                self.pool.push(id);
                if corrected(game) {
                    sort_pool(game, &mut self.pool);
                }
                self.work_out_rules(game);
                return;
            }
        }
    }

    /// Moves a ship from one ring to another (`0x5a1ea0`), without working
    /// the rules out again. Where the new ring has a slot of its design, it
    /// goes to the slot numbered as the one it leaves, whatever is there
    /// (`docs/original-bugs.md`, 114); else to the first empty one.
    ///
    /// In 1.3 it goes to the slot it is dropped on, `on`, also within its
    /// ring, or where ADD would put it if another design has that one, and
    /// the rules are worked out again.
    fn change_ring(&mut self, game: Game<'_>, id: ShipId, (to, on): (usize, usize)) {
        let (Some(rules), Some(d)) = (task_rules(game), design(game, id)) else {
            return;
        };
        if !allowed(rules, d.mission, to) {
            return;
        }
        let place = (0..3).find_map(|k| {
            let slot = self.slots[k].iter().position(|s| s.contains(&id))?;
            Some((k, slot))
        });
        let Some((from, slot)) = place else {
            return;
        };
        if corrected(game) {
            let of = |id: ShipId| ship(game, id).map(|s| s.design);
            let there = self.slots[to][on].first();
            let into = if there.is_none_or(|&t| of(t) == of(id)) {
                Some(on)
            } else if from == to {
                None
            } else {
                self.slot_for(game, id, to)
            };
            if let Some(into) = into.filter(|&i| (to, i) != (from, slot)) {
                self.slots[from][slot].retain(|&s| s != id);
                self.slots[to][into].push(id);
                self.work_out_rules(game);
            }
            return;
        }
        if from == to {
            return;
        }
        let Some(found) = self.slot_for(game, id, to) else {
            return;
        };
        let into = if self.slots[to][found].is_empty() {
            found
        } else {
            slot
        };
        self.slots[from][slot].retain(|&s| s != id);
        self.slots[to][into].push(id);
    }

    /// The left button goes down at `p`: a ship of the rings there may be
    /// dragged from now on. It is picked only as the button is let go
    /// ([`click`](Window::click)).
    pub fn press(&mut self, areas: &[Area], p: [f32; 2]) {
        self.drag = None;
        if self.error.is_none() && self.menu.is_none() {
            self.drag = self.ring_ship(areas, p).map(|ship| Drag {
                ship,
                from: p,
                at: None,
            });
        }
    }

    /// The button is let go with no ship dragged.
    pub fn let_go(&mut self) {
        self.drag = None;
    }

    /// The pointer at `p` with the button held: it drags the ship pressed
    /// in the rings, once it has gone far enough. Whether one is dragged.
    pub fn drag_to(&mut self, p: [f32; 2]) -> bool {
        let Some(drag) = &mut self.drag else {
            return false;
        };
        let gone = (p[0] - drag.from[0]).abs() + (p[1] - drag.from[1]).abs();
        if drag.at.is_some() || gone > DRAG {
            drag.at = Some(p);
        }
        drag.at.is_some()
    }

    /// The button let go at `p` (`0x4dfcb0`): a ship dragged onto the list
    /// leaves the rings, one dragged onto a ring's slot goes to that ring,
    /// and anywhere else it stays. No ship is picked any more then, though
    /// the figures and buttons stay. Whether one was dragged.
    pub fn drop_at(&mut self, game: Game<'_>, areas: &[Area], p: [f32; 2]) -> bool {
        let Some(Drag {
            ship, at: Some(_), ..
        }) = self.drag.take()
        else {
            return false;
        };
        let list = areas.iter().find(|a| a.name == LIST);
        let on_list = list.is_some_and(|a| a.contains(p) && p[0] < a.at[0] + LIST_BAR);
        let slot = Window::slot_at(areas, p);
        if on_list {
            self.remove(game, ship);
        } else if let Some(slot) = slot {
            self.change_ring(game, ship, slot);
        }
        self.draw_list(game);
        self.draw_rings();
        if on_list || slot.is_some() {
            self.draw_rules(game);
        }
        true
    }

    /// ADD SELECTED SHIP TO TASK FORCE (`0x4dd900`).
    fn press_add(&mut self, game: Game<'_>) {
        if !self.add_on {
            return;
        }
        let lit: Vec<ShipId> = self.lit.iter().copied().take(MOST_ADDED).collect();
        for id in lit {
            self.add(game, id);
        }
        self.draw_rings();
        self.draw_list(game);
        self.draw_rules(game);
        self.add_on = false;
    }

    /// Remove Selected Unit (`0x4e0100`).
    fn press_remove(&mut self, game: Game<'_>) {
        if !self.remove_on {
            return;
        }
        if let (Some(id), true) = (self.picked, self.removing) {
            self.remove(game, id);
            self.draw_list(game);
            self.draw_rings();
            self.draw_rules(game);
            self.removing = false;
            self.remove_on = false;
        }
    }

    /// Clear All Ships (`0x4debc0`).
    fn press_clear(&mut self, game: Game<'_>) {
        if self.drawn.total == 0 {
            return;
        }
        self.empty(game);
        if corrected(game) {
            self.work_out_rules(game);
        } else {
            self.army_shown = false;
        }
        self.draw_rules(game);
        self.draw_list(game);
        self.draw_rings();
    }

    /// AUTO-BUILD (`0x4e02a0`). Nothing is redrawn when it cannot, but in
    /// 1.3, where the rules then say why.
    fn press_auto_build(&mut self, game: Game<'_>) {
        if self.fill(game) || corrected(game) {
            self.draw_rings();
            self.draw_rules(game);
            self.draw_list(game);
        }
    }

    /// The name (`0x5a37b0`): a number, two spaces, then the short words of
    /// the mission and the size.
    fn rename(&mut self, game: Game<'_>) {
        let short = |table: &[[&str; 4]], i: usize| {
            let row = table.get(i);
            row.map_or(String::new(), |r| word(game, [r[2], r[3]]))
        };
        let mission = short(&MISSIONS, self.mission);
        let size = short(&SIZES, self.size);
        let name = format!("{}  {mission} {size}", self.number);
        self.name = TextField::holding(&name, MAX_NAME);
    }

    /// A dropdown's line picked (`0x4df9a0`, `0x4dfc20`).
    fn choose(&mut self, game: Game<'_>, menu: Menu, i: usize) {
        match menu {
            Menu::Size => {
                self.size = i;
                self.work_out_rules(game);
            }
            Menu::Mission => {
                self.mission_words = i;
                if self.army.is_none() || corrected(game) {
                    self.mission = i;
                    self.work_out_rules(game);
                }
                if self.army.is_some() && corrected(game) {
                    // Transport again, with too few of them, empties the rings.
                    self.draw_rings();
                    self.draw_list(game);
                }
            }
            Menu::Reserves => {
                self.reserves = i;
                self.draw_list(game);
                return;
            }
        }
        self.rename(game);
        self.draw_rules(game);
    }

    /// The open dropdown, if any.
    pub fn menu(&self, game: Game<'_>, areas: &[Area]) -> Option<Dropdown> {
        let menu = self.menu?;
        let (.., panel, [x, y]) = MENUS.into_iter().find(|m| m.0 == menu)?;
        let panel = areas.iter().find(|a| a.name == panel)?.at;
        let at = [panel[0] + x, panel[1] + y];
        let size = areas
            .iter()
            .find(|a| a.name == MENU_BOX && a.at == at)?
            .size;
        let rules = task_rules(game)?;
        let long = |r: &[&str; 4]| Item::from(word(game, [r[0], r[1]]));
        let (items, picked) = match menu {
            Menu::Size => {
                let sizes = SIZES.iter().take(rules.sizes.len());
                (sizes.map(long).collect(), self.size)
            }
            Menu::Mission => {
                let missions = MISSIONS.iter().take(rules.missions.len());
                let mut items: Vec<Item> = missions.map(long).collect();
                // Transport is only for an army.
                let transport = items.get_mut(usize::from(fleet::TRANSPORT_TASK_FORCE));
                if let (Some(t), None) = (transport, &self.army) {
                    t.greyed = true;
                }
                (items, self.mission_words)
            }
            Menu::Reserves => {
                let all = (0..SHIP_MISSIONS.len() + 2).map(|i| reserves_word(game, i));
                (all.map(Item::from).collect(), self.reserves)
            }
        };
        Some(Dropdown::open(at, size, items, picked))
    }

    /// ACCEPT (`0x4dd6f0`), once every rule is kept. At a star that does
    /// not gather the empire's fleets the original makes nothing
    /// (`0x5a27d0`) and closes all the same.
    fn press_accept(&mut self, game: Game<'_>, held: Held) -> Answer {
        if !self.work_out_rules(game) {
            return Answer::Stay;
        }
        if !crate::main_screen::gathers(game.state, self.star, game.viewer) {
            return Answer::Close;
        }
        let (Ok(star), Ok(mission), Ok(size)) = (
            u32::try_from(self.star),
            u8::try_from(self.mission),
            u8::try_from(self.size),
        ) else {
            return Answer::Close;
        };
        let order = Command::FormChosenTaskForce {
            star: StarId(star),
            mission,
            size,
            name: self.name.text.clone(),
            rings: self.rings(),
            army: self.aboard().cloned(),
        };
        if held.shift {
            Answer::Again(order)
        } else {
            Answer::Order(order)
        }
    }

    /// Whether a ship was clicked since this was last asked, which starts
    /// its model's turning again.
    pub fn posed(&mut self) -> bool {
        std::mem::take(&mut self.pose)
    }

    /// The name's box, for the mouse.
    pub fn typed_name(&mut self) -> &mut TextField {
        &mut self.name
    }

    /// Whether the name is being typed.
    pub fn typing(&self) -> bool {
        self.typing && self.error.is_none()
    }

    /// A press beside the window ends it, the name kept as typed.
    pub fn stop_typing(&mut self) {
        self.typing = false;
    }

    /// Whether one of its lists, or the box over it, is open: it takes the
    /// next click, wherever that is.
    pub fn list_down(&self) -> bool {
        self.menu.is_some() || self.asks()
    }

    /// Whether the box saying why a ship cannot join is up.
    pub fn asks(&self) -> bool {
        self.error.is_some()
    }

    /// A key while it is. Enter presses ACCEPT (`0x4dee80`). Escape
    /// is the screen's own.
    pub fn key(&mut self, game: Game<'_>, key: &Key, held: Held) -> Answer {
        if *key == Key::Enter {
            self.typing = false;
            if self.drawn.accept {
                return self.press_accept(game, held);
            }
            return Answer::Stay;
        }
        self.typing = self.name.key(key);
        Answer::Stay
    }

    /// Escape: closes the box over the screen.
    /// Whether there was one.
    pub fn escape(&mut self) -> bool {
        self.error.take().is_some()
    }

    /// How high each line of the list is, and how the list fits its window.
    fn heights(&self) -> (Vec<f32>, Fit) {
        let each: Vec<f32> = self.drawn.list.iter().map(|l| l.layout().1).collect();
        let fit = Fit::new(LIST_HIGH, each.iter().sum()).on_track(LIST_TRACK);
        (each, fit)
    }

    /// The mouse wheel turned `by` presses of an arrow at `p`.
    pub fn wheel(&mut self, areas: &[Area], p: [f32; 2], by: isize) {
        let on = areas.iter().any(|a| a.name == LIST && a.contains(p));
        if on && self.menu.is_none() && self.error.is_none() {
            self.bar = self.bar.step(by, self.heights().1);
        }
    }

    /// The slot under `p`: its ring, its place and where it is.
    fn slot_at(areas: &[Area], p: [f32; 2]) -> Option<(usize, usize)> {
        RINGS.iter().enumerate().find_map(|(k, name)| {
            let ring = areas.iter().find(|a| a.name == *name)?;
            (0..SLOTS)
                .find(|&i| {
                    let at = slot_place(ring.at, i);
                    (0..2).all(|n| (at[n]..at[n] + SLOT.1).contains(&p[n]))
                })
                .map(|i| (k, i))
        })
    }

    /// The ship of the rings whose picture is under `p`: the last one drawn
    /// in its slot, which is on top.
    fn ring_ship(&self, areas: &[Area], p: [f32; 2]) -> Option<ShipId> {
        let (ring, slot) = Window::slot_at(areas, p)?;
        self.drawn.rings[ring][slot].last().copied()
    }

    /// Whether a right press at `p` does anything: on a ship in a ring
    /// (`0x4de1c0`), or to close an open menu.
    pub fn takes_right(&self, areas: &[Area], p: [f32; 2]) -> bool {
        self.error.is_none() && (self.menu.is_some() || self.ring_ship(areas, p).is_some())
    }

    /// A click on a ship in the list or the rings: it lights up and its
    /// figures show (`0x4df490`).
    fn pick(&mut self, id: ShipId, in_ring: bool) {
        self.picked = Some(id);
        self.pose = true;
        self.removing = true;
        self.remove_on = in_ring;
        self.add_on = !in_ring;
    }

    /// The list's lit lines after a click on one: it alone, with Ctrl held
    /// too, or with Shift all from the last one clicked (`0x70e620`,
    /// `0x70e7e0`).
    fn light(&mut self, id: ShipId, held: Held) {
        let ships = self.drawn.list.iter().filter_map(|l| match l {
            Line::Ship(s) => Some(*s),
            Line::Hull(_) => None,
        });
        let ships: Vec<ShipId> = ships.collect();
        let place = |id: ShipId| ships.iter().position(|&s| s == id);
        if let (true, Some(from), Some(to)) = (held.shift, self.from.and_then(place), place(id)) {
            for &s in &ships[from.min(to)..=from.max(to)] {
                if !self.lit.contains(&s) {
                    self.lit.push(s);
                }
            }
        } else {
            self.lit = vec![id];
        }
        self.from = Some(id);
        self.lit_slot = None;
    }

    /// A click at `p` on the screen's `areas`.
    pub fn click(
        &mut self,
        game: Game<'_>,
        areas: &[Area],
        p: [f32; 2],
        double: bool,
        right: bool,
        held: Held,
    ) -> Answer {
        if self.error.is_some() {
            if crate::question::closed(p) {
                self.error = None;
            }
            return Answer::Stay;
        }
        if self.menu.is_some() {
            // Any click closes the list; one on a line picks it.
            let list = self.menu(game, areas);
            let line = list.and_then(|l| {
                let i = l.line_at(p)?;
                (!l.items[i].greyed).then_some(i)
            });
            screen::set_pressed(crate::dropdown::CLOSE);
            if let (Some(menu), Some(i)) = (self.menu.take(), line) {
                self.choose(game, menu, i);
            }
            return Answer::Stay;
        }
        self.typing = false;
        self.drag = None;
        let at = |name: &str| areas.iter().find(|a| a.name == name);
        if let Some(area) = at(LIST).filter(|a| a.contains(p)) {
            let (tall, fit) = self.heights();
            let y = p[1] - area.at[1] - LIST_AT[1];
            if p[0] >= area.at[0] + LIST_BAR {
                self.bar = self.bar.press(y, fit);
                return Answer::Stay;
            }
            for (k, top) in showing(&tall, self.bar.above(fit), fit.room) {
                let on = (top..top + tall[k]).contains(&y);
                if let (Line::Ship(id), true) = (self.drawn.list[k], on) {
                    screen::set_pressed(screen::LIST_PICK);
                    if double {
                        self.press_add(game);
                    } else if !right {
                        self.light(id, held);
                        self.pick(id, false);
                    }
                    break;
                }
            }
            return Answer::Stay;
        }
        if let Some(id) = self.ring_ship(areas, p) {
            self.lit.clear();
            self.from = None;
            self.lit_slot = Some(id);
            self.pick(id, true);
            if double || right {
                self.press_remove(game);
            }
            return Answer::Stay;
        }
        if at(NAME).is_some_and(|a| a.contains(p)) {
            self.typing = true;
            return Answer::Stay;
        }
        let Some(hit) = screen::hit(areas, p) else {
            return Answer::Stay;
        };
        let menu = MENUS.into_iter().find(|(_, panel, place)| {
            let panel = at(panel).map_or([0.0; 2], |a| a.at);
            hit.name == MENU_BOX && hit.at == [panel[0] + place[0], panel[1] + place[1]]
        });
        if let Some((menu, ..)) = menu {
            // The box takes the left button alone.
            if !right {
                self.menu = Some(menu);
            }
            return Answer::Stay;
        }
        match hit.name.as_str() {
            CANCEL => return Answer::Close,
            ACCEPT if self.drawn.accept => return self.press_accept(game, held),
            AUTO_BUILD => self.press_auto_build(game),
            ADD => self.press_add(game),
            REMOVE => self.press_remove(game),
            CLEAR => self.press_clear(game),
            "stealth" => {
                self.stealth = !self.stealth;
                self.draw_list(game);
            }
            _ => {}
        }
        Answer::Stay
    }

    /// The lines of the list and the ships in the rings, laid out on the
    /// screen's `areas`.
    pub fn pieces(&self, game: Game<'_>, areas: &[Area]) -> Vec<Piece> {
        let mut out = Vec::new();
        let icon = |id: ShipId| {
            let picture = design(game, id).map(|d| ship_picture(game.state, game.viewer, d));
            picture.unwrap_or_default()
        };
        if let Some(area) = areas.iter().find(|a| a.name == LIST) {
            let top = area.at[1] + LIST_AT[1];
            let (tall, fit) = self.heights();
            for (k, down) in showing(&tall, self.bar.above(fit), fit.room) {
                let line = self.drawn.list[k];
                let mut view = View::default();
                let mut lit = None;
                match line {
                    Line::Hull(id) => {
                        view.texts.insert("shipName".into(), hull_word(game, id));
                        view.pictures.insert("shipIcon".into(), icon(id));
                    }
                    Line::Ship(id) => {
                        view.texts.insert("shipName".into(), ship_words(game, id));
                        lit = self.lit.contains(&id).then_some(LINE_SIZE);
                    }
                }
                out.push(Piece {
                    layout: line.layout().0,
                    at: [area.at[0] + LIST_AT[0], top + down],
                    view,
                    lit,
                    cut: Some([top, top + fit.room]),
                });
            }
        }
        for (name, slots) in RINGS.iter().zip(&self.drawn.rings) {
            let Some(ring) = areas.iter().find(|a| a.name == *name) else {
                continue;
            };
            for (i, slot) in slots.iter().enumerate() {
                let Some(&top) = slot.last() else { continue };
                let mut view = View::default();
                view.pictures.insert(ICON.into(), icon(top));
                view.texts.insert(ICON.into(), slot.len().to_string());
                let [x, y] = slot_place(ring.at, i);
                out.push(Piece {
                    layout: ICON,
                    at: [x + 1.0, y + 1.0],
                    view,
                    lit: (self.lit_slot == Some(top)).then_some(ICON_SIZE),
                    cut: None,
                });
            }
        }
        if let Some(Drag {
            ship, at: Some(p), ..
        }) = self.drag
        {
            let mut view = View::default();
            view.pictures.insert(ICON.into(), icon(ship));
            view.texts.insert(ICON.into(), String::new());
            out.push(Piece {
                layout: ICON,
                at: [p[0] - ICON_SIZE[0] / 2.0, p[1] - ICON_SIZE[1] / 2.0],
                view,
                lit: None,
                cut: None,
            });
        }
        out
    }

    /// What the screen shows, but for its [`Window::pieces`] and open list.
    pub fn content(&self, game: Game<'_>) -> ScreenContent {
        let mut c = ScreenContent::default();
        let v = &mut c.view;
        let long = |table: &[[&str; 4]], i: usize| {
            let row = table.get(i);
            row.map_or(String::new(), |r| word(game, [r[0], r[1]]))
        };
        for (menu, panel, [x, y]) in MENUS {
            let words = match menu {
                Menu::Size => long(&SIZES, self.size),
                Menu::Mission => long(&MISSIONS, self.mission_words),
                Menu::Reserves => reserves_word(game, self.reserves),
            };
            v.texts.insert(format!("{panel}/{MENU_BOX}@{x},{y}"), words);
        }
        let rules = &self.drawn.rules;
        rule_words(rules, game.strings, &mut v.texts, &mut v.red);
        v.texts.insert(TOTAL.into(), self.drawn.total.to_string());
        v.texts
            .insert(NAME_WORDS.into(), self.name.shown(self.typing));
        v.checks.insert(STEALTH.into(), self.stealth);
        let family = crate::planet_screen::family_of(game.state, game.viewer);
        // The first half of the missions fly in a circle (`0x4df9a0`).
        let missions = task_rules(game).map_or(MISSIONS.len(), |r| r.missions.len());
        let shape = if self.mission_words < missions / 2 {
            "Circle"
        } else {
            "Delta"
        };
        let family = if FAMILIES[family] == "Ich" {
            "Ith"
        } else {
            FAMILIES[family]
        };
        v.pictures
            .insert(FORMATION.into(), format!("pic_{family}{shape}"));
        // At its own size in the middle of its box.
        if let (Some(army), true) = (self.aboard(), self.army_shown) {
            let picture = army_picture(game, army).unwrap_or_default();
            v.pictures.insert("armyHold/army".into(), picture);
        }
        // The figures of the ship last clicked.
        let d = self.picked.and_then(|id| design(game, id));
        let speed = |d: &Design| format!("({}) {}", d.warp_speed.trunc(), d.system_speed());
        let mission = |d: &Design| {
            let row = SHIP_MISSIONS.get(d.mission as usize);
            row.map_or(String::new(), |r| word(game, *r))
        };
        let hull = self.picked.map(|id| hull_word(game, id));
        for (rect, words) in [
            ("ShipNmeR", d.map(|d| d.name.clone())),
            ("ShpStylR", hull),
            ("ShpSpedR", d.map(speed)),
            ("ShpMssnR", d.map(mission)),
        ] {
            v.texts
                .insert(format!("{rect}/EUINRect@43,0"), words.unwrap_or_default());
        }
        if let Some(d) = d {
            v.models
                .insert(MODEL.into(), ship_model(game.state, game.viewer, d));
            v.poses.insert(MODEL.into(), SHIP_POSE);
        }
        self.bar.show_thumb(THUMB, self.heights().1, v);
        // The original leaves these two ready with no ship to take.
        let (mut add, mut remove) = (self.add_on, self.remove_on);
        if corrected(game) {
            let in_rings = |id: ShipId| self.slots.iter().flatten().any(|s| s.contains(&id));
            add &= !self.lit.is_empty();
            remove &= self.picked.is_some_and(in_rings);
        }
        for (button, on) in [
            (ACCEPT, self.drawn.accept),
            (CLEAR, self.drawn.total > 0),
            (ADD, add),
            (REMOVE, remove),
        ] {
            if !on {
                v.buttons.insert(button.into(), 3);
            }
        }
        c
    }
}

/// The name the list's thumb gives.
const THUMB: &str = "SclrHook";

thread_local! {
    /// The original's sort keeps a counter from one sort to the next
    /// (`0x9592cc`, -4 to 4) that moves the places it picks its pivots from.
    /// It starts the game at -4 and every sort of ships moves it on, the
    /// computer players' too, so the order of ships of one speed cannot be
    /// told from the game. The port starts where the original stood when
    /// cthis opened the screen on a loaded turn 200.
    static PIVOT: std::cell::Cell<isize> = const { std::cell::Cell::new(2) };
}

/// Puts the pool in the builder's order: the ships as the empire has them,
/// sorted (`0x5a4650`) with the fastest between stars first, then in a
/// system (`0x5a42e0`). In 1.3 ships of one speed keep the empire's order, as
/// in the original's network games (`0x5a4390`).
fn sort_pool(game: Game<'_>, pool: &mut [ShipId]) {
    pool.sort_unstable();
    let speeds = |id: &ShipId| design(game, *id).map(|d| (d.warp_speed, d.system_speed()));
    if corrected(game) {
        pool.sort_by_key(|id| std::cmp::Reverse(speeds(id)));
        return;
    }
    PIVOT.with(|p| {
        let mut turn = p.get();
        quick_sort(pool, &|a, b| speeds(a) > speeds(b), &mut turn);
        p.set(turn);
    });
}

/// The original's own sort (`0x5a4650`), which does not keep the order of
/// equals: ships of one speed come out mixed, and the list shows them so.
pub(crate) fn quick_sort<T>(mut v: &mut [T], less: &dyn Fn(&T, &T) -> bool, turn: &mut isize) {
    let step = |turn: &mut isize| {
        let now = *turn;
        *turn = if now >= 4 { -4 } else { now + 1 };
        now
    };
    loop {
        let n = v.len();
        if n < 21 {
            for i in 0..n.saturating_sub(1) {
                let mut least = i;
                for j in i + 1..n {
                    if less(&v[j], &v[least]) {
                        least = j;
                    }
                }
                v.swap(i, least);
            }
            return;
        }
        // The middle one of three goes to the end, as the pivot.
        let p = n - 1;
        let (a, b) = (step(turn), step(turn));
        let near = |by: isize, at: usize| at.saturating_add_signed(by % 5);
        let (p1, p2) = (near(a, n / 4), near(b, n * 3 / 4));
        let (over, under) = (!less(&v[p], &v[p1]), less(&v[p2], &v[p]));
        match (over, under) {
            (true, false) => {}
            (false, true) => v.swap(p1, p2),
            _ => {
                if less(&v[p2], &v[p1]) {
                    v.swap(p1, p2);
                }
                v.swap(if over { p2 } else { p1 }, p);
            }
        }
        let mut i = 0;
        while less(&v[i], &v[p]) {
            i += 1;
        }
        let mut j = p;
        loop {
            j -= 1;
            if i == j || less(&v[j], &v[p]) {
                break;
            }
        }
        if i < j {
            v.swap(i, j);
            i += 1;
            loop {
                while less(&v[i], &v[p]) {
                    i += 1;
                }
                loop {
                    j -= 1;
                    if less(&v[j], &v[p]) {
                        break;
                    }
                }
                if j <= i {
                    break;
                }
                v.swap(i, j);
                i += 1;
            }
        }
        if i == 0 {
            // None before the pivot: its equals go first and are done.
            v.swap(0, p);
            i = 1;
            let mut q = p;
            if !less(&v[0], &v[q]) {
                while i != n && !less(&v[0], &v[i]) {
                    i += 1;
                }
                if i < q {
                    v.swap(i, q);
                }
            }
            if i < q {
                loop {
                    while !less(&v[0], &v[i]) {
                        i += 1;
                    }
                    loop {
                        q -= 1;
                        if !less(&v[0], &v[q]) {
                            break;
                        }
                    }
                    if q <= i {
                        break;
                    }
                    v.swap(i, q);
                    i += 1;
                }
            }
            v = &mut v[i..];
        } else {
            let (low, high) = v.split_at_mut(i);
            let (short, long) = if low.len() < high.len() {
                (low, high)
            } else {
                (high, low)
            };
            quick_sort(short, less, turn);
            v = long;
        }
    }
}

fn slot_place(ring: [f32; 2], slot: usize) -> [f32; 2] {
    let ([x, y], _, step) = SLOT;
    let (across, down) = ((slot % 6) as f32, (slot / 6) as f32);
    [ring[0] + x + across * step, ring[1] + y + down * step]
}

/// The words of a line of the Reserves dropdown.
fn reserves_word(game: Game<'_>, i: usize) -> String {
    match i.checked_sub(1) {
        None => word(game, ["TFALLRSV", "All Reserves"]),
        Some(m) => {
            let row = SHIP_MISSIONS.get(m).copied();
            word(game, row.unwrap_or(["TFDLAYBX", "Delay Box"]))
        }
    }
}

fn hull_word(game: Game<'_>, id: ShipId) -> String {
    let size = design(game, id).map_or(0, |d| d.hull_size - 1);
    game.word(&format!("TAHULL{size:02}"), "")
}

/// A ship's line (`0x4ddbc0`): its design, the turns it still waits, and a
/// colony ship's race.
fn ship_words(game: Game<'_>, id: ShipId) -> String {
    let Some(d) = design(game, id) else {
        return String::new();
    };
    let mut words = d.name.clone();
    let turns = waits(game, id);
    if turns > 0 {
        words.push_str(&format!(" ({turns})"));
    }
    if d.colony_pods > 0 {
        let race = game.state.empire(game.viewer).and_then(|e| {
            let race = game.state.races.as_ref()?.race_for(e.id, e.race)?.race;
            crate::system_screen::race_word(game.strings, race.species, race.race)
        });
        if let Some(race) = race {
            words.push_str(&format!(" ({race})"));
        }
    }
    words
}

/// The army's picture (`0x4b5c00`): its first unit's type, small.
fn army_picture(game: Game<'_>, army: &Army) -> Option<String> {
    let pool = &game.state.empire(game.viewer)?.troop_pool;
    let unit = pool.get(*army.units.first()? as usize)?.as_ref()?;
    let kind = match unit.rows.kind {
        2 => "Mobile",
        3 => "Tnk",
        4 => "Bat",
        _ => "Trp",
    };
    let family = crate::planet_screen::family_of(game.state, game.viewer);
    Some(format!("{}{kind}_SM", FAMILIES[family]))
}

/// The model of a design (`0x4dffb0`): its file and object.
fn ship_model(
    state: &moo3_sim::GameState,
    viewer: moo3_core::EmpireId,
    d: &Design,
) -> (String, String) {
    let race = state.races.as_ref().zip(state.empire(viewer));
    let race = race.and_then(|(r, e)| r.race_for(e.id, e.race));
    let file = moo3_data::model::ships_file(race.map_or(0, |i| i.race.species), true);
    let object = match graphic(d) {
        8 => "trn01".to_owned(),
        n => format!("shp0{n}"),
    };
    (file, object)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use moo3_core::EmpireId;
    use moo3_data::Strings;
    use moo3_sim::ground::Trooper;
    use moo3_sim::{CommandBuffer, GameState, Issuer};

    const ME: EmpireId = EmpireId(1);

    /// The screen's controls where its layout has them.
    fn areas() -> Vec<Area> {
        let area = |name: &str, at: [f32; 2], size, clickable| Area {
            name: name.into(),
            at,
            size,
            opens: None,
            clickable,
            label: String::new(),
            press: "",
            rollover: None,
            local: at,
            lights: false,
            repeats: false,
            track: None,
            waits: false,
        };
        let mut all = vec![
            area("CreateTF", [22.0, 91.0], [225.0, 116.0], false),
            area("ReservsR", [550.0, 128.0], [219.0, 56.0], false),
            area(LIST, [550.0, 191.0], [219.0, 280.0], false),
            area(NAME, [130.0, 219.0], [126.0, 20.0], false),
            area(ACCEPT, [685.0, 510.0], [91.0, 28.0], true),
            area(CANCEL, [596.0, 510.0], [86.0, 28.0], true),
            area(AUTO_BUILD, [131.0, 179.0], [84.0, 20.0], true),
            area(ADD, [568.0, 478.0], [192.0, 20.0], true),
            area(REMOVE, [150.0, 472.0], [104.0, 20.0], true),
            area(CLEAR, [172.0, 497.0], [81.0, 20.0], true),
            area("stealth", [724.0, 158.0], [18.0, 18.0], true),
        ];
        for (i, name) in RINGS.into_iter().enumerate() {
            all.push(area(
                name,
                [63.0, 257.0 + 71.0 * i as f32],
                [194.0, 66.0],
                false,
            ));
        }
        for (menu, panel, [x, y]) in MENUS {
            let p = all.iter().find(|a| a.name == panel).unwrap().at;
            let wide = if menu == Menu::Reserves { 145.0 } else { 134.0 };
            all.push(area(MENU_BOX, [p[0] + x, p[1] + y], [wide, 17.0], true));
        }
        all
    }

    /// A game whose player has their starting ships free at home, and an
    /// army of four waiting.
    fn game() -> Option<(GameState, usize)> {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return None;
        };
        let home = state.empire(ME).unwrap().home.unwrap().0 as usize;
        let mine = state.fleets.task_forces.iter();
        let mine = mine.filter(|t| t.owner == ME && t.active());
        let commands = mine
            .map(|t| Command::DisbandTaskForce { task_force: t.id })
            .collect();
        send(&mut state, commands);
        for s in &mut state.fleets.ships {
            s.regroup = 0;
        }
        state.empires[1].troop_pool = vec![Some(Trooper::default()); 4];
        Some((state, home))
    }

    fn send(state: &mut GameState, commands: Vec<Command>) {
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(ME),
            turn: state.turn,
            commands,
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }

    fn at<'a>(state: &'a GameState, strings: &'a Strings, queued: &'a [Command]) -> Game<'a> {
        Game {
            state,
            viewer: ME,
            queued,
            strings,
        }
    }

    fn middle(name: &str) -> [f32; 2] {
        let all = areas();
        let a = all.iter().find(|a| a.name == name).unwrap();
        [a.at[0] + 5.0, a.at[1] + 5.0]
    }

    fn press(w: &mut Window, game: Game<'_>, p: [f32; 2]) -> Answer {
        w.click(game, &areas(), p, false, false, Held::default())
    }

    /// Picks line `i` of the dropdown, scrolling to it where it does not show.
    fn pick(w: &mut Window, game: Game<'_>, menu: Menu, i: usize) {
        let all = areas();
        let (_, panel, [x, y]) = MENUS.into_iter().find(|m| m.0 == menu).unwrap();
        let p = all.iter().find(|a| a.name == panel).unwrap().at;
        press(w, game, [p[0] + x + 5.0, p[1] + y + 5.0]);
        let mut list = w.menu(game, &all).unwrap();
        if i >= crate::dropdown::SHOWN {
            list.pictures(&mut crate::dropdown::tests::Fake);
            crate::dropdown::tests::scroll_to(i);
            list = w.menu(game, &all).unwrap();
        }
        let row = (i - list.first) as f32;
        press(w, game, [list.at[0] + 5.0, list.at[1] + 17.0 * row + 5.0]);
        assert_eq!(w.menu, None);
    }

    /// Where the first ship of the list with this mission is drawn.
    fn line_of(w: &Window, game: Game<'_>, mission: u32) -> Option<([f32; 2], ShipId)> {
        let mut y = 193.0;
        for line in &w.drawn.list {
            if let Line::Ship(id) = *line {
                if design(game, id).unwrap().mission == mission {
                    return Some(([560.0, y + 5.0], id));
                }
            }
            y += line.layout().1;
        }
        None
    }

    #[test]
    fn it_opens_empty_and_cancel_changes_nothing() {
        let Some((state, home)) = game() else { return };
        let strings = Strings::default();
        let game = at(&state, &strings, &[]);
        let mut w = Window::open(game, home, None, (0, 0));
        let c = w.content(game);
        assert_eq!(c.view.texts["CreateTF/dropDown@60,31"], "Detachment");
        assert_eq!(c.view.texts["CreateTF/dropDown@60,59"], "Long Range Attack");
        assert_eq!(c.view.texts["ReservsR/dropDown@7,30"], "All Reserves");
        assert_eq!(c.view.texts[TOTAL], "0");
        assert!(w.name.text.ends_with("  Long Det"), "{}", w.name.text);
        assert_eq!(c.view.texts["TFRules0"], "Rule 1: ");
        let min = "minimum ships: 1, maximum ships 1";
        assert_eq!(c.view.texts["TFRules0#2"], min);
        assert_eq!(c.view.texts["TFRules1#2"], "minimum mission ships: 1");
        assert_eq!(c.view.texts["TFRules2"], "");
        assert_eq!(c.view.red, ["TFRules0#2", "TFRules1#2"]);
        for b in [ACCEPT, CLEAR, ADD, REMOVE] {
            assert_eq!(c.view.buttons.get(b), Some(&3), "{b}");
        }
        assert_eq!(c.view.pictures[FORMATION], "pic_HumCircle");
        // Every free ship is listed under its hull.
        let ships = w.drawn.list.iter().filter(|l| matches!(l, Line::Ship(_)));
        assert_eq!(ships.count(), w.pool.len());
        assert!(matches!(w.drawn.list[0], Line::Hull(_)));
        assert_eq!(w.pieces(game, &areas())[0].layout, "availEnt");
        // A greyed button does nothing, nor does a list's greyed line.
        assert_eq!(press(&mut w, game, middle(ACCEPT)), Answer::Stay);
        let before = w.clone();
        pick(&mut w, game, Menu::Mission, 5);
        assert_eq!(w, before);
        assert_eq!(press(&mut w, game, middle(CANCEL)), Answer::Close);
    }

    #[test]
    fn a_ship_added_by_hand_makes_the_task_force() {
        let Some((mut state, home)) = game() else {
            return;
        };
        let strings = Strings::default();
        let order = {
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, None, (0, 0));
            pick(&mut w, game, Menu::Mission, 4);
            assert!(w.name.text.ends_with("  Recon Det"), "{}", w.name.text);
            assert_eq!(w.remembered(), Some((0, 4)));
            // A click on a ship shows its figures and lights ADD.
            let (p, id) = line_of(&w, game, 6).unwrap();
            press(&mut w, game, p);
            let c = w.content(game);
            assert_eq!(
                c.view.texts["ShipNmeR/EUINRect@43,0"],
                design(game, id).unwrap().name
            );
            assert_eq!(c.view.texts["ShpMssnR/EUINRect@43,0"], "Reconnaissance");
            assert!(c.view.models.contains_key(MODEL));
            assert_eq!(c.view.buttons.get(ADD), None);
            assert_eq!(c.view.buttons.get(REMOVE), Some(&3));
            press(&mut w, game, middle(ADD));
            assert_eq!(w.drawn.total, 1);
            assert!(!w.pool.contains(&id));
            let c = w.content(game);
            assert!(c.view.red.is_empty(), "{:?}", w.drawn.rules);
            assert_eq!(c.view.buttons.get(ACCEPT), None);
            // Out again with REMOVE and back in with a double click.
            let ring = (0..3).find(|&k| !w.slots[k][0].is_empty()).unwrap();
            press(&mut w, game, middle(RINGS[ring]));
            assert_eq!(w.lit_slot, Some(id));
            press(&mut w, game, middle(REMOVE));
            assert_eq!((w.drawn.total, w.pool.last()), (0, Some(&id)));
            let (p, id) = line_of(&w, game, 6).unwrap();
            press(&mut w, game, p);
            w.click(game, &areas(), p, true, false, Held::default());
            assert_eq!(w.drawn.total, 1);
            // The name is typed; Enter accepts.
            press(&mut w, game, middle(NAME));
            w.key(game, &Key::Text("!".into()), Held::default());
            assert!(w.typing());
            let answer = w.key(game, &Key::Enter, Held::default());
            let Answer::Order(order) = answer else {
                panic!("{answer:?}")
            };
            let Command::FormChosenTaskForce { rings, name, .. } = &order else {
                panic!("{order:?}")
            };
            let all = [&rings.core[..], &rings.escorts, &rings.pickets].concat();
            assert_eq!(all, [id]);
            assert!(name.ends_with("Recon Det!"));
            // The next one does not offer the ship again.
            let queued = [order.clone()];
            let game = at(&state, &strings, &queued);
            let next = Window::open(game, home, None, (0, 4));
            assert!(!next.pool.contains(&id));
            // It takes a place the disbanded ones left empty.
            assert_eq!(next.number, w.number);
            order
        };
        send(&mut state, vec![order]);
        let made = state.fleets.task_forces.iter();
        let made: Vec<_> = made.filter(|t| t.name.ends_with("Recon Det!")).collect();
        assert_eq!(made.len(), 1);
        assert!(made[0].active() && made[0].owner == ME && made[0].rings.len() == 1);
    }

    #[test]
    fn auto_build_fills_the_rings_or_leaves_a_stale_screen() {
        let Some((state, home)) = game() else { return };
        let strings = Strings::default();
        let game = at(&state, &strings, &[]);
        let mut w = Window::open(game, home, None, (0, 4));
        press(&mut w, game, middle(AUTO_BUILD));
        assert_eq!((w.drawn.total, w.drawn.accept), (1, true));
        // An armada has too few ships: the rings empty but the screen still
        // shows the ship, until something redraws it.
        pick(&mut w, game, Menu::Size, 5);
        assert!(!w.drawn.accept);
        press(&mut w, game, middle(AUTO_BUILD));
        assert_eq!(w.slots, Slots::default());
        assert_eq!(w.drawn.total, 1);
        assert_ne!(w.drawn.rings, w.slots);
        press(&mut w, game, middle(CLEAR));
        assert_eq!((w.drawn.total, &w.drawn.rings), (0, &w.slots));
        // CLEAR shows the rules as they were last: why AUTO-BUILD failed, or
        // after one that worked, all kept, though ACCEPT is greyed.
        assert_eq!(w.drawn.rules.len(), 1);
        pick(&mut w, game, Menu::Size, 0);
        press(&mut w, game, middle(AUTO_BUILD));
        press(&mut w, game, middle(CLEAR));
        assert!(w.drawn.rules.iter().all(|r| r.1) && !w.drawn.accept);
        assert_eq!(press(&mut w, game, middle(CLEAR)), Answer::Stay);
    }

    #[test]
    fn the_reserves_menu_and_stealth_box_thin_the_list() {
        let Some((mut state, home)) = game() else {
            return;
        };
        let strings = Strings::default();
        let first = {
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, None, (0, 0));
            pick(&mut w, game, Menu::Reserves, 7);
            let recon = |l: &Line| match *l {
                Line::Ship(id) | Line::Hull(id) => design(game, id).unwrap().mission == 6,
            };
            assert!(!w.drawn.list.is_empty() && w.drawn.list.iter().all(recon));
            press(&mut w, game, middle("stealth"));
            assert!(w.content(game).view.checks[STEALTH]);
            w.pool[0]
        };
        // A waiting ship is only in the delay box, with its turns, and
        // cannot be added.
        state.fleets.ships[first.0 as usize].regroup = 3;
        let game = at(&state, &strings, &[]);
        let mut w = Window::open(game, home, None, (0, 0));
        assert!(!w.drawn.list.contains(&Line::Ship(first)));
        pick(&mut w, game, Menu::Reserves, 11);
        assert_eq!(w.drawn.list, [Line::Hull(first), Line::Ship(first)]);
        assert!(ship_words(game, first).contains(" (3)"));
        w.click(
            game,
            &areas(),
            [560.0, 247.0],
            false,
            false,
            Held::default(),
        );
        press(&mut w, game, middle(ADD));
        assert_eq!(w.error.as_deref(), Some("Ship is in delay box"));
        press(&mut w, game, middle(CANCEL));
        assert!(w.error.is_some());
        press(&mut w, game, [450.0, 360.0]);
        assert_eq!((w.error, w.drawn.total), (None, 0));
    }

    #[test]
    fn an_army_goes_aboard_a_transport() {
        let Some((mut state, home)) = game() else {
            return;
        };
        let strings = Strings::default();
        let army = Army {
            units: vec![0, 1, 2],
            level: 0,
            name: "1 Infantry Division".into(),
        };
        // No ship carries troops yet.
        let w = Window::open(at(&state, &strings, &[]), home, Some(army.clone()), (0, 0));
        assert_eq!(w.drawn.rules.len(), 1);
        assert!(!w.drawn.accept);
        for d in state.empires[1].designs.iter_mut() {
            d.troop_capacity = 2;
            d.mission = fleet::TRANSPORT_SHIP;
        }
        let order = {
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, Some(army.clone()), (0, 0));
            assert_eq!((w.mission, w.remembered()), (5, None));
            assert!(w.drawn.accept, "{:?}", w.drawn.rules);
            let first = &w.drawn.rules[0].0;
            assert_eq!(first, "transport capacity needed: 3");
            let c = w.content(game);
            assert_eq!(c.view.texts["CreateTF/dropDown@60,59"], "Transport");
            assert_eq!(c.view.pictures["armyHold/army"], "HumTrp_SM");
            // Another mission changes the words alone.
            pick(&mut w, game, Menu::Mission, 0);
            assert_eq!((w.mission, w.mission_words), (5, 0));
            let answer = press(&mut w, game, middle(ACCEPT));
            let Answer::Order(order) = answer else {
                panic!("{answer:?}")
            };
            order
        };
        send(&mut state, vec![order]);
        let carrying = state.fleets.task_forces.iter();
        let carrying = carrying.filter(|t| t.owner == ME && t.active() && t.mission == 5);
        assert_eq!(carrying.count(), 1);
        assert_eq!(state.empires[1].troop_pool.iter().flatten().count(), 1);
    }

    #[test]
    fn shift_lights_more_lines() {
        let Some((state, home)) = game() else { return };
        let strings = Strings::default();
        let game = at(&state, &strings, &[]);
        let mut w = Window::open(game, home, None, (0, 0));
        let ships = w.drawn.list.iter().filter_map(|l| match l {
            Line::Ship(s) => Some(*s),
            Line::Hull(_) => None,
        });
        let ships: Vec<ShipId> = ships.collect();
        let shift = Held { shift: true };
        w.light(ships[0], Held::default());
        w.light(ships[2], shift);
        assert_eq!(w.lit, ships[..3]);
        // Any other click, with Ctrl held too, lights its line alone.
        w.light(ships[1], Held::default());
        assert_eq!(w.lit, [ships[1]]);
    }

    #[test]
    fn a_ship_is_dragged_between_the_rings_and_out() {
        let Some((mut state, home)) = game() else {
            return;
        };
        // Attack ships, which may be in more than one ring.
        for d in state.empires[1].designs.iter_mut() {
            d.mission = 1;
        }
        let strings = Strings::default();
        let game = at(&state, &strings, &[]);
        let mut w = Window::open(game, home, None, (0, 0));
        let rules = task_rules(game).unwrap();
        let rings: Vec<usize> = (0..3).filter(|&k| allowed(rules, 1, k)).collect();
        let [from, to] = rings[..2] else { panic!() };
        let ships: Vec<ShipId> = w.pool.iter().copied().take(2).collect();
        let all = areas();
        let slot = |ring: usize, i: usize| {
            let a = all.iter().find(|a| a.name == RINGS[ring]).unwrap();
            let [x, y] = slot_place(a.at, i);
            [x + 9.0, y + 9.0]
        };
        let drag = |w: &mut Window, a: [f32; 2], b: [f32; 2]| {
            w.press(&all, a);
            assert_eq!(w.lit_slot, None, "held, it is not picked");
            assert!(!w.drag_to([a[0] + 1.0, a[1] + 1.0]));
            assert!(w.drag_to(b));
            assert!(w.drop_at(game, &all, b));
            assert_eq!(w.lit_slot, None, "nor after a drag");
        };
        w.add(game, ships[0]);
        w.draw_rings();
        // Off the rings and the list nothing happens.
        drag(&mut w, slot(from, 0), [400.0, 40.0]);
        assert_eq!(w.slots[from][0], [ships[0]]);
        // To the first empty slot, wherever it is let go.
        drag(&mut w, slot(from, 0), slot(to, 5));
        assert_eq!(w.slots[to][0], [ships[0]]);
        // With one of its design there, to the slot of its own number.
        let other = design(game, ships[1]).unwrap().clone();
        let same = design(game, ships[0]).unwrap().clone();
        w.slots[from][3].push(ships[1]);
        w.pool.retain(|&s| s != ships[1]);
        w.draw_rings();
        drag(&mut w, slot(from, 3), slot(to, 0));
        let into = if other == same { 3 } else { 1 };
        assert_eq!(w.slots[to][into], [ships[1]]);
        // Out onto the list.
        drag(&mut w, slot(to, 0), [560.0, 300.0]);
        assert!(w.slots[to][0].is_empty() && w.pool.contains(&ships[0]));
        // A click alone drags nothing, and picks it.
        let p = slot(to, into);
        w.press(&all, p);
        assert!(!w.drag_to(p) && !w.drop_at(game, &all, p));
        w.click(game, &all, p, false, false, Held::default());
        assert_eq!(w.lit_slot, Some(ships[1]));
        // Dropped on nothing, no ship is picked, but REMOVE works still.
        w.press(&all, p);
        assert!(w.drag_to([400.0, 40.0]) && w.drop_at(game, &all, [400.0, 40.0]));
        assert_eq!((w.lit_slot, w.remove_on), (None, true));
        assert_eq!(w.slots[to][into], [ships[1]]);
    }

    /// A made-up game, for the faults put right in 1.3. Ship missions: 0
    /// fighter (core or escort), 7 carrier of troops (core), the others
    /// lookout (picket). Mission 0 wants a fighter, 5 (Transport) a carrier, the others
    /// a lookout. Designs 0 and 1 are fighters, 2 the carrier of 2 units.
    fn made_up(edition: moo3_sim::Edition, designs: &[u16]) -> (GameState, usize) {
        use moo3_core::Fixed;
        use moo3_data::rules::fleet::{ShipMission, TaskForceMission, TaskForceSize};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let g = rules.game_rules().unwrap();
        let config = moo3_sim::GalaxyConfig {
            edition,
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(moo3_sim::RaceRules::new(&g, 1)),
            ..Default::default()
        };
        let setup = moo3_sim::EmpireSetup {
            name: "E".into(),
            controller: moo3_sim::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let mut state = GameState::with_empires(5, &config, &[setup]);
        let ring = |core, escort, picket| ShipMission {
            name: String::new(),
            core,
            escort,
            picket,
            mandatory: String::new(),
            recommended: String::new(),
            maximize: String::new(),
            defense: 0,
            speed: 100,
        };
        let size = |min, max| TaskForceSize {
            name: String::new(),
            min,
            max,
            pickets: 0,
            escorts: 0,
            mission: 1,
        };
        let mission = |k: usize| TaskForceMission {
            name: String::new(),
            escort_rules: false,
            ships: match k {
                0 => vec![1, 0, 0, 0, 0, 0, 0, 0],
                5 => vec![0, 0, 0, 0, 0, 0, 0, 1],
                _ => vec![0, 1, 0, 0, 0, 0, 0, 0],
            },
        };
        state.fleet_rules = Some(std::sync::Arc::new(moo3_sim::FleetRules {
            task_forces: TaskForceRules {
                sizes: vec![size(1, 2), size(3, 50)],
                missions: (0..8).map(mission).collect(),
                ships: (0..8)
                    .map(|k| match k {
                        0 => ring(1, 1, 0),
                        fleet::TRANSPORT_SHIP => ring(1, 0, 0),
                        _ => ring(0, 0, 1),
                    })
                    .collect(),
            },
            ..Default::default()
        }));
        let design = |name: &str, mission, troop_capacity| Design {
            data: None,
            name: name.into(),
            kind: HullKind::Star,
            mission,
            warp_speed: Fixed::ONE,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity,
            hull_size: 1,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let e = &mut state.empires[1];
        e.designs = vec![
            design("Fighter", 0, 0),
            design("Raider", 0, 0),
            design("Carrier", fleet::TRANSPORT_SHIP, 2),
        ];
        e.troop_pool = vec![Some(Trooper::default()); 4];
        let home = e.home.unwrap();
        let ships = designs.iter().enumerate().map(|(i, &design)| Ship {
            id: ShipId(i as u32),
            owner: ME,
            design,
            star: home,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        state.fleets.ships = ships.collect::<Vec<_>>().into();
        state.fleets.task_forces = Vec::new().into();
        (state, home.0 as usize)
    }

    use moo3_sim::Edition::{Original, V1_3};

    fn three_units() -> Army {
        Army {
            units: vec![0, 1, 2],
            level: 0,
            name: "1 Infantry Division".into(),
        }
    }

    /// The screen shows what is in the rings and the rules for it.
    fn fits(w: &Window, game: Game<'_>) {
        assert_eq!(w.drawn.rings, w.slots);
        let inside: usize = w.slots.iter().flatten().map(Vec::len).sum();
        assert_eq!(w.drawn.total, inside);
        let listed = w.drawn.list.iter();
        let listed = listed.filter(|l| matches!(l, Line::Ship(_))).count();
        assert_eq!(listed, w.pool.len());
        let mut now = w.clone();
        assert_eq!(now.work_out_rules(game), w.drawn.accept);
        assert_eq!(now.rules, w.drawn.rules);
    }

    #[test]
    fn in_1_3_a_failed_auto_build_shows_empty_rings_and_why() {
        let strings = Strings::default();
        for edition in [Original, V1_3] {
            let (state, home) = made_up(edition, &[0, 1]);
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, None, (0, 0));
            press(&mut w, game, middle(AUTO_BUILD));
            assert!(w.drawn.accept && w.drawn.total > 0);
            press(&mut w, game, middle(RINGS[0]));
            assert_eq!(w.content(game).view.buttons.get(REMOVE), None);
            // No lookout for this mission.
            pick(&mut w, game, Menu::Mission, 4);
            press(&mut w, game, middle(AUTO_BUILD));
            assert_eq!(w.slots, Slots::default());
            let why = "insufficient mission ships to build taskforce";
            if edition == Original {
                assert!(w.drawn.total > 0 && w.drawn.rings != w.slots);
                assert!(w.drawn.rules.iter().all(|r| r.0 != why));
                continue;
            }
            assert_eq!((w.drawn.total, w.drawn.accept), (0, false));
            assert_eq!(w.drawn.rings, w.slots);
            assert_eq!(w.drawn.rules, [(why.to_owned(), false)]);
            assert_eq!(w.drawn.list.len(), 3);
            for b in [ACCEPT, CLEAR, REMOVE] {
                assert_eq!(w.content(game).view.buttons.get(b), Some(&3), "{b}");
            }
            // The next change shows the rules again.
            pick(&mut w, game, Menu::Mission, 0);
            fits(&w, game);
        }
    }

    #[test]
    fn in_1_3_clear_works_out_the_rules_and_keeps_the_army_in_sight() {
        let strings = Strings::default();
        for edition in [Original, V1_3] {
            let (state, home) = made_up(edition, &[2, 2, 2]);
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, Some(three_units()), (0, 0));
            assert!(w.drawn.accept, "{:?}", w.drawn.rules);
            press(&mut w, game, middle(CLEAR));
            assert!(!w.drawn.accept && w.drawn.total == 0);
            let army = w.content(game).view.pictures.contains_key("armyHold/army");
            let kept = w.drawn.rules.iter().all(|r| r.1);
            assert_eq!((army, kept), (edition == V1_3, edition == Original));
            if edition == V1_3 {
                fits(&w, game);
            }
        }
    }

    #[test]
    fn in_1_3_the_mission_picked_for_an_army_counts() {
        let strings = Strings::default();
        for edition in [Original, V1_3] {
            let (mut state, home) = made_up(edition, &[2, 2, 0]);
            let order = {
                let game = at(&state, &strings, &[]);
                let mut w = Window::open(game, home, Some(three_units()), (0, 0));
                pick(&mut w, game, Menu::Mission, 0);
                if edition == Original {
                    assert_eq!((w.mission, w.mission_words), (5, 0));
                    assert!(w.for_army() && w.drawn.accept);
                    continue;
                }
                // The army stays behind, and a fighter is asked for.
                assert_eq!((w.mission, w.for_army()), (0, false));
                assert_eq!(w.remembered(), Some((w.size, 0)));
                assert!(w.name.text.contains("Long"), "{}", w.name.text);
                assert!(!w.drawn.accept);
                let army = |w: &Window| w.content(game).view.pictures.contains_key("armyHold/army");
                assert!(!army(&w));
                fits(&w, game);
                // Transport again takes it aboard.
                pick(&mut w, game, Menu::Mission, 5);
                assert!(w.for_army() && army(&w) && w.drawn.accept);
                fits(&w, game);
                pick(&mut w, game, Menu::Mission, 0);
                pick(&mut w, game, Menu::Size, 0);
                press(&mut w, game, middle(AUTO_BUILD));
                let answer = press(&mut w, game, middle(ACCEPT));
                let Answer::Order(order) = answer else {
                    panic!("{answer:?}")
                };
                order
            };
            // The turn takes the order.
            send(&mut state, vec![order]);
            let tf = state.fleets.task_forces.iter().find(|t| t.owner == ME);
            assert_eq!(tf.unwrap().mission, 0);
            assert_eq!(state.empires[1].troop_pool.iter().flatten().count(), 4);
        }
    }

    #[test]
    fn in_1_3_an_army_too_large_for_the_ships_empties_what_is_shown() {
        let strings = Strings::default();
        let (state, home) = made_up(V1_3, &[2, 0]);
        let game = at(&state, &strings, &[]);
        let mut w = Window::open(game, home, Some(three_units()), (0, 0));
        assert_eq!(w.drawn.rules[0].0, "insufficient transports available");
        pick(&mut w, game, Menu::Mission, 0);
        pick(&mut w, game, Menu::Size, 0);
        press(&mut w, game, middle(AUTO_BUILD));
        assert!(w.drawn.accept);
        pick(&mut w, game, Menu::Mission, 5);
        assert_eq!(w.drawn.rules[0].0, "insufficient transports available");
        assert_eq!(w.drawn.total, 0);
        fits(&w, game);
    }

    #[test]
    fn in_1_3_a_ship_goes_to_the_slot_it_is_dropped_on() {
        let strings = Strings::default();
        let all = areas();
        let slot = |ring: usize, i: usize| {
            let a = all.iter().find(|a| a.name == RINGS[ring]).unwrap();
            let [x, y] = slot_place(a.at, i);
            [x + 9.0, y + 9.0]
        };
        let drag = |w: &mut Window, game: Game<'_>, a: [f32; 2], b: [f32; 2]| {
            w.press(&all, a);
            assert!(w.drag_to(b) && w.drop_at(game, &all, b));
        };
        for edition in [Original, V1_3] {
            let (state, home) = made_up(edition, &[0, 0, 1, 0]);
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, None, (0, 0));
            let id = |n: u32| ShipId(n);
            // Core: fighter 0, raider 2, fighter 1 in slot 3. Escort: fighter
            // 3 in slot 4.
            for (ring, at, n) in [(0, 0, 0), (0, 1, 2), (0, 3, 1), (1, 4, 3)] {
                w.slots[ring][at].push(id(n));
                w.pool.retain(|&p| p != id(n));
            }
            w.draw_list(game);
            w.draw_rings();
            w.draw_rules(game);
            // Onto its own design: bug 114 puts it in slot 3.
            drag(&mut w, game, slot(0, 3), slot(1, 4));
            if edition == Original {
                assert_eq!(w.slots[1][3], [id(1)]);
                continue;
            }
            assert_eq!(w.slots[1][4], [id(3), id(1)]);
            fits(&w, game);
            // Onto an empty slot, in another ring and in its own.
            drag(&mut w, game, slot(0, 1), slot(1, 7));
            assert_eq!(w.slots[1][7], [id(2)]);
            drag(&mut w, game, slot(1, 7), slot(1, 9));
            assert!(w.slots[1][7].is_empty() && w.slots[1][9] == [id(2)]);
            // Onto another design: to its own, or in its own ring nowhere.
            drag(&mut w, game, slot(0, 0), slot(1, 9));
            assert_eq!(w.slots[1][4], [id(3), id(1), id(0)]);
            drag(&mut w, game, slot(1, 9), slot(1, 4));
            assert_eq!(w.slots[1][9], [id(2)]);
            fits(&w, game);
            // A picket it may not be.
            drag(&mut w, game, slot(1, 9), slot(2, 0));
            assert_eq!(w.slots[1][9], [id(2)]);
            // Out to the list, with new rules: two ships keep them.
            drag(&mut w, game, slot(1, 9), [560.0, 300.0]);
            assert!(!w.drawn.accept);
            drag(&mut w, game, slot(1, 4), [560.0, 300.0]);
            fits(&w, game);
        }
    }

    #[test]
    fn in_1_3_ships_of_one_speed_keep_their_order() {
        let strings = Strings::default();
        for edition in [Original, V1_3] {
            let designs: Vec<u16> = (0..40).map(|i| i % 2).collect();
            let (state, home) = made_up(edition, &designs);
            let game = at(&state, &strings, &[]);
            let mut w = Window::open(game, home, None, (0, 0));
            let first = w.drawn.list.clone();
            let in_order = |w: &Window| w.pool.windows(2).all(|p| p[0].0 < p[1].0);
            assert_eq!(in_order(&w), edition == V1_3);
            press(&mut w, game, middle(AUTO_BUILD));
            press(&mut w, game, middle(CLEAR));
            assert!(edition == Original || w.drawn.list == first);
            // One taken out again goes back to where it was.
            press(&mut w, game, [560.0, 193.0 + HEADING.1 + 5.0]);
            press(&mut w, game, middle(ADD));
            assert_eq!(w.drawn.total, 1);
            press(&mut w, game, middle(RINGS[0]));
            press(&mut w, game, middle(REMOVE));
            assert_eq!(w.drawn.list == first, edition == V1_3);
        }
    }

    #[test]
    fn the_sort_mixes_equals_as_the_originals_does() {
        // Keyed by hundreds; the rest tells equals apart.
        let less = |a: &u32, b: &u32| a / 100 > b / 100;
        for n in [0u32, 1, 20, 21, 40, 200] {
            let mut turn = 2;
            let mut v: Vec<u32> = (0..n).map(|i| (i * 7 % 3) * 100 + i % 100).collect();
            let mut was = v.clone();
            quick_sort(&mut v, &less, &mut turn);
            assert!(v.windows(2).all(|w| w[0] / 100 >= w[1] / 100));
            assert!((-4..=4).contains(&turn));
            was.sort_unstable();
            v.sort_unstable();
            assert_eq!(v, was);
        }
        // Places worked out with the original's steps by hand (a script of
        // them gives the order cthis saw for the turn 200 save).
        let mut turn = 2;
        let mut v: Vec<u32> = (0..60).map(|i| (i * 7 % 3) * 100 + i).collect();
        quick_sort(&mut v, &less, &mut turn);
        let order = [
            259, 256, 202, 253, 250, 205, 247, 244, 208, 241, 238, 211, 235, 232, 214, 229, 226,
            217, 223, 220, 146, 119, 122, 158, 101, 125, 116, 155, 128, 152, 104, 131, 113, 149,
            134, 107, 143, 137, 110, 140, 39, 9, 42, 36, 12, 45, 0, 6, 48, 33, 30, 51, 15, 3, 54,
            27, 24, 57, 18, 21,
        ];
        assert_eq!((v, turn), (order.to_vec(), -3));
    }
}
