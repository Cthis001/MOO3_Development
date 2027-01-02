#![allow(clippy::unwrap_used, clippy::panic)]

use super::*;
use moo3_core::Fixed;
use moo3_sim::economy::AreaKind;
use moo3_sim::{CommandBuffer, Issuer};

const ME: EmpireId = EmpireId(1);

/// A new game with the install's rules, the player's home planet, and the
/// install's layouts; `None` without an install.
fn desk() -> Option<(GameState, (usize, u8), Layouts)> {
    let Some(state) = crate::orders::tests::real_game() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return None;
    };
    let install = moo3_data::Install::from_env()?.ok()?;
    let files = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
    let mut all = Layouts::new();
    for l in files.into_iter().flat_map(|(_, f)| f.layouts) {
        all.entry(l.name.to_ascii_lowercase()).or_insert(l);
    }
    let systems = state.galaxy.systems.iter().enumerate();
    let mut homes = systems.filter_map(|(s, sys)| {
        let mut own = sys.as_ref()?.planets.iter();
        Some((s, own.find(|p| p.owner == Some(ME))?.orbit))
    });
    let home = homes.next().unwrap();
    Some((state, home, all))
}

/// PLANETARY INFRASTRUCTURE's list on Voross III (KLACKON, turn 200): 2263
/// pixels of rows in a box of 276. Fourteen presses of the arrow end in
/// Region 2, as in the original: each moves the thumb five pixels and the
/// list by the same part of its way, so the rows at the box's edges are cut.
/// A notch of the wheel is four presses: about six rows, three about 18.
#[test]
fn a_long_list_goes_by_the_pixels_of_its_thumb() {
    use crate::screen::tests::{hook, rect, tag};
    use moo3_data::layout::Value;
    let mut boxed = rect(1, [2, 0, 0, 0, 0], [10.0, 20.0], [284.0, 276.0]);
    boxed.name = tag("Box");
    let layout = Layout {
        name: "Panel".into(),
        flags: 0,
        nodes: vec![
            boxed,
            rect(2, [0, 1, 0, 0, 3], [269.0, 15.0], [15.0, 246.0]),
            hook(3, 2, 0, "SCRLTHMB", Value::Tag(tag("Thumb"))),
        ],
    };
    let node = &layout.nodes[0];
    let lay = |bar: Bar| {
        let mut l = Layer::new(&layout, [0.0; 2]);
        let row = |i: usize| {
            let mut r = Row::new((&layout, node), 0.0, 31.0);
            r.act = Some(Act::Planet(i as u8));
            r
        };
        l.rows("Box", bar, (0..73).map(row).collect());
        l
    };
    let top = lay(Bar::default());
    let s = &top.scrollers[0];
    assert_eq!(s.fit.tall, 2263.0);
    // Notches of 20 of the 216 pixels the thumb goes.
    let notch = |n: isize| {
        let far = crate::scroll_bar::notch(1, 4);
        let bar = (0..n).fold(s.bar, |b, _| b.step(far, s.fit));
        bar.above(s.fit)
    };
    assert_eq!([1, 3, 6].map(notch), [184.0, 552.0, 1104.0]);
    // The fourteen presses, each found on the list as the last left it.
    let mut bar = Bar::default();
    for _ in 0..14 {
        let l = lay(bar);
        bar = l.scrollers[0].bar.press(270.0, l.scrollers[0].fit);
    }
    assert_eq!(bar.above(s.fit), 644.0);
    // Row 20 is cut by the box's top, and takes a click only inside it.
    let l = lay(bar);
    let (act, at, size) = &l.spots[0];
    assert!(matches!(act, Act::Planet(20)), "{act:?}");
    assert_eq!((at[1], size[1]), (20.0, 7.0));
    let (_, at, size) = l.spots.last().unwrap();
    assert_eq!(at[1] + size[1], 296.0, "the last is cut at the foot");
    let Extra::Row { at, .. } = &l.parts[0].what else {
        panic!("a row");
    };
    assert_eq!(at[1], 20.0 - 24.0);
}

/// Every empire's planet in the row has a ring in its colour (`0x493c50`),
/// not only the player's; the one shown, the Guardian's and nobody's have
/// none. Only the player's own take a click.
#[test]
fn the_rows_rings_are_every_empires() {
    let mut state = crate::system_screen::tests::three_planets(true);
    let layouts = Layouts::new();
    let row = |state: &GameState, shown: u8| -> Vec<(Option<EmpireId>, bool)> {
        let desk = Desk::new(state, (0, shown), &layouts);
        let spots = row_spots(&desk.game());
        spots.iter().map(|s| (s.mark, s.own)).collect()
    };
    let (mine, theirs) = (Some(ME), Some(EmpireId(2)));
    let none = (None, false);
    assert_eq!(row(&state, 1), [none, none, (theirs, false)]);
    assert_eq!(row(&state, 3), [(mine, true), none, none]);
    let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
    planets[1].owner = Some(moo3_sim::guardian::GUARDIAN);
    assert_eq!(row(&state, 1), [none, none, (theirs, false)]);
}

/// The screen, and the orders its clicks gave.
struct Desk<'a> {
    screen: PlanetScreen,
    state: &'a GameState,
    me: EmpireId,
    at: (usize, u8),
    layouts: &'a Layouts,
    names: Names,
    orders: Vec<Command>,
    shift: bool,
    starved: moo3_sim::Starved,
}

impl<'a> Desk<'a> {
    fn new(state: &'a GameState, at: (usize, u8), layouts: &'a Layouts) -> Desk<'a> {
        Desk {
            screen: PlanetScreen::open(Opener::List),
            state,
            me: ME,
            at,
            layouts,
            names: Names::default(),
            orders: Vec::new(),
            shift: false,
            starved: Vec::new(),
        }
    }

    fn game(&self) -> Game<'_> {
        Game {
            state: self.state,
            names: &self.names,
            player: Some(self.me),
            star: self.at.0,
            orbit: self.at.1,
            queued: &self.orders,
            layouts: self.layouts,
            pictures: None,
            shift: self.shift,
            starved: &self.starved,
        }
    }

    fn press_at(&mut self, at: [f32; 2], size: [f32; 2]) -> Done {
        self.press_twice(at, size, false)
    }

    /// Presses the middle of a rect, `double` as the second of two.
    fn press_twice(&mut self, at: [f32; 2], size: [f32; 2], double: bool) -> Done {
        let q = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
        let mut screen = self.screen.clone();
        let done = screen.press(&self.game(), q, false, double).unwrap();
        self.screen = screen;
        self.give(&done);
        done
    }

    /// The orders as the click leaves them.
    fn give(&mut self, done: &Done) {
        match done {
            Done::Order(c) => self.orders.push(c.clone()),
            Done::Instead(old, new) => {
                for old in old {
                    let at = self.orders.iter().rposition(|c| c == old).unwrap();
                    self.orders.remove(at);
                }
                self.orders.extend(new.iter().cloned());
            }
            _ => {}
        }
    }

    /// Presses what `from` picks and lets go over what `to` picks.
    fn drag(&mut self, from: impl Fn(Act) -> bool, to: impl Fn(Act) -> bool) -> Done {
        let layers = self.screen.layers(&self.game());
        let mut spots = layers.iter().rev().flat_map(|l| &l.spots);
        let &(_, at, size) = spots.find(|(act, ..)| to(*act)).unwrap();
        self.row(from);
        let q = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
        let mut screen = self.screen.clone();
        let done = screen.drop(&self.game(), q).unwrap();
        self.screen = screen;
        self.give(&done);
        done
    }

    /// Presses the slider of `category` on its thumb and lets go `by`
    /// pixels across.
    fn slide(&mut self, category: usize, by: f32) -> Done {
        let g = self.game();
        let layers = self.screen.layers(&g);
        let (name, ..) = ms::FUNDING.iter().find(|f| f.1 == category).unwrap();
        let bar = layers[1].area(name).unwrap();
        let p = g.planet().unwrap();
        let share = ms::spending_share(p, g.star, category, g.queued);
        // The arrows at its ends lie over the thumb.
        let along = (bar.size[0] * f32::from(share) / 1000.0).round();
        let x = bar.at[0] + along.clamp(2.0, bar.size[0] - 2.0);
        let y = bar.at[1] + 10.0;
        let mut screen = self.screen.clone();
        let done = screen.press(&g, [x, y], false, false).unwrap();
        self.screen = screen;
        self.give(&done);
        let mut screen = self.screen.clone();
        screen.drag(&self.game(), [x + by, y]);
        let done = screen.drop(&self.game(), [x + by, y]).unwrap();
        self.screen = screen;
        self.give(&done);
        done
    }

    /// Presses the top rect called `name`.
    fn press(&mut self, name: &str) -> Done {
        let layers = self.screen.layers(&self.game());
        let mut all = layers.iter().rev().flat_map(Layer::areas);
        let found = all.find(|a| a.name == name);
        let a = found.unwrap_or_else(|| panic!("no {name}"));
        self.press_at(a.at, a.size)
    }

    fn acts(&self) -> Vec<Act> {
        let layers = self.screen.layers(&self.game());
        let spots = layers.iter().flat_map(|l| &l.spots);
        spots.map(|(act, ..)| *act).collect()
    }

    /// Presses the first row whose act `of` picks.
    fn row(&mut self, of: impl Fn(Act) -> bool) -> Done {
        let layers = self.screen.layers(&self.game());
        let mut spots = layers.iter().rev().flat_map(|l| &l.spots);
        let &(_, at, size) = spots.find(|(act, ..)| of(*act)).unwrap();
        self.press_at(at, size)
    }

    fn press_group_arrow(&mut self) {
        self.row(|a| matches!(a, Act::Branch(_)));
    }

    /// A double click on the build queue's entry `k`: what its two
    /// presses do.
    fn double(&mut self, k: u8) -> [Done; 2] {
        let layers = self.screen.layers(&self.game());
        let mut spots = layers.iter().rev().flat_map(|l| &l.spots);
        let &(_, at, size) = spots.find(|(act, ..)| *act == Act::Entry(k)).unwrap();
        [false, true].map(|second| self.press_twice(at, size, second))
    }

    /// The names in the open build queue.
    fn entries(&self) -> [String; 3] {
        let view = self.view(2);
        ms::BUILD_ENTRIES.map(|e| view.texts[e].clone())
    }

    fn view(&self, layer: usize) -> View {
        let layers = self.screen.layers(&self.game());
        layers[layer].view.clone()
    }
}

/// Plays the turn with the orders: none is turned down.
fn play(state: &GameState, commands: Vec<Command>) -> GameState {
    let mut state = state.clone();
    let r = state.advance(&[CommandBuffer {
        issuer: Issuer::Empire(ME),
        turn: state.turn,
        commands,
    }]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    state
}

#[test]
fn a_name_needs_a_letter_and_starts_with_a_capital() {
    assert_eq!(proper_name("  new terra "), Some("New terra".into()));
    assert_eq!(proper_name("7 élan"), Some("7 Élan".into()));
    assert_eq!(proper_name(" 42 "), None);
    assert_eq!(proper_name(""), None);
}

#[test]
fn every_panel_opens_and_closes() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    for (heading, panel) in OPENERS {
        assert_eq!(d.press(heading), Done::Stay);
        assert_eq!(d.screen.panel, Some(panel));
        let layers = d.screen.layers(&d.game());
        assert!(layers.len() > 1, "{panel:?} has its layouts");
        // Its own heading closes it again.
        let mut areas = layers[1..].iter().flat_map(Layer::areas);
        let shut = areas.find(|a| CLOSERS.contains(&a.name.as_str())).unwrap();
        d.press_at(shut.at, shut.size);
        assert_eq!(d.screen.panel, None, "{panel:?} closes");
    }
    d.press("PStrBtnR");
    assert_eq!(d.screen.panel, Some(Panel::Structures));
    d.press("ClseBtnR");
    assert_eq!(d.screen.panel, None);
}

/// The larger panels unfold and slide: the headings and tabs do nothing
/// meanwhile, a panel shuts before the next opens, and a build list before
/// the panel under it.
#[test]
fn the_panels_slide_one_after_another() {
    use crate::screen::{HEADING_CLOSES, HEADING_OPENS, PANEL_CLOSES, PANEL_OPENS};
    use std::time::{Duration, Instant};
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    let start = Instant::now();
    let on = |ms: u64| start + Duration::from_millis(ms);
    let ground = |d: &Desk| {
        let layers = d.screen.layers(&d.game());
        let mut slabs = layers.iter().rev().filter(|l| l.areas().is_empty());
        slabs.find_map(|l| l.under)
    };
    let queue = economics::list_strut(0).1;
    d.press("ToPF2Btn");
    assert_eq!(d.screen.step(on(0), 10.0), [HEADING_OPENS]);
    assert!(d.screen.moving());
    assert_eq!(
        ground(&d),
        Some(("c4iii_wb_1pb", [4.0, 380.0], [374.0, 173.0]))
    );
    // Another heading waits its turn: this press is lost.
    d.press("ToPlEnv2");
    assert_eq!(d.screen.panel, Some(Panel::Economics));
    d.screen.step(on(100), 10.0);
    assert!(d.screen.moving(), "as high as it gets, and empty");
    d.screen.step(on(110), 10.0);
    assert!(!d.screen.moving(), "ECONOMICS opens in one part");
    // Its build list, out of its tab.
    d.press(queue);
    d.screen.step(on(200), 10.0);
    let (_, slit, size) = ground(&d).unwrap();
    assert_eq!((slit[0], size), (385.0, [2.0, 50.0]));
    d.press(queue);
    assert_eq!(d.screen.queue, Some(0), "the tab does nothing");
    assert!(d.screen.step(on(400), 10.0).is_empty());
    assert_eq!(d.screen.step(on(410), 10.0), [PANEL_OPENS]);
    assert!(!d.screen.moving());
    // The heading shuts the list first, then the panel.
    d.press("ToPF1Btn");
    d.screen.step(on(500), 10.0);
    assert_eq!(d.screen.held(), Some(Panel::Economics));
    assert!(d.screen.lists.moving() && !d.screen.panels.moving());
    let sounds = d.screen.step(on(700), 10.0);
    assert_eq!(sounds, [HEADING_CLOSES, PANEL_CLOSES]);
    assert!(!d.screen.lists.moving() && d.screen.panels.moving());
    d.screen.step(on(800), 10.0);
    assert!(!d.screen.moving() && d.screen.held().is_none());
    // MILITARY INFO spreads once it is as high as it gets.
    d.press("ToMlInf2");
    d.screen.step(on(900), 10.0);
    d.screen.step(on(1050), 10.0);
    let (tile, at, size) = ground(&d).unwrap();
    assert_eq!((tile, at[1], size[1]), ("c1vii_wb_2pb", 54.0, 454.0));
    assert!((size[0] - 390.0).abs() < 0.1, "{size:?}");
    d.screen.step(on(1100), 10.0);
    d.screen.step(on(1110), 10.0);
    assert!(!d.screen.moving());
    // With the animations off all is gone and there at once.
    let off = crate::slide::speed(0);
    d.screen.show(None, false);
    d.screen.step(on(1200), off);
    assert!(!d.screen.moving() && d.screen.held().is_none());
    d.press("PStrBtnR");
    assert_eq!(d.screen.step(on(1300), off), [PANEL_OPENS]);
    assert!(!d.screen.moving() && d.screen.held() == Some(Panel::Structures));
}

/// Original bug 200: the name is marked in 1.3 alone.
#[test]
fn rename_opens_with_the_name_marked_in_1_3() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    for edition in moo3_sim::Edition::ALL {
        state.edition = edition;
        let mut d = Desk::new(&state, at, &layouts);
        d.press("RnmePltR");
        let field = d.screen.rename.as_ref().unwrap();
        assert_eq!(field.marked().is_some(), !edition.is_original());
    }
}

#[test]
fn rename_gives_the_order() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    d.press("RnmePltR");
    assert!(d.screen.typing());
    d.screen.rename = Some(TextField::with("123", 20));
    assert_eq!(d.press("AccNameR"), Done::Stay);
    assert!(d.screen.typing(), "a name with no letter is refused");
    d.screen.rename = Some(TextField::with("terra", 20));
    d.press("AccNameR");
    assert!(!d.screen.typing());
    let after = play(&state, d.orders);
    let p = ms::planet_at(&after, at.0, at.1).unwrap();
    assert_eq!(p.name, "Terra");
}

#[test]
fn the_infrastructure_panel_zones_changes_and_removes_areas() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    d.press("PStrBtnR");
    let grey = |d: &Desk, name: &str| d.view(2).buttons.get(name) == Some(&3);
    assert!(grey(&d, ms::ADD_TO_REGION) && grey(&d, ms::REMOVE_STRUCTURE));
    assert_eq!(d.press(ms::ADD_TO_REGION), Done::Stay);
    // A built area: another kind replaces it, REMOVE marks it.
    let area = |a: Act| matches!(a, Act::Structure(structures::Line::Area(_, 0 | 1)));
    d.row(area);
    assert!(!grey(&d, ms::ADD_TO_REGION) && !grey(&d, ms::REMOVE_STRUCTURE));
    assert!(!d.view(2).texts["ItmNameR"].is_empty());
    let p = ms::planet_at(&state, at.0, at.1).unwrap();
    let Some(structures::Line::Area(r, s)) = d.screen.line else {
        panic!("an area is picked");
    };
    let now = p.body.regions[usize::from(r)].areas.0[usize::from(s)].unwrap();
    d.screen.offer = usize::from(now.code() == 1);
    assert!(matches!(
        d.press(ms::ADD_TO_REGION),
        Done::Order(Command::ReplaceArea { .. })
    ));
    d.orders.clear();
    assert!(matches!(
        d.press(ms::REMOVE_STRUCTURE),
        Done::Order(Command::MarkArea { on: true, .. })
    ));
    assert!(matches!(
        d.press(ms::REMOVE_STRUCTURE),
        Done::Order(Command::MarkArea { on: false, .. })
    ));
    // A building is marked, and let stand, the same way.
    d.orders.clear();
    d.row(|a| matches!(a, Act::Structure(structures::Line::Building(..))));
    assert!(grey(&d, ms::ADD_TO_REGION) && !grey(&d, ms::REMOVE_STRUCTURE));
    for wanted in [true, false, true] {
        let done = d.press(ms::REMOVE_STRUCTURE);
        assert!(matches!(done, Done::Order(Command::MarkBuilding { on, .. }) if on == wanted));
    }
    let count = |s: &GameState| {
        let p = ms::planet_at(s, at.0, at.1).unwrap();
        let regions = p.body.regions.iter();
        let there = regions.map(|r| {
            let areas = r.area_buildings.iter().map(Vec::len).sum::<usize>();
            r.buildings.len() + areas
        });
        p.buildings.len() + there.sum::<usize>()
    };
    assert_eq!(count(&play(&state, d.orders.clone())), count(&state) - 1);
    // A region with room takes an area, which shows at once and can be
    // taken back.
    d.orders.clear();
    let regions = p.body.regions.iter();
    let free = regions
        .enumerate()
        .find(|(_, r)| r.areas.0[..2].iter().any(Option::is_none))
        .map(|(i, _)| i as u8);
    if let Some(r) = free {
        let line = structures::Line::Region(r);
        d.screen
            .pick_line(&Desk::new(&state, at, &layouts).game(), line);
        assert!(d.view(2).texts.contains_key(TEXT_LIST));
        assert!(matches!(
            d.press(ms::ADD_TO_REGION),
            Done::Order(Command::SetZone { action: 0, .. })
        ));
        play(&state, d.orders.clone());
        let zoned = d.game().queued.len();
        let Command::SetZone { place, .. } = d.orders[zoned - 1] else {
            panic!("a zone");
        };
        let line = structures::Line::Request(place, r);
        d.screen
            .pick_line(&Desk::new(&state, at, &layouts).game(), line);
        assert!(matches!(
            d.press(ms::REMOVE_STRUCTURE),
            Done::Order(Command::SetZone {
                action: 1,
                value: 0,
                ..
            })
        ));
        assert_eq!(d.screen.line, Some(structures::Line::Region(r)));
        play(&state, d.orders);
    }
}

/// QA at Tarsin III: a special that has lost its name, as an event's does
/// when it is found, has no line, and the next keeps its own words.
#[test]
fn a_special_without_a_name_has_no_line() {
    use moo3_sim::specials::{name_tag, Class, Extra, Special};
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let special = |class, name| Special {
        class,
        name: name_tag(name),
        description: name_tag(""),
        guard: 0,
        durable: 50,
        outreach: 0,
        effect: Vec::new(),
        discover: Vec::new(),
        flags: [1, 0],
        extra: Extra::None,
    };
    let (lost, named) = (special(Class::Event, ""), special(Class::Generic, "spVolc"));
    let p = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let p = p.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.specials = vec![lost.clone(), named.clone()];
    p.body.regions[0].specials = vec![lost, named];
    p.body.regions[1].specials.clear();
    let mut d = Desk::new(&state, at, &layouts);
    d.press("PStrBtnR");
    let layers = d.screen.layers(&d.game());
    let spots = layers.iter().flat_map(|l| &l.spots);
    let found: Vec<_> = spots
        .filter_map(|(act, ..)| match act {
            Act::Structure(structures::Line::Special(r, k)) => Some((*r, *k)),
            _ => None,
        })
        .collect();
    assert_eq!(found, [(None, 1), (Some(0), 1)]);
}

/// What the words and the button under REGIONS AND STRUCTURES say and
/// whether the two buttons work, for each kind of line (`0x57f570`,
/// `0x5802b0`). A structure, a special or a queued item leaves the words as
/// the line before had them and only greys the button.
#[test]
fn a_structure_leaves_the_infrastructure_panels_foot_as_it_was() {
    use structures::Line;
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let p = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let p = p.iter_mut().find(|p| p.orbit == at.1).unwrap();
    let tag = moo3_sim::modifiers::Tag::new("MissBase");
    p.buildings = vec![tag];
    let full = &mut p.body.regions[0];
    full.areas.0 = [Some(AreaKind::Mine), Some(AreaKind::Research), None];
    full.area_buildings = [vec![tag], vec![tag], vec![]];
    full.marked = [None, Some(4), None];
    p.body.regions[1].areas.0 = [None; 3];
    p.zones.clear();
    let mut d = Desk::new(&state, at, &layouts);
    d.press("PStrBtnR");
    let foot = |d: &Desk| {
        let v = d.view(2);
        let works = |name: &str| v.buttons.get(name) != Some(&3);
        let first = v.texts["EUINRect@57,315"].split(' ').next().unwrap();
        let first = first.to_owned();
        let button = v.texts[ms::ADD_TO_REGION].clone();
        let on = [ms::ADD_TO_REGION, ms::REMOVE_STRUCTURE].map(works);
        (first, button, on)
    };
    let says = |words: &str, on| {
        let b = ["CHANGE TYPE", "ADD TO REGION"][usize::from(words == "Add")];
        (words.to_owned(), b.to_owned(), on)
    };
    let pick = |d: &mut Desk, line: Line| {
        d.screen.act(
            &Desk::new(&state, at, &layouts).game(),
            Act::Structure(line),
            false,
            None,
        );
    };
    let (own, under, marked) = (
        Line::Building(tag, None, 0),
        Line::Building(tag, Some(0), 100),
        Line::Building(tag, Some(0), 130),
    );
    // Nothing picked, then a structure: still the words it opened with. The
    // picture is the empty one, black with a white edge.
    assert_eq!(foot(&d), says("Add", [false, false]));
    assert_eq!(d.view(2).pictures["ItmBmpR"], "pic_techwidget");
    pick(&mut d, own);
    assert_eq!(foot(&d), says("Add", [false, true]));
    // An area asks to replace it, and a structure after it leaves that.
    pick(&mut d, Line::Area(0, 0));
    assert_eq!(foot(&d), says("Replace", [true, true]));
    pick(&mut d, under);
    assert_eq!(foot(&d), says("Replace", [false, true]));
    // One going with its area cannot be let stand by itself.
    pick(&mut d, marked);
    assert_eq!(foot(&d), says("Replace", [false, false]));
    // A marked area's new kind shows in the box.
    pick(&mut d, Line::Area(0, 1));
    assert_eq!(d.screen.offer, 3);
    // A region with room, a full one, and a structure after it.
    pick(&mut d, Line::Region(1));
    assert_eq!(foot(&d), says("Add", [true, false]));
    pick(&mut d, Line::Region(0));
    assert_eq!(foot(&d), says("Add", [false, false]));
    pick(&mut d, own);
    assert_eq!(foot(&d), says("Add", [false, true]));
    // The place zoned in the free region asks to change it, and leaves its
    // words when it is taken back.
    pick(&mut d, Line::Region(1));
    d.press(ms::ADD_TO_REGION);
    let Some(&Command::SetZone { place, .. }) = d.orders.last() else {
        panic!("a zone");
    };
    pick(&mut d, Line::Request(place, 1));
    assert_eq!(foot(&d), says("Change", [true, true]));
    d.press(ms::REMOVE_STRUCTURE);
    assert_eq!(foot(&d), says("Change", [false, false]));
}

/// Two areas of a kind on their way in one region each show their own entry
/// of the queue: the Ithkul's second Industry area has 3 turns left on QA's
/// turn 4 save (`qaB_ithkul_t04.gam`), not the first one's 1.
#[test]
fn two_areas_of_a_kind_on_their_way_show_their_own_turns() {
    use moo3_sim::zoning::{Zone, OPEN, QUEUED};
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let p = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let p = p.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.body.regions[3].areas.0 = [None; 3];
    let zone = |state| Zone {
        kind: AreaKind::Industry.code(),
        state,
        region: 3,
        ..Zone::default()
    };
    // A place only planned takes no entry.
    p.zones = vec![zone(OPEN), zone(QUEUED), zone(QUEUED)];
    let kind = u16::from(AreaKind::Industry.code());
    let cost = Fixed::from_int(150);
    let mut item = moo3_sim::shipyard::BuildItem::new(kind, 1, cost, Fixed::ZERO, Fixed::ONE);
    (item.region, item.min_turns) = (Some(3), 2);
    let mut started = item.clone();
    (started.progress, started.turns) = (149, 1);
    p.improvement_queue = vec![started, item];
    // Money and industry enough that only the least turns count.
    p.budget.shares = [0, 0, 0, 1000, 0, 0, 0];
    p.budget.balance = 100_000;
    p.economy.industry = Fixed::from_int(1000);
    let p = p.clone();
    let d = Desk::new(&state, at, &layouts);
    let turns = |place| {
        let k = structures::queued_at(&p, place)?;
        economics::improvement_turns(&d.game(), &p, k)
    };
    assert_eq!([0, 1, 2].map(turns), [None, Some(1), Some(3)]);
}

/// What an improvement that gets no build points says (bug 235): the
/// original's numbers in its own games, "--" in 1.3.
#[test]
fn an_improvement_without_points_says_what_the_original_says() {
    use moo3_sim::Edition::{Original, V1_3};
    let said = |edition, area, money, place| {
        economics::turns_said(edition, area, money, place, None).unwrap_or_default()
    };
    // No money: 0 for a building, nothing for an area.
    assert_eq!(said(Original, false, 0, 1), "0");
    assert_eq!(said(Original, true, 0, 1), "");
    // Money but no industry: the largest number, added up in 32 bits.
    let all = |area| [0, 1, 2, 3].map(|k| said(Original, area, 30, k));
    assert_eq!(
        all(false),
        ["2147483647", "4294967294", "2147483645", "4294967292"]
    );
    assert_eq!(all(true), ["2147483647", "-2", "2147483645", "-4"]);
    for (area, money) in [(false, 0), (true, 0), (false, 30), (true, 30)] {
        assert_eq!(said(V1_3, area, money, 0), "--");
    }
    // With points both say the turns.
    for edition in [Original, V1_3] {
        let turns = economics::turns_said(edition, true, 30, 0, Some(3));
        assert_eq!(turns.as_deref(), Some("3"));
    }
}

/// Picking a kind in the box works out anew whether the button works
/// (`0x583270`), a structure picked or not; it then adds to the region that
/// is lit.
#[test]
fn a_kind_picked_wakes_the_infrastructure_panels_button() {
    use structures::Line;
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let p = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let p = p.iter_mut().find(|p| p.orbit == at.1).unwrap();
    let tag = moo3_sim::modifiers::Tag::new("MissBase");
    p.body.regions[1].areas.0 = [None; 3];
    p.body.regions[1].buildings = vec![tag];
    p.zones.clear();
    let mut d = Desk::new(&state, at, &layouts);
    d.press("PStrBtnR");
    let other = Desk::new(&state, at, &layouts);
    let line = Act::Structure(Line::Building(tag, Some(1), 0));
    d.screen.act(&other.game(), line, false, None);
    assert_eq!(d.press(ms::ADD_TO_REGION), Done::Stay);
    d.screen.choose(&other.game(), Menu::Offer, 3);
    assert!(matches!(
        d.press(ms::ADD_TO_REGION),
        Done::Order(Command::SetZone {
            region: 1,
            value: 4,
            ..
        })
    ));
    assert_eq!(d.screen.line, Some(Line::Region(1)));
}

/// The PLANETARY: heading lights its block, lets the picked line go and greys
/// REMOVE THIS ITEM. All else stays as the line left it (seen in the
/// original at Achird I).
#[test]
fn the_planetary_heading_lets_the_picked_line_go() {
    use structures::Line;
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let p = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let p = p.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.body.regions[0].areas.0[0] = Some(AreaKind::Mine);
    p.body.regions[0].marked[0] = None;
    let mut d = Desk::new(&state, at, &layouts);
    d.press("PStrBtnR");
    let other = Desk::new(&state, at, &layouts);
    let area = Act::Structure(Line::Area(0, 0));
    d.screen.act(&other.game(), area, false, None);
    let works = |d: &Desk, name: &str| d.view(2).buttons.get(name) != Some(&3);
    let told = |d: &Desk| {
        let v = d.view(2);
        ["ItmNameR", "ItmQuanR", "EUINRect@57,315", ms::ADD_TO_REGION].map(|n| v.texts[n].clone())
    };
    let before = told(&d);
    assert!(works(&d, ms::REMOVE_STRUCTURE));
    d.row(|a| a == Act::Planetary);
    assert_eq!(told(&d), before);
    assert!(works(&d, ms::ADD_TO_REGION));
    assert!(!works(&d, ms::REMOVE_STRUCTURE));
    assert_eq!(d.press(ms::REMOVE_STRUCTURE), Done::Stay);
    assert!(!matches!(d.press(ms::ADD_TO_REGION), Done::Order(_)));
    d.screen.act(&other.game(), area, false, None);
    assert!(works(&d, ms::REMOVE_STRUCTURE));
}

/// The starved are told apart from the growth in a game of 1.3 alone, for the
/// planet shown.
#[test]
fn only_a_newer_game_counts_the_starved() {
    let (layouts, n) = (Layouts::default(), moo3_core::Fixed::from_int(3));
    let mut state = GameState::new(3, &Default::default());
    for edition in [moo3_sim::Edition::Original, moo3_sim::Edition::V1_3] {
        state.edition = edition;
        let mut d = Desk::new(&state, (4, 2), &layouts);
        assert_eq!(d.game().starved_here(), Fixed::ZERO);
        d.starved = vec![(StarId(4), 1, n + n), (StarId(4), 2, n)];
        let want = if edition.is_original() {
            Fixed::ZERO
        } else {
            n
        };
        assert_eq!(d.game().starved_here(), want);
    }
}

/// With the game's own sheets: the panel shows them, and growth without them.
#[test]
fn the_planet_screen_tells_who_starved() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    for edition in [moo3_sim::Edition::Original, moo3_sim::Edition::V1_3] {
        state.edition = edition;
        let p = state.galaxy.systems[at.0].as_mut().unwrap();
        let p = p.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
        p.moves.growth = Fixed::from_int(-2);
        let mut d = Desk::new(&state, at, &layouts);
        d.starved = vec![(StarId(at.0 as u32), at.1, Fixed::from_int(3))];
        d.press("ToDmInf2");
        let v = d.view(4);
        let said = ["@20,37#3", "@194,37#3"].map(|n| v.texts[n].clone());
        let want = match edition {
            moo3_sim::Edition::Original => ["-2.000", "0.000"],
            moo3_sim::Edition::V1_3 => ["1.000", "3.000"],
        };
        assert_eq!(said, want);
    }
}

/// With UNREST open, POPULATION CHANGES is grey and under the box's edge.
#[test]
fn the_shut_tab_of_demographic_info_is_grey() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    d.press("ToDmInf2");
    let grey = |d: &Desk| {
        let v = d.view(2);
        (v.colours.contains_key("PopChngR"), v.raise.len())
    };
    assert_eq!(grey(&d), (false, 0));
    d.press("UnrestR");
    assert_eq!(grey(&d), (true, 2));
    d.press("PopChngR");
    assert_eq!(grey(&d), (false, 0));
}

#[test]
fn the_build_list_orders_moves_and_scraps() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.ship_queue.clear();
    let mut d = Desk::new(&state, at, &layouts);
    d.press("ToPF2Btn");
    d.press("MiltBQuR");
    assert_eq!(d.screen.queue, Some(0));
    assert_eq!(d.press(ms::BUILD_ITEM), Done::Stay, "nothing is picked");
    let on = d.view(2).checks[ms::REPEAT_LOCK];
    d.press(ms::REPEAT_LOCK);
    assert_eq!(d.view(2).checks[ms::REPEAT_LOCK], !on);
    // An offer's arrow opens its numbers; five of it is one entry.
    d.row(|a| matches!(a, Act::Branch(_)));
    let five = d
        .acts()
        .into_iter()
        .find(|a| matches!(a, Act::Number(_, 5)));
    d.row(|a| Some(a) == five);
    assert!(matches!(
        d.press(ms::BUILD_ITEM),
        Done::Order(Command::BuildShips { count: 5, .. } | Command::RecruitTroops { count: 5, .. })
    ));
    assert!(d.view(2).texts["BldItem0"].ends_with(" x 5"));
    d.row(|a| matches!(a, Act::Build(_, 1)));
    d.press(ms::BUILD_ITEM);
    // A drag starts from an entry, so a press there does not wait.
    let place = |d: &Desk, name: &str| {
        let layers = d.screen.layers(&d.game());
        let mut all = layers.iter().rev().flat_map(Layer::areas);
        let a = all.find(|a| a.name == name).unwrap();
        [0, 1].map(|i| a.at[i] + a.size[i] / 2.0)
    };
    for (name, drags) in [("BldItem1", true), ("BldItem2", false)] {
        assert_eq!(d.screen.drags(&d.game(), place(&d, name)), drags, "{name}");
    }
    assert!(!d.screen.drags(&d.game(), place(&d, ms::BUILD_ITEM)));
    // The second goes to the front, then out of the queue.
    assert!(matches!(
        d.drag(|a| a == Act::Entry(1), |a| a == Act::Entry(0)),
        Done::Order(Command::MoveBuild { from: 1, to: 0, .. })
    ));
    assert!(d.view(2).texts["BldItem1"].ends_with(" x 5"));
    d.row(|a| a == Act::Entry(0));
    assert!(matches!(
        d.press(ms::BUILD_ITEM),
        Done::Order(Command::RemoveBuild { at: 0, .. })
    ));
    assert!(d.view(2).texts["BldItem1"].is_empty());
    play(&state, d.orders.clone());
    // One with points in it is only marked, and the mark comes off again.
    let mut begun = state.clone();
    let mut item = moo3_sim::shipyard::BuildItem::new(0, 1, Fixed::ONE, Fixed::ZERO, Fixed::ONE);
    (item.cost, item.progress) = (999_999, 1);
    let home = begun.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.ship_queue.push(item);
    let mut e = Desk::new(&begun, at, &layouts);
    e.screen = d.screen.clone();
    e.row(|a| a == Act::Entry(0));
    for on in [true, false, true] {
        let word = ["UNSCRAP ITEM", "SCRAP ITEM"][usize::from(on)];
        assert_eq!(e.view(2).texts[ms::BUILD_ITEM], word);
        assert_eq!(e.view(2).colours.contains_key("BldItem0"), !on);
        let done = e.press(ms::BUILD_ITEM);
        assert!(matches!(done, Done::Order(Command::ScrapBuild { at: 0, on: o, .. }) if o == on));
    }
    let after = play(&begun, e.orders.clone());
    let home = after.galaxy.systems[at.0].as_ref().unwrap();
    let p = home.planets.iter().find(|p| p.orbit == at.1).unwrap();
    assert!(p.ship_queue.iter().all(|i| i.cost != 999_999));
    // The queue holds three.
    for _ in 0..2 {
        d.row(|a| matches!(a, Act::Build(_, 1)));
        assert_ne!(d.press(ms::BUILD_ITEM), Done::Stay);
    }
    d.row(|a| matches!(a, Act::Build(_, 1)));
    assert_eq!(d.press(ms::BUILD_ITEM), Done::Stay);
    d.press("CloseRct");
    assert_eq!(d.screen.queue, None);
    assert_eq!(d.screen.panel, Some(Panel::Economics));
}

/// The player's home planet with `designs` in its military queue.
fn queue_of_ships(state: &mut GameState, at: (usize, u8), designs: &[u16]) {
    let items = designs.iter().map(|&d| state.ship_item(ME, d, 1).unwrap());
    let items: Vec<_> = items.collect();
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.ship_queue = items;
}

#[test]
fn a_double_click_takes_an_entry_out() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[0, 1, 2]);
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    let [a, b, c] = d.entries();
    let [first, second] = d.double(1);
    assert_eq!(first, Done::Stay, "one click only picks");
    assert!(matches!(
        second,
        Done::Order(Command::RemoveBuild {
            queue: 0,
            at: 1,
            ..
        })
    ));
    assert_eq!(d.entries(), [a.clone(), c.clone(), String::new()]);
    assert_eq!(d.screen.entry, None);
    play(&state, d.orders.clone());

    // Another entry being picked makes no difference.
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    d.row(|a| a == Act::Entry(0));
    let [first, second] = d.double(2);
    assert_eq!(first, Done::Stay);
    assert!(matches!(
        second,
        Done::Order(Command::RemoveBuild { at: 2, .. })
    ));
    assert_eq!(d.entries(), [a, b, String::new()]);
    play(&state, d.orders);

    // A second press that comes after one elsewhere is only a click.
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    d.press(ms::REPEAT_LOCK);
    let layers = d.screen.layers(&d.game());
    let mut spots = layers.iter().flat_map(|l| &l.spots);
    let &(_, spot, size) = spots.find(|(act, ..)| *act == Act::Entry(0)).unwrap();
    assert_eq!(d.press_twice(spot, size, true), Done::Stay);
    assert_eq!(d.screen.entry, Some(0));

    // A right click does nothing, not even pick; with Shift down it takes
    // the entry out at once (`0x575a80`).
    let q = [spot[0] + size[0] / 2.0, spot[1] + size[1] / 2.0];
    d.screen.entry = None;
    let mut screen = d.screen.clone();
    assert_eq!(screen.right_press(&d.game(), q), None);
    assert_eq!(screen.entry, None);
    d.shift = true;
    assert!(matches!(
        screen.right_press(&d.game(), q),
        Some(Done::Order(Command::RemoveBuild { at: 0, .. }))
    ));

    // So it does on the queue's pictures (`0x574880`), whichever list is
    // open; past the queue's end it does nothing.
    let mut d = Desk::new(&state, at, &layouts);
    d.shift = true;
    d.screen.panel = Some(Panel::Economics);
    let layers = d.screen.layers(&d.game());
    let mut found = layers
        .iter()
        .filter_map(|l| l.inside("MiltBldQ", "BldItem2"));
    let (_, corner) = found.next().unwrap();
    let on = |x: f32| [corner[0] + x, corner[1] + 5.0];
    let mut screen = d.screen.clone();
    assert!(matches!(
        screen.right_press(&d.game(), on(5.0)),
        Some(Done::Order(Command::RemoveBuild {
            queue: 0,
            at: 1,
            ..
        }))
    ));
    assert_eq!((screen.queue, screen.entry), (None, None));
    d.shift = false;
    assert_eq!(screen.right_press(&d.game(), on(5.0)), None);
}

/// A group's own line and the numbers under it are picked apart, though
/// both a group and its first number build one (`0x575d60`, `0x5756d0`).
#[test]
fn a_group_is_picked_apart_from_its_numbers() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[]);
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    let lit = |d: &Desk| {
        let layers = d.screen.layers(&d.game());
        let rows = layers[2].parts.iter().filter_map(|p| match &p.what {
            Extra::Row { view, .. } => view.fades.get("BldQItmR"),
            _ => None,
        });
        let lit = rows.enumerate().filter(|(_, f)| **f == 1.0);
        lit.map(|(i, _)| i).collect::<Vec<_>>()
    };
    let group = |a: Act| matches!(a, Act::Build(economics::Choice::Item(_), _));
    d.row(|a| matches!(a, Act::Build(..)));
    d.row(group);
    let at = lit(&d);
    assert_eq!(at.len(), 1);
    // Its numbers open under it, and it stays the one that is lit.
    d.press_group_arrow();
    assert_eq!(lit(&d), at);
    d.row(group);
    assert_eq!(lit(&d), at);
    d.row(|a| matches!(a, Act::Number(_, 1)));
    assert_eq!(lit(&d), [at[0] + 1]);
    // Either builds one.
    for of in [group as fn(Act) -> bool, |a| matches!(a, Act::Number(_, 1))] {
        d.row(of);
        assert!(matches!(
            d.press(ms::BUILD_ITEM),
            Done::Order(Command::BuildShips { count: 1, .. })
                | Done::Order(Command::RecruitTroops { count: 1, .. })
        ));
    }
    play(&state, d.orders);
}

#[test]
fn a_double_click_builds_an_available_item() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[]);
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    let twice = |d: &mut Desk, of: &dyn Fn(Act) -> bool| {
        let layers = d.screen.layers(&d.game());
        let mut spots = layers.iter().rev().flat_map(|l| &l.spots);
        let &(_, at, size) = spots.find(|(act, ..)| of(*act)).unwrap();
        [false, true].map(|second| d.press_twice(at, size, second))
    };
    // A ship's own line opens its numbers, and folds them again.
    let own = |a: Act| matches!(a, Act::Build(economics::Choice::Item(_), _));
    assert_eq!(twice(&mut d, &own), [Done::Stay, Done::Stay]);
    assert_eq!(d.screen.opened.len(), 1);
    // A number of them is built.
    let [first, second] = twice(&mut d, &|a| matches!(a, Act::Number(_, 5)));
    assert_eq!(first, Done::Stay, "one click only picks");
    assert!(matches!(
        second,
        Done::Order(Command::BuildShips { count: 5, .. } | Command::RecruitTroops { count: 5, .. })
    ));
    twice(&mut d, &own);
    assert!(d.screen.opened.is_empty());
    play(&state, d.orders);
}

/// SCRAP ITEM folds the branches of what can be built when the entry goes,
/// not when it is only marked.
#[test]
fn scrapping_an_entry_folds_the_build_list() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    for (points, left) in [(0, 0), (1, 1)] {
        queue_of_ships(&mut state, at, &[0]);
        let home = state.galaxy.systems[at.0].as_mut().unwrap();
        let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
        p.ship_queue[0].progress = points;
        let mut d = Desk::new(&state, at, &layouts);
        d.screen.show_queue(0);
        let g = d.game();
        let layers = d.screen.layers(&g);
        let own = layers
            .iter()
            .flat_map(|l| &l.spots)
            .find_map(|s| match s.0 {
                Act::Build(c @ economics::Choice::Item(_), _) => Some(c),
                _ => None,
            });
        d.screen.branch_of(own.unwrap());
        let mut screen = d.screen.clone();
        screen.entry(&d.game(), 0, false, None);
        let done = screen.build_or_scrap(&d.game());
        assert!(matches!(done, Done::Order(_)));
        assert_eq!(screen.opened.len(), left, "{points} points in it");
    }
}

/// SCRAP ITEM leaves SELECTED ITEM DETAILS and its own words as they were,
/// greyed, until something else is picked.
#[test]
fn scrapping_an_entry_keeps_its_details() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[0, 1]);
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    let told = |d: &Desk| {
        let v = d.view(2);
        let button = (
            v.texts[ms::BUILD_ITEM].clone(),
            v.buttons.get(ms::BUILD_ITEM).copied(),
        );
        let cost = v.texts.get("BldQCstR").cloned().unwrap_or_default();
        let details = [cost, v.pictures["IBmapRct"].clone()];
        (details, button)
    };
    d.row(|a| a == Act::Entry(0));
    let (details, (word, lit)) = told(&d);
    assert!(!details[0].is_empty() && lit.is_none());
    assert!(matches!(
        d.press(ms::BUILD_ITEM),
        Done::Order(Command::RemoveBuild { at: 0, .. })
    ));
    assert_eq!(told(&d), (details, (word, Some(3))));
    // Pressed again it does nothing.
    assert_eq!(d.press(ms::BUILD_ITEM), Done::Stay);
    // Shut and opened again there is nothing.
    d.press("CloseRct");
    d.screen.show_queue(0);
    let ([cost, picture], (word, lit)) = told(&d);
    assert!(cost.is_empty() && picture.is_empty() && lit == Some(3));
    assert_eq!(word, "BUILD ITEM");
}

#[test]
fn a_double_click_marks_an_entry_with_points_in_it() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[0]);
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.ship_queue[0].progress = 1;
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    for want in [true, false] {
        d.screen.entry = None;
        let [_, second] = d.double(0);
        assert!(matches!(second, Done::Order(Command::ScrapBuild { at: 0, on, .. }) if on == want));
        assert_eq!(d.view(2).colours.contains_key("BldItem0"), want);
        assert_eq!(d.screen.entry, Some(0), "it stays picked");
    }
}

/// A kind of line in the build list, and how to know one.
type Kind = (&'static str, fn(Act) -> bool);

/// BUILD ITEM is grey while three entries are queued, whatever is picked,
/// and works again once one is out (`0x5759d0`, `0x5750e0`; clicked through
/// at Rosa II and Rosa IV of QA's turn 27 save in both games).
#[test]
fn build_item_waits_for_room_in_the_queue() {
    use economics::Choice;
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let kinds: [Kind; 5] = [
        ("building", |a| {
            matches!(a, Act::Build(Choice::Building(_), _))
        }),
        ("unit", |a| {
            matches!(a, Act::Build(Choice::Item(ms::BuildPick::Troop(_)), _))
        }),
        ("ship", |a| {
            matches!(a, Act::Build(Choice::Item(ms::BuildPick::Design(_)), _))
        }),
        ("one ship", |a| {
            matches!(a, Act::Number(Choice::Item(ms::BuildPick::Design(_)), 1))
        }),
        ("ten ships", |a| {
            matches!(a, Act::Number(Choice::Item(ms::BuildPick::Design(_)), 10))
        }),
    ];
    for queued in 0..=3 {
        let full = queued == 3;
        for (kind, of) in kinds {
            queue_of_ships(&mut state, at, &[0, 1, 2][..queued]);
            let mut d = Desk::new(&state, at, &layouts);
            d.screen.show_queue(0);
            let grey = |d: &Desk| d.view(2).buttons.get(ms::BUILD_ITEM) == Some(&3);
            assert!(grey(&d), "{kind}: nothing is picked yet");
            let ship = d.acts().into_iter().find_map(|a| match a {
                Act::Build(c @ Choice::Item(ms::BuildPick::Design(_)), _) => Some(c),
                _ => None,
            });
            d.screen.branch_of(ship.unwrap());
            d.row(of);
            let told = d.view(2).texts["BldQCstR"].clone();
            assert!(!told.is_empty(), "{kind}: its details show, room or not");
            assert_eq!(grey(&d), full, "{kind} with {queued} queued");
            if full {
                assert_eq!(d.press(ms::BUILD_ITEM), Done::Stay, "{kind}");
                assert!(d.orders.is_empty());
                // SCRAP ITEM makes room.
                d.row(|a| a == Act::Entry(2));
                assert!(!grey(&d));
                assert!(matches!(d.press(ms::BUILD_ITEM), Done::Order(_)));
                d.screen.opened.extend(ship);
                d.row(of);
                assert!(!grey(&d), "{kind} once an entry is out");
            }
            let done = d.press(ms::BUILD_ITEM);
            assert!(
                matches!(
                    done,
                    Done::Order(
                        Command::BuildShips { .. }
                            | Command::RecruitTroops { .. }
                            | Command::BuildBuilding { .. }
                    )
                ),
                "{kind} with {queued} queued: {done:?}"
            );
            let last = queued.min(2);
            assert!(!d.entries()[last].is_empty(), "{kind} is in the queue");
            play(&state, d.orders);
        }
    }
}

/// The list's lines stand where the original's do (pictures of Rosa II, QA's
/// turn 27 save): an item's 8 pixels in and to the scroll bar, its numbers 14
/// in, starting at its foot, and the next item where it would be anyway.
#[test]
fn build_lines_stand_where_the_originals_do() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[]);
    let mut d = Desk::new(&state, at, &layouts);
    d.screen.show_queue(0);
    let ship = d.acts().into_iter().find_map(|a| match a {
        Act::Build(c @ economics::Choice::Item(ms::BuildPick::Design(_)), _) => Some(c),
        _ => None,
    });
    d.screen.branch_of(ship.unwrap());
    let layers = d.screen.layers(&d.game());
    let list = layers[2].area(ms::BUILD_ITEMS).unwrap();
    let mut lines = Vec::new();
    let mut arrows = Vec::new();
    for p in &layers[2].parts {
        match &p.what {
            Extra::Row { node, at, .. } => {
                let wide = node.size().unwrap()[0];
                lines.push([at[0] - list.at[0], wide, at[1] - list.at[1]]);
            }
            Extra::Arrow(open, at) => arrows.push((*open, at[0] - list.at[0])),
            _ => {}
        }
    }
    let first = lines.iter().position(|l| l[0] == 14.0).unwrap();
    let foot = lines[first - 1][2] + 18.0;
    for (k, l) in lines.iter().enumerate() {
        let after = k as f32 * 19.0;
        match k.checked_sub(first).filter(|n| *n < 3) {
            Some(n) => assert_eq!(*l, [14.0, 160.0, foot + n as f32 * 19.0]),
            None => assert_eq!(*l, [8.0, 166.0, after]),
        }
    }
    assert!(arrows.contains(&(true, 0.0)) && arrows.contains(&(false, 1.0)));
}

/// A design's small picture goes by the number kept with it, a Troop Ship's
/// too: it is its hull's, not a transport's (`0x49f260`, `0x4dfe60`).
#[test]
fn a_troop_ship_has_its_hulls_picture() {
    let Some((state, ..)) = desk() else {
        return;
    };
    let designs = &state.empire(ME).unwrap().designs;
    let of = |name: &str| designs.iter().find(|d| d.name == name).unwrap();
    let troop = of("Troop Ship");
    assert!(troop.troop_capacity > 0);
    let pictures = ["Scout Ship", "Troop Ship", "Colony Ship"].map(|n| military::graphic(of(n)));
    assert_eq!(pictures, [1, 2, 3]);
    assert_eq!(military::ship_icon(6, troop), "GuiIcoInsShp02");
    // One made up without a design file goes by its hull's place.
    let mut bare = troop.clone();
    bare.data = None;
    assert_eq!(military::graphic(&bare), 2);
}

#[test]
fn the_build_list_drops_what_the_planet_has_or_builds() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[]);
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.planet_queue.clear();
    let had = p.buildings.clone();
    let mut d = Desk::new(&state, at, &layouts);
    let buildings = |d: &Desk| -> Vec<_> {
        let of = |a| match a {
            Act::Build(economics::Choice::Building(tag), 1) => Some(tag),
            _ => None,
        };
        d.acts().into_iter().filter_map(of).collect()
    };
    d.screen.show_queue(0);
    let offered = buildings(&d);
    let first = *offered.first().expect("a homeworld can build something");
    assert!(offered.iter().all(|b| !had.contains(b)), "{offered:?}");
    // One ordered is no longer there to order again, nor picked.
    d.row(|a| matches!(a, Act::Build(economics::Choice::Building(t), 1) if t == first));
    let done = d.press(ms::BUILD_ITEM);
    assert!(matches!(done, Done::Order(Command::BuildBuilding { tech, .. }) if tech == first));
    assert!(!buildings(&d).contains(&first));
    assert_eq!(d.press(ms::BUILD_ITEM), Done::Stay);
    // Taken out of the queue it can be ordered again.
    d.double(0);
    assert_eq!(buildings(&d), offered);
    play(&state, d.orders.clone());
}

#[test]
fn ground_units_have_the_originals_names_and_words() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    queue_of_ships(&mut state, at, &[]);
    let install = moo3_data::Install::from_env().unwrap().unwrap();
    let tree = moo3_data::rules::tech::load(&install.rules().unwrap()).unwrap();
    let strings = install.strings("English").unwrap();
    let mut d = Desk::new(&state, at, &layouts);
    d.names = Names::from_tech(&tree).with_strings(&strings);
    use moo3_sim::ground::unit;
    for (kind, name) in [
        (unit::INFANTRY, "Infantry"),
        (unit::MARINE, "Marine"),
        (unit::MOBILE, "Mobile"),
        (unit::COMMAND_CENTER, "Command Center"),
        (unit::MAGAZINE, "Magazine"),
    ] {
        assert_eq!(ms::unit_name(&d.names, kind).as_deref(), Some(name));
        let id = moo3_sim::ground::UNIT_TECH[kind].unwrap();
        assert!(!d.names.tech_texts[id].is_empty(), "{name}");
    }
    d.screen.show_queue(0);
    // In the order of the original's technology map, as its list for
    // Achird I on the turn-200 save has them.
    let mut order = [
        "AutoAssm", "ComCntr", "Infantry", "Magazine", "Mobile", "SpcMarin",
    ];
    order.sort_by_key(|id| ms::map_key(id));
    let seen = [
        "Mobile", "Magazine", "AutoAssm", "SpcMarin", "ComCntr", "Infantry",
    ];
    assert_eq!(order, seen);
    let ids = moo3_sim::ground::UNIT_TECH;
    let kinds = d.acts().into_iter().filter_map(|a| match a {
        Act::Build(economics::Choice::Item(ms::BuildPick::Troop(k)), 1) => ids[usize::from(k)],
        _ => None,
    });
    let listed: Vec<_> = kinds.collect();
    let original = ["Mobile", "Magazine", "SpcMarin", "ComCntr", "Infantry"];
    let known = original.iter().filter(|id| listed.contains(id));
    assert!(
        known.eq(listed.iter().filter(|id| original.contains(id))),
        "{listed:?}"
    );
    let unit = |a: Act| {
        matches!(
            a,
            Act::Build(economics::Choice::Item(ms::BuildPick::Troop(_)), 1)
        )
    };
    d.row(unit);
    let view = d.view(2);
    assert!(!view.texts[TEXT_LIST].is_empty(), "its description");
}

/// INCOME SOURCES' two lists in a layer: each row's picture and count, the
/// built areas' first.
fn income_rows(l: &Layer) -> [Vec<(String, String)>; 2] {
    ["DEAsBltR", "DEAsPrgR"].map(|list| {
        let (_, [x, _]) = l.inside(list, "DEACnTmp").unwrap();
        let rows = l.parts.iter().filter_map(|p| match &p.what {
            Extra::Row { at, view, .. } if at[0] == x => Some((
                view.pictures.get("DEAIconT")?.clone(),
                view.texts.get("DEACnTmp")?.clone(),
            )),
            _ => None,
        });
        rows.collect()
    })
}

/// An area being built shows whatever its kind; a built government or
/// recreation only on the larger panel. A spaceport never does.
#[test]
fn income_sources_show_every_kind_in_progress() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let item = state.ship_item(ME, 0, 1).unwrap();
    let systems = &mut state.galaxy.systems;
    let planets = &mut systems[at.0].as_mut().unwrap().planets;
    let p = planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    let kinds = || (1..=8).filter_map(AreaKind::from_code);
    let mut places = p.body.regions.iter_mut().flat_map(|r| &mut r.areas.0);
    places.by_ref().for_each(|a| *a = None);
    let places = p.body.regions.iter_mut().flat_map(|r| &mut r.areas.0);
    for (place, kind) in places.zip(kinds()) {
        *place = Some(kind);
    }
    let queued = kinds().map(|k| moo3_sim::shipyard::BuildItem {
        design: k.code().into(),
        ..item.clone()
    });
    p.improvement_queue = queued.collect();
    assert_eq!(
        ms::area_counts(p),
        ([0, 1, 1, 1, 1, 1, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 1, 1])
    );
    let every = [
        "ico_plnts_foodprod",
        "ico_plnts_minprod",
        "ico_plnts_industry",
        "Icon_researchpoints",
        "ico_dea_govt",
        "ico_dea_military",
        "ico_dea_rec",
    ]
    .map(|icon| (icon.to_owned(), "x 1".to_owned()));
    let goods = [0, 1, 2, 3, 5].map(|k| every[k].clone());

    let mut d = Desk::new(&state, at, &layouts);
    let small = income_rows(&d.screen.layers(&d.game())[0]);
    assert_eq!(small, [goods.to_vec(), every.to_vec()]);
    d.press("ToPF2Btn");
    let large = income_rows(&d.screen.layers(&d.game())[1]);
    assert_eq!(large, [every.to_vec(), every.to_vec()]);
}

#[test]
fn the_economics_panel_sets_funding_and_the_gift() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    d.press("ToPF2Btn");
    let on = d.view(1).checks["GiftEmpR"];
    d.press("GiftEmpR");
    assert_eq!(d.view(1).checks["GiftEmpR"], !on);
    // The bar's right end is all of the budget, and the others give what
    // is not left over. Taken further it gives nothing new.
    let research = moo3_sim::spending::RESEARCH;
    let given = d.orders.len();
    d.slide(research, 80.0);
    assert_eq!(d.view(1).texts["RschFndR"], "100%");
    assert_eq!(d.view(1).texts["MiltFndR"], "0%");
    let of = |c: &&Command| matches!(c, Command::SetSpendingShare { category: 5, .. });
    assert_eq!(d.orders.iter().filter(of).count(), 1);
    // Only the slider moved is the person's order; those it pushed down are not.
    assert_eq!(shares_of(&d.orders).len(), 1, "{:?}", d.orders);
    let pushed = |c: &&Command| matches!(c, Command::PushSpendingShare { share: 0, .. });
    assert!(d.orders.iter().any(|c| pushed(&c)), "{:?}", d.orders);
    // One moved by hand stays so when another pushes it.
    let military = moo3_sim::spending::MILITARY;
    let before = d.orders.clone();
    d.slide(military, 30.0);
    d.slide(research, 80.0);
    let hand = [(5, 1000), (military as u8, 0)];
    let mut both = shares_of(&d.orders);
    both.sort_unstable_by_key(|s| std::cmp::Reverse(s.0));
    assert_eq!(both, hand);
    d.orders = before;
    d.slide(research, 5.0);
    assert_eq!(d.orders.iter().filter(of).count(), 1);
    // Dragged again, the bar's order takes the place of the last.
    d.slide(research, -30.0);
    assert_eq!(d.view(1).texts["RschFndR"], "60%");
    assert_eq!(d.orders.iter().filter(of).count(), 1);
    assert!(d.orders.len() > given);
    d.row(|a| a == Act::Funding(2, false));
    assert_eq!(d.view(1).texts["RschFndR"], "59%");
    d.press("RBtnR002");
    assert!(!d.view(1).texts["RschFndR"].contains('%'));
    play(&state, d.orders);
}

#[test]
fn the_system_screens_economics_panel_says_and_does_what_the_planets_does() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    let g = d.game();
    let panel = system_panel(&g, crate::system_screen::ECONOMICS, [0.0; 2]).unwrap();
    let words = panel.words();
    assert!(words["StrBankR#2"].ends_with(" AU"), "{words:?}");
    // QA's "9.1k AU" for 9075: short from a thousand on, where the planet's
    // own panel waits for ten thousand.
    let mut rich = state.clone();
    for (bank, says) in [(9075, "9.1k AU"), (-9075, "-9.1k AU"), (907, "907 AU")] {
        let planets = &mut rich.galaxy.systems[at.0].as_mut().unwrap().planets;
        let own = planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
        own.budget.balance = bank;
        let d = Desk::new(&rich, at, &layouts);
        let panel = system_panel(&d.game(), crate::system_screen::ECONOMICS, [0.0; 2]).unwrap();
        assert_eq!(panel.words()["StrBankR#2"], says);
    }
    let percent = |r: &str| words[r].trim_end_matches('%').parse::<i64>().unwrap();
    let all = [
        "MiltFndR", "PlntFndR", "EconFndR", "EnvrFndR", "RschFndR", "DebtFndR",
    ];
    let sum: i64 = all.iter().map(|r| percent(r)).sum();
    assert!((90..=101).contains(&sum), "{words:?}");
    // The arrows open the queues, and the box gives the viceroy's order.
    let layout = layouts[&crate::system_screen::ECONOMICS.to_ascii_lowercase()].clone();
    let areas = crate::screen::areas(&layout, [0.0; 2], &View::default());
    let middle = |name: &str| {
        let a = areas.iter().find(|a| a.name == name).unwrap();
        [a.at[0] + a.size[0] / 2.0, a.at[1] + a.size[1] / 2.0]
    };
    for (name, which) in [("ToMiltQR", 0), ("ToPlntQR", 1)] {
        let press = panel.press(&g, middle(name));
        assert!(matches!(press, Some(SystemPress::Queue(q)) if q == which));
    }
    let Some(SystemPress::Order(order)) = panel.press(&g, middle(ms::ECON_AI)) else {
        panic!("no order");
    };
    d.orders.push(order);
    play(&state, d.orders);
}

#[test]
fn a_ground_force_is_listed_and_broken_up() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let me = state.empire(ME).unwrap();
    let unit = me.troop_pool.iter().flatten().next().cloned();
    let force = moo3_sim::ground::GroundForce {
        empire: ME,
        units: unit.into_iter().collect(),
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    };
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.troops.retain(|f| f.empire != ME);
    p.troops.push(force);
    let mut d = Desk::new(&state, at, &layouts);
    d.press("ToMlInf2");
    // More... is for a unit alone (`0x57a6f0`).
    let more = |d: &Desk| {
        let layers = d.screen.layers(&d.game());
        let mut areas = layers.iter().flat_map(Layer::areas);
        areas.any(|a| a.name == "MreGFDtR")
    };
    let pool = &state.empire(ME).unwrap().troop_pool;
    if pool.iter().any(Option::is_some) {
        d.row(|a| matches!(a, Act::Force(ForcePick::Unit(..))));
        assert!(more(&d));
    }
    d.row(|a| matches!(a, Act::Force(ForcePick::Ground(_))));
    assert!(!more(&d));
    assert!(matches!(
        d.press(ms::DISBAND_SELECTED),
        Done::Order(Command::BreakUpForce { .. })
    ));
    let word = |d: &Desk| {
        let layers = d.screen.layers(&d.game());
        let mut texts = layers.iter().rev().map(|l| &l.view.texts);
        texts.find_map(|t| t.get(ms::DISBAND_SELECTED).cloned())
    };
    assert_eq!(word(&d).as_deref(), Some("Cancel Disband"));
    let broken = play(&state, d.orders.clone());
    // Pressed again it stays as it was.
    assert!(matches!(
        d.press(ms::DISBAND_SELECTED),
        Done::Order(Command::KeepForce { .. })
    ));
    assert_eq!(word(&d).as_deref(), Some("Disband Selected"));
    let kept = play(&state, d.orders);
    let forces = |s: &GameState| {
        let home = s.galaxy.systems[at.0].as_ref().unwrap();
        let p = home.planets.iter().find(|p| p.orbit == at.1).unwrap();
        p.troops.iter().filter(|f| f.empire == ME).count()
    };
    assert_eq!((forces(&broken), forces(&kept)), (0, 1));
}

#[test]
fn the_rules_behind_the_panels_agree_with_the_planet() {
    use moo3_sim::spending;
    let Some((mut state, at, _)) = desk() else {
        return;
    };
    let p = ms::planet_at(&state, at.0, at.1).unwrap().clone();
    let figures = moo3_sim::homeworld::region_figures(&state, &p);
    assert_eq!(figures.len(), p.body.regions.len());
    for (f, r) in figures.iter().zip(&p.body.regions) {
        assert!(f.limit > Fixed::ZERO);
        for (kept, area) in r.kept.iter().zip(&r.areas.0) {
            assert!(area.is_some() || *kept == Default::default());
        }
    }
    let whole = state.planet_limit(&p);
    let sum = figures.iter().fold(Fixed::ZERO, |s, f| s + f.limit);
    assert!((whole - sum).trunc().abs() <= 1, "{whole:?} {sum:?}");
    // With nothing to build the queues' money has nowhere to go; with
    // something, some of it buys points.
    let mut p = p;
    p.ship_queue.clear();
    p.planet_queue.clear();
    p.improvement_queue.clear();
    p.budget.income = 1000;
    p.budget.balance = 1000;
    let shares = spending::DEFAULT_SHARES;
    let none = spending::funding(&state, &p, &shares);
    assert_eq!(none.points, [0; 3]);
    assert!(none.idle[spending::MILITARY] && none.idle[spending::PLANETARY]);
    assert_eq!(none.strain[0], 0);
    let ship = state.ship_item(ME, 0, 10).unwrap();
    p.ship_queue.push(ship);
    let some = spending::funding(&state, &p, &shares);
    assert!(some.points[0] > 0);
    assert_eq!(some.points[1..], [0, 0]);
    let left = moo3_sim::shipyard::turns_left(&p.ship_queue, 0, some.points[0]);
    assert!(left.unwrap() >= 1);
    // A home planet with a shield technology but no generator has none.
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let own = home.planets.iter_mut().find(|q| q.orbit == at.1).unwrap();
    own.buildings.clear();
    let own = own.clone();
    assert_eq!(moo3_sim::battle::planet_shield(&state, &own), None);
}

/// Only the star system view lies behind the screen with its planets; Back
/// shows from everywhere else, the arrows from the list and the key
/// (`0x573ea8`).
#[test]
fn what_opened_the_screen_says_what_shows() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    // Another planet of the viewer's, for the row to lead to.
    let planets = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let mut other = planets.iter().find(|p| p.orbit == at.1).unwrap().clone();
    other.orbit = (0..10)
        .find(|o| planets.iter().all(|p| p.orbit != *o))
        .unwrap();
    planets.push(other);
    let mut d = Desk::new(&state, at, &layouts);
    assert_eq!(Opener::List.back(), Some(ms::PLANETS_FRAME));
    assert_eq!(Opener::Sitrep.back(), Some(ms::SITREP));
    assert_eq!(Opener::Key.back(), None);
    for (opener, row, back, arrows) in [
        (Opener::System, true, false, false),
        (Opener::List, false, true, true),
        (Opener::Sitrep, false, true, false),
        (Opener::Key, false, true, true),
    ] {
        d.screen = PlanetScreen::open(opener);
        let planets = d.acts().iter().any(|a| matches!(a, Act::Planet(_)));
        assert_eq!(planets, row, "{opener:?}");
        let layers = d.screen.layers(&d.game());
        let names: Vec<String> = layers
            .iter()
            .flat_map(Layer::areas)
            .map(|a| a.name)
            .collect();
        let has = |name: &str| names.iter().any(|n| n == name);
        assert_eq!(has(ms::PLANET_BACK), back, "{opener:?}");
        assert_eq!(has(ms::PLANET_PREVIOUS), arrows, "{opener:?}");
        assert_eq!(has(ms::PLANET_NEXT), arrows, "{opener:?}");
    }
}

/// While a panel is open BACK and the arrows are part of a still picture of
/// the screen's upper half (`0x571f00`): they show, darkened, wherever the
/// panel leaves them free, and take no click. ECONOMICS, with a build list
/// beside it or not, lies over them.
#[test]
fn an_open_panel_stills_back_and_the_arrows() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    let shown = |l: &Layer, name: &str| l.areas().into_iter().find(|a| a.name == name);
    let open = [
        (Panel::Economics, None, true),
        (Panel::Economics, Some(0), true),
        (Panel::Economics, Some(1), true),
        (Panel::Military, None, false),
        (Panel::Structures, None, false),
    ];
    for (panel, queue, covered) in open {
        for opener in [Opener::List, Opener::Sitrep] {
            d.screen = PlanetScreen::open(opener);
            d.screen.show(Some(panel), false);
            d.screen.queue = queue;
            let g = d.game();
            let what = format!("{opener:?} {panel:?} {queue:?}");
            let layers = d.screen.layers(&g);
            let main = &layers[0];
            let strip = shown(main, "BtnMaskR").expect("the strip shows");
            assert_eq!(strip.size, [159.0, 20.0]);
            assert_eq!(main.view.fades["BtnMaskR"], 0.5);
            assert!(shown(main, ms::PLANET_BACK).is_some(), "{what}");
            let on = |x: f32| [strip.at[0] + x, strip.at[1] + 10.0];
            for x in [30.0, 96.0, 139.0] {
                let over = |l: &Layer| {
                    let areas = l.areas();
                    areas.iter().any(|a| inside(on(x), a.at, a.size))
                };
                assert_eq!(layers[1..].iter().any(over), covered, "{what}");
                let done = d.screen.clone().press(&g, on(x), false, false);
                assert!(matches!(done, None | Some(Done::Stay)), "{what} {done:?}");
            }
            screen::begin_shown();
            d.screen.pieces(&g, &mut Blank);
            screen::transform(&mut [], 1.0, [0.0, 0.0]);
            assert!(crate::held::press(on(139.0), || ()).1.is_none(), "{what}");
        }
        d.screen = PlanetScreen::open(Opener::System);
        d.screen.show(Some(panel), false);
        let layers = d.screen.layers(&d.game());
        assert!(shown(&layers[0], "BtnMaskR").is_none());
    }
    // With no panel they are live, and need no strip.
    d.screen = PlanetScreen::open(Opener::List);
    let g = d.game();
    let layers = d.screen.layers(&g);
    assert!(shown(&layers[0], "BtnMaskR").is_none());
    let back = layers[0].area(ms::PLANET_BACK).unwrap();
    let on = [0, 1].map(|i| back.at[i] + back.size[i] / 2.0);
    let done = d.screen.clone().press(&g, on, false, false);
    assert_eq!(done, Some(Done::Back));
}

/// A painter whose every picture is a small blank.
struct Blank;

impl Painter for Blank {
    fn picture(&mut self, _: &str) -> Option<crate::image::Image> {
        Some(crate::image::Image::new(4, 4))
    }

    fn text(&mut self, _: &str, _: &screen::TextStyle) -> Option<crate::image::Image> {
        None
    }
}

/// An open panel's own arrows go on while held: its heading's rect, which is
/// as tall as the panel, does not cover them.
#[test]
fn an_open_panels_arrows_go_on_while_held() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    for opener in [Opener::List, Opener::System] {
        for panel in [Panel::Economics, Panel::Military] {
            d.screen = PlanetScreen::open(opener);
            d.screen.show(Some(panel), false);
            let g = d.game();
            screen::begin_shown();
            d.screen.pieces(&g, &mut Blank);
            screen::transform(&mut [], 1.0, [0.0, 0.0]);
            let layers = d.screen.layers(&g);
            let own = layers[1..].iter().flat_map(Layer::areas);
            let arrows = own.filter(|a| a.repeats);
            let mut seen = 0;
            for a in arrows {
                let p = [0, 1].map(|i| a.at[i] + a.size[i] / 2.0);
                let held = crate::held::press(p, || ()).1;
                assert!(held.is_some(), "{opener:?} {panel:?} {}", a.name);
                seen += 1;
            }
            assert!(seen > 0, "{opener:?} {panel:?}");
        }
    }
}

/// The planets list greys each order button by its own test (`0x4cbe50`).
#[test]
fn the_planets_list_greys_each_order_by_its_own_test() {
    let Some((mut state, at, _)) = desk() else {
        return;
    };
    let shows = |s: &GameState, b| ms::planet_order_shows(s, ME, b, at, &[]);
    // The empire's own planet: nothing to settle; its home is full, so
    // no target, until it has room.
    assert_eq!([0, 1].map(|b| shows(&state, b)), [None, None]);
    let own = |s: &mut GameState, of: &dyn Fn(&mut Planet)| {
        let planets = &mut s.galaxy.systems[at.0].as_mut().unwrap().planets;
        of(planets.iter_mut().find(|p| p.orbit == at.1).unwrap());
    };
    own(&mut state, &|p| {
        for r in &mut p.body.regions {
            r.population = Fixed::ONE;
        }
    });
    assert_eq!(shows(&state, 2), Some(false));
    own(&mut state, &|p| p.migration_targets = 1 << ME.0);
    assert_eq!(shows(&state, 2), Some(true));
    // Nobody's planet: both ships may go, but no outpost ship to the
    // viewer's own outpost.
    own(&mut state, &|p| {
        p.owner = None;
        for r in &mut p.body.regions {
            r.holder = None;
        }
    });
    let all = [0, 1, 2].map(|b| shows(&state, b));
    assert_eq!(all, [Some(false), Some(false), None]);
    own(&mut state, &|p| {
        p.outpost = Some(0);
        p.body.regions[0].holder = Some(ME);
    });
    assert_eq!([0, 1].map(|b| shows(&state, b)), [Some(false), None]);
}

/// `0x728c60`: a larger panel's foot is where the small one's was, and its
/// heading is 22 above its top.
#[test]
fn the_larger_panels_stand_on_the_small_ones_feet() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    for (opener, small, large, heading) in [
        ("ToMlInf2", "PlntMtry", "MilInfo2", "ToMlInf1"),
        ("ToPltCl2", "PlntClss", "PltClsP2", "ToPltCl1"),
        ("ToDmInf2", "PlntDemg", "DemInfo2", "ToDmInf1"),
        ("ToPlEnv2", "PlntEnvr", "PlntEnv2", "ToPlEnv1"),
    ] {
        let mut d = Desk::new(&state, at, &layouts);
        let area = |d: &Desk, name: &str| {
            let layers = d.screen.layers(&d.game());
            let mut all = layers.iter().rev().flat_map(Layer::areas);
            all.find(|a| a.name == name).unwrap()
        };
        let small = area(&d, small);
        d.press(opener);
        let large = area(&d, large);
        assert_eq!(
            [large.at[0], large.at[1] + large.size[1]],
            [small.at[0], small.at[1] + small.size[1]],
            "{opener}"
        );
        let heading = area(&d, heading).at;
        assert_eq!(heading, [large.at[0], large.at[1] - 22.0], "{opener}");
    }
}

/// `0x57b860` picks the first task force at the star, whoever's, and
/// nothing where only orbitals or system ships are.
#[test]
fn space_opens_on_the_first_task_force() {
    let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
    let star = StarId(3);
    assert_eq!(military::first_task_force(&state, star), None);
    let force = |id, owner, at| moo3_sim::fleet::TaskForce {
        id: moo3_core::TaskForceId(id),
        owner: EmpireId(owner),
        star: at,
        ..blank_force()
    };
    let mut gone = force(1, 1, star);
    gone.disbanded = true;
    state.fleets.task_forces = vec![
        gone,
        force(2, 1, StarId(4)),
        force(3, 2, star),
        force(4, 1, star),
    ]
    .into();
    let first = military::first_task_force(&state, star);
    assert_eq!(first, Some(ForcePick::Task(moo3_core::TaskForceId(3))));
}

fn blank_force() -> moo3_sim::fleet::TaskForce {
    moo3_sim::fleet::TaskForce {
        id: moo3_core::TaskForceId(0),
        owner: ME,
        name: String::new(),
        mission: 0,
        size: 0,
        stealth: 0,
        star: StarId(0),
        rings: Default::default(),
        travel: None,
        route: Vec::new(),
        colonize: None,
        disbanded: false,
        disbanding: false,
        scrapping: false,
        troops: Vec::new(),
        expedition: false,
        duty: None,
        last_star: None,
        blocked: false,
        fresh: false,
        strike_orbit: None,
        landings: Default::default(),
    }
}

/// What QA read off the original's MILITARY INFO of Achird I on the
/// turn-200 KLACKON save, SPACE picked.
#[test]
fn space_matches_the_original_on_the_turn_200_save() {
    let Some((state, me, names)) = ms::tests::turn_200() else {
        return;
    };
    let Some((_, _, layouts)) = desk() else {
        return;
    };
    let star = (0..state.galaxy.systems.len())
        .find(|s| ms::planet_name(&state, *s, 0).starts_with("Achird "))
        .unwrap();
    let planets = &state.galaxy.systems[star].as_ref().unwrap().planets;
    let g = Game {
        state: &state,
        names: &names,
        player: Some(me),
        star,
        orbit: planets[0].orbit,
        queued: &[],
        layouts: &layouts,
        pictures: None,
        shift: false,
        starved: &[],
    };
    assert_eq!(ms::planet_name(&state, star, 0), "Achird I");
    let mut screen = PlanetScreen::open(Opener::List);
    let press = |screen: &mut PlanetScreen, name: &str| {
        let layers = screen.layers(&g);
        let mut all = layers.iter().rev().flat_map(Layer::areas);
        let a = all.find(|a| a.name == name).unwrap();
        let q = [a.at[0] + a.size[0] / 2.0, a.at[1] + a.size[1] / 2.0];
        screen.press(&g, q, false, false)
    };
    press(&mut screen, "ToMlInf2");
    // The heading stands just over the panel: 22 above its top.
    let tops = |name: &str| {
        let layers = screen.layers(&g);
        let mut all = layers.iter().rev().flat_map(Layer::areas);
        all.find(|a| a.name == name).unwrap().at[1]
    };
    assert_eq!([tops("ToMlInf1"), tops("MiltInfo")], [32.0, 54.0]);
    press(&mut screen, "ToSpcFrR");
    let rows = |screen: &PlanetScreen| {
        let layers = screen.layers(&g);
        let mut lit = Vec::new();
        for part in layers.iter().flat_map(|l| &l.parts) {
            if let Extra::Row { view, .. } = &part.what {
                if view.fades.get("TFrcsTmp") == Some(&1.0) {
                    lit.push(view.texts["TFrcsTmp/@35,2"].clone());
                }
            }
        }
        lit
    };
    // The save spells it with two spaces.
    let name = "10  I.F. Det";
    assert_eq!(rows(&screen), [name]);
    let layers = screen.layers(&g);
    let forces = layers
        .iter()
        .find(|l| l.view.texts.contains_key("TFrcNmeR/EUINRect@43,0"))
        .unwrap();
    let words = ["TFrcNmeR", "NumPcktR", "NumEsctR", "NumCoreR", "TFrcDstR"]
        .map(|r| forces.view.texts[&format!("{r}/EUINRect@43,0")].as_str());
    assert_eq!(words, [name, "0", "0", "1", "None"]);
    assert!(!forces.view.pictures["ShipVoxR"].is_empty());
    assert!(!forces.view.buttons.contains_key(ms::DISBAND_SELECTED));
    // A second click on a row leaves it picked (`0x700430`).
    let &(act, ..) = forces
        .spots
        .iter()
        .find(|(act, ..)| matches!(act, Act::Force(ForcePick::Ship(_))))
        .unwrap();
    for _ in 0..2 {
        screen.act(&g, act, false, None);
        assert!(rows(&screen).is_empty());
    }
    assert!(matches!(
        press(&mut screen, ms::DISBAND_SELECTED),
        Some(Done::Stay)
    ));
    // An orbital's figures, as QA read them off the original: the hull's
    // size and the speed inside a system (`0x57adc5`, `0x57ae08`).
    let ships = &state.fleets.ships;
    let named = |name: &str| {
        let named = |s: &&moo3_sim::fleet::Ship| {
            let designs = state.empire(s.owner).map(|e| &e.designs);
            let d = designs.and_then(|d| d.get(usize::from(s.design)));
            !s.gone && s.star.0 as usize == star && d.is_some_and(|d| d.name == name)
        };
        ships.iter().find(named).unwrap().id
    };
    // The I.F. Det's Light Cruiser turns, though the layout has it still.
    let cruiser = named("StrLcrIF109");
    screen.act(&g, Act::Force(ForcePick::Ship(cruiser)), false, None);
    let layers = screen.layers(&g);
    let mut views = layers.iter().map(|l| &l.view);
    let ship = views.find(|v| v.models.contains_key("ShipVoxR")).unwrap();
    assert_eq!(ship.poses["ShipVoxR"].0, [0.0, 0.0, 40.0]);
    let orbital = named("OrbCruIF209");
    screen.act(&g, Act::Force(ForcePick::Ship(orbital)), false, None);
    let layers = screen.layers(&g);
    let mut views = layers.iter().map(|l| &l.view);
    let figures = views.find(|v| v.texts.contains_key("ShpStylR/EUINRect@43,0"));
    let words = ["ShipNmeR", "ShpStylR", "ShpSpedR"]
        .map(|r| figures.unwrap().texts[&format!("{r}/EUINRect@43,0")].as_str());
    assert_eq!(words, ["OrbCruIF209", "Cruiser", "168"]);
}

/// Achird I on the turn-200 KLACKON save, on its larger ECONOMICS panel;
/// `None` without the save.
fn achird(run: impl FnOnce(&mut Desk)) {
    let (Some((state, me, names)), Some((_, _, layouts))) = (ms::tests::turn_200(), desk()) else {
        return;
    };
    let star = (0..state.galaxy.systems.len())
        .find(|s| ms::planet_name(&state, *s, 0).starts_with("Achird "))
        .unwrap();
    let orbit = state.galaxy.systems[star].as_ref().unwrap().planets[0].orbit;
    let mut d = Desk::new(&state, (star, orbit), &layouts);
    d.me = me;
    d.names = names;
    d.press("ToPF2Btn");
    run(&mut d);
}

/// Production, Pollution, Expenses, Ending Bank and the planet's
/// Production Points.
fn money(d: &Desk) -> [String; 5] {
    let g = d.game();
    let info =
        ms::planet_info_content(g.state, g.player, g.names, g.star, g.orbit, g.queued).unwrap();
    let panel = d.view(1).texts;
    let said = |at: &str| panel[&format!("RevnuRct/@{at}#2")].clone();
    let points = info.view.texts["ProdPtsR/EUINRect@121,0"].clone();
    [
        said("17,108"),
        said("17,136"),
        said("39,171"),
        said("16,210"),
        points,
    ]
}

/// Production Points as the orders leave them.
fn money_points(d: &Desk) -> String {
    let p = economics::ordered(&d.game()).unwrap();
    moo3_sim::spending::planet_spending(d.state, &p)
        .1
        .to_string()
}

/// The shares the orders set.
fn shares_of(orders: &[Command]) -> Vec<(u8, u16)> {
    let share = |c: &Command| match c {
        Command::SetSpendingShare {
            category, share, ..
        } => Some((*category, *share)),
        _ => None,
    };
    orders.iter().filter_map(share).collect()
}

/// The figures of Achird I in QA's pictures of the original on turn 200:
/// as the save has it, and with the military slider in the middle.
const BEFORE: [&str; 5] = ["2681 AU", "3034 AU", "6870 AU", "108.4k AU", "1583"];
const AFTER: [&str; 5] = ["26959 AU", "32125 AU", "60.2k AU", "55.0k AU", "4421"];

/// An ordered share counts in the planet's figures before the turn is
/// played, in both panels and on the star system screen.
#[test]
fn an_ordered_share_changes_the_figures_on_turn_200() {
    achird(|d| {
        assert_eq!(money(d), BEFORE);
        let (star, orbit) = (d.game().star_id(), d.at.1);
        d.orders.push(Command::SetSpendingShare {
            star,
            orbit,
            category: 1,
            share: 512,
        });
        assert_eq!(money(d), AFTER);
        let g = d.game();
        let panel = system_panel(&g, crate::system_screen::ECONOMICS, [0.0; 2]).unwrap();
        assert_eq!(panel.words()["EndBankR#2"], AFTER[3]);
    });
}

/// QA's figures of the original, before and after the military slider is
/// dragged to the middle: 35 pixels.
#[test]
fn a_dragged_slider_changes_the_figures_as_the_originals_on_turn_200() {
    achird(|d| {
        assert_eq!(money(d), BEFORE);
        // 45 thousandths, which the original writes as 4%.
        assert_eq!(d.view(1).texts["MiltFndR"], "4%");
        d.slide(1, 35.0);
        assert_eq!(shares_of(&d.orders), [(1, 512)]);
        assert_eq!(d.view(1).texts["MiltFndR"], "51%");
        assert_eq!(money(d), AFTER);
        // Back again, the first figures. It is still the person's order, as
        // in the original: the slider was moved.
        d.slide(1, -35.0);
        assert_eq!(money(d), BEFORE);
        assert_eq!(shares_of(&d.orders), [(1, 45)]);
    });
}

/// The slider's arrows go a hundredth of the budget (`0x577bf0`), or an
/// AU while the panel shows AU.
#[test]
fn the_sliders_arrows_step_a_percent_or_an_au_on_turn_200() {
    achird(|d| {
        for percent in [5, 6, 7, 6, 5, 4] {
            let now: i32 = d.view(1).texts["MiltFndR"]
                .trim_end_matches('%')
                .parse()
                .unwrap();
            d.row(|a| a == Act::Funding(3, percent > now));
            assert_eq!(d.view(1).texts["MiltFndR"], format!("{percent}%"));
        }
        d.press("RBtnR002");
        let au = |d: &Desk| {
            let g = d.game();
            let p = economics::ordered(&g).unwrap();
            d.screen.funds(&g, &p).money[1]
        };
        let now = au(d);
        for n in 1..=3 {
            d.row(|a| a == Act::Funding(3, true));
            assert_eq!(au(d), now + n);
        }
        assert_eq!(d.view(1).texts["MiltFndR"], "5k AU");
    });
}

/// Production and Research Points stand as they were while the larger
/// ECONOMICS is open, and are worked out again as it closes by itself
/// (`0x5782c0`).
#[test]
fn the_points_wait_until_economics_is_folded_on_turn_200() {
    achird(|d| {
        let before = shown_points(d);
        assert_eq!(before[0], BEFORE[4]);
        d.slide(1, 35.0);
        d.slide(5, 10.0);
        assert_eq!(shown_points(d), before, "while it is open");
        assert_ne!(money(d)[0], BEFORE[0], "its own figures follow");
        d.screen.show(None, false);
        let after = shown_points(d);
        assert!(after[0] != before[0] && after[1] != before[1]);
        assert_eq!(after[0], money_points(d));
        // Opened again, it holds the new ones.
        d.screen.show(Some(Panel::Economics), false);
        d.slide(1, -20.0);
        assert_eq!(shown_points(d), after);
    });
}

/// Another panel folds the larger ECONOMICS too, but the screen is then a
/// still picture under it (`0x571f00`), so the new figures find no place
/// (`0x5782c0`): the old ones stay when that panel closes, until ECONOMICS
/// is opened and closed by itself. QA saw 234 Research Points stay so.
#[test]
fn the_points_stay_old_when_another_panel_folds_economics_on_turn_200() {
    achird(|d| {
        let before = shown_points(d);
        d.slide(1, 35.0);
        d.slide(5, 10.0);
        d.press("ToMlInf2");
        assert_eq!(d.screen.panel, Some(Panel::Military));
        assert_eq!(shown_points(d), before, "under MILITARY INFO");
        d.screen.show(Some(Panel::Environment), false);
        assert_eq!(shown_points(d), before, "under a third panel");
        d.screen.show(None, false);
        assert_eq!(shown_points(d), before, "all closed");
        d.screen.show(Some(Panel::Economics), false);
        assert_eq!(shown_points(d), before, "ECONOMICS again");
        d.screen.show(None, false);
        assert_eq!(shown_points(d)[0], money_points(d));
        assert_ne!(shown_points(d)[1], before[1]);
    });
}

/// In 1.3 another panel lets the old points go as well.
#[test]
fn in_1_3_the_points_go_whatever_folds_economics() {
    let kept = |newer, to| {
        let mut screen = PlanetScreen {
            panel: Some(Panel::Economics),
            points: Some((1, [7, 8])),
            ..Default::default()
        };
        screen.show(to, newer);
        screen.points.is_some()
    };
    let other = Some(Panel::Military);
    assert_eq!([false, true].map(|newer| kept(newer, other)), [true, false]);
    assert_eq!([false, true].map(|newer| kept(newer, None)), [false; 2]);
}

/// Production and Research Points as the screen shows them.
fn shown_points(d: &Desk) -> [String; 2] {
    let t = d.view(0).texts;
    ["ProdPtsR", "RsrcPtsR"].map(|r| t[&format!("{r}/EUINRect@121,0")].clone())
}

/// The AU view is the player's until they change it (`0x958fd0`): on
/// another planet, and on the screen opened again.
#[test]
fn the_au_view_is_kept_when_the_screen_opens_again() {
    let mut screen = PlanetScreen::open(Opener::List);
    screen.by_money = true;
    screen.moved();
    assert!(screen.by_money);
    let shows = crate::sitrep::Shows::Queue(1);
    let again = PlanetScreen::open_at(Opener::System, shows).viewed_as(&screen);
    assert!(again.by_money);
    assert_eq!((again.opener, again.queue), (Opener::System, Some(1)));
    assert!(
        !PlanetScreen::open(Opener::List)
            .viewed_as(&PlanetScreen::default())
            .by_money
    );
}

/// QA's figures of the original's held bar, the pointer at 235,353 and the
/// slider at 4%: 11% after a click, 44% after a second, and 71%, where the
/// thumb is under the pointer, from a second and a half on. The port's
/// passes here are 200 ms apart, as on QA's software-drawn copy.
#[test]
fn a_held_bar_moves_as_the_originals_on_turn_200() {
    use std::time::{Duration, Instant};
    let ms = Duration::from_millis;
    achird(|d| {
        let opened = d.screen.clone();
        for (held, percent) in [(150, "11%"), (1000, "44%"), (1500, "71%"), (3000, "71%")] {
            d.screen = opened.clone();
            d.orders.clear();
            let q = [237.0, 353.0];
            let mut screen = d.screen.clone();
            let done = screen.press(&d.game(), q, false, false).unwrap();
            d.screen = screen;
            d.give(&done);
            let start = Instant::now();
            let mut next = start + ms(d.screen.repeats(true).unwrap());
            let step = ms(d.screen.repeats(false).unwrap());
            // The last pass is as the button is let go.
            for at in (200..held).step_by(200).chain([held]) {
                let (due, then) = crate::held::steps_due(next, start + ms(at), step);
                next = then;
                for _ in 0..due {
                    let mut screen = d.screen.clone();
                    let done = screen.again(&d.game(), q);
                    d.screen = screen;
                    d.give(&done);
                }
            }
            assert_eq!(d.view(1).texts["MiltFndR"], percent, "{held} ms");
        }
    });
}

/// A share ordered on the sliders is the planet's own once the turn is
/// played, and the turn spends by it.
#[test]
fn an_ordered_share_is_spent_and_kept_when_the_turn_is_played() {
    achird(|d| {
        let by_dice = |commands: Vec<Command>, dice: u64| {
            let mut state = d.state.clone();
            state.seed = state.seed.wrapping_add(dice);
            let r = state.advance(&[CommandBuffer {
                issuer: Issuer::Empire(d.me),
                turn: state.turn,
                commands,
            }]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
            state
        };
        let share = |s: &GameState| ms::planet_at(s, d.at.0, d.at.1).unwrap().budget.shares[1];
        let military = |s: &GameState| {
            let p = ms::planet_at(s, d.at.0, d.at.1).unwrap();
            moo3_sim::spending::funding(s, p, &p.budget.shares).money[1]
        };
        let without = by_dice(Vec::new(), 0);
        let mut desk = Desk::new(d.state, d.at, d.layouts);
        desk.me = d.me;
        desk.press("ToPF2Btn");
        desk.slide(moo3_sim::spending::MILITARY, 35.0);
        assert!(share(&without) < 100);
        // The original opens turn 201 with 55.5k in the bank and 3777
        // Production Points. The dice move both a little, 55.5k or 55.6k and
        // 3775 to 3781 over 24 of them, so one throw is to give the two
        // together: 5 of those 24 do. The share holds on every throw.
        let same = (0..40).any(|dice| {
            let state = by_dice(desk.orders.clone(), dice * 7919);
            assert_eq!(share(&state), 512, "dice {dice}");
            assert!(military(&state) > 5 * military(&without), "dice {dice}");
            let mut after = Desk::new(&state, d.at, d.layouts);
            after.me = d.me;
            after.press("ToPF2Btn");
            let bank = after.view(1).texts["RevnuRct/@16,194#2"].clone();
            bank == "55.5k AU" && money(&after)[4] == "3777"
        });
        assert!(same, "no dice give 55.5k AU and 3777 together");
    });
}

/// The Planets list's turns left go by the shares ordered.
#[test]
fn the_planets_list_counts_turns_by_an_ordered_share() {
    achird(|d| {
        let first = |d: &Desk, queued: &[Command]| {
            let mut line = ms::planet_line(d.state, d.me, &d.names, d.at, [0, 0]).unwrap();
            ms::order_planet_line(&mut line, d.state, &d.names, queued);
            line.details_view.texts["@7,22"].clone()
        };
        let turns = |words: String| {
            let n = words.rsplit(", ").next().unwrap().split(' ').next();
            n.unwrap().parse::<i64>().unwrap()
        };
        let before = turns(first(d, &[]));
        d.slide(moo3_sim::spending::MILITARY, 35.0);
        let after = turns(first(d, &d.orders));
        assert!(after < before, "{before} then {after}");
    });
}

/// A tax arrow moves the rate in the box; Tax Income, Income and Ending Bank
/// keep to the rate in force until the screen goes to another planet or
/// opens again (`0x577010`, `0x578ba0`).
#[test]
fn a_moved_tax_rate_counts_once_the_planet_is_left_on_turn_200() {
    achird(|d| {
        let said = |d: &Desk, layer: usize, at: &str| d.view(layer).texts[at].clone();
        let large = |d: &Desk| {
            ["17,39", "39,86", "16,210"].map(|at| said(d, 1, &format!("RevnuRct/@{at}#2")))
        };
        let small = |d: &Desk| {
            ["101,53", "101,98", "125,154"].map(|at| said(d, 0, &format!("RevnuRct/@{at}")))
        };
        let box_now = |d: &Desk| said(d, 1, "Outline/EUINRect@16,0");
        let (was, was_small, rate) = (large(d), small(d), box_now(d));
        for _ in 0..3 {
            d.press(ms::TAX_UP);
        }
        assert_ne!(box_now(d), rate);
        assert_eq!((large(d), small(d)), (was.clone(), was_small.clone()));
        // The other panels show the same.
        d.screen.show(None, false);
        assert_eq!(small(d), was_small);
        d.screen.show(Some(Panel::Economics), false);
        // Another planet and back.
        d.screen.moved();
        assert_ne!(large(d), was);
        assert_ne!(small(d), was_small);
        let raised = large(d);
        // An arrow now starts from what was ordered.
        d.press(ms::TAX_DOWN);
        assert_eq!(large(d), raised);
    });
}

/// Each kind of area's figures as the original's list has them, from left to
/// right.
#[test]
fn an_areas_figures_stand_in_the_originals_order() {
    use moo3_sim::economy::{AreaFigures, AreaKind};
    let f = |hundredths| Fixed::from_ratio(hundredths, 100).unwrap();
    let words = |kind, m: &AreaFigures| {
        let made = super::structures::makes(kind, m, 13);
        let words: Vec<String> = made.into_iter().map(|(_, w)| w).collect();
        words.join(" ")
    };
    let m = AreaFigures {
        made: f(8058),
        minerals: f(2579),
        food: f(200),
        infrastructure: f(29),
        calm: f(495),
    };
    assert_eq!(words(AreaKind::Industry, &m), "+81 -26 -2");
    let m = AreaFigures {
        food: Fixed::ZERO,
        ..m
    };
    assert_eq!(words(AreaKind::Industry, &m), "+81 -26");
    assert_eq!(words(AreaKind::Government, &m), "+29% -13");
    assert_eq!(words(AreaKind::Farm, &m), "+81");
    assert_eq!(words(AreaKind::Recreation, &m), " -13");
    let nothing = AreaFigures::default();
    assert_eq!(words(AreaKind::Industry, &nothing), "");
    assert_eq!(words(AreaKind::Mine, &nothing), "+0");
}

/// PLANETARY INFRASTRUCTURE on Voross III of the turn 200 save, as the
/// original shows it just loaded (QA's pictures, 2026-12-25).
#[test]
fn voross_iii_shows_what_the_original_does() {
    use moo3_sim::economy::shown_calm;
    let Some((state, me, _)) = crate::main_screen::tests::turn_200() else {
        return;
    };
    let words = |state: &GameState| -> Vec<String> {
        let star = state.galaxy.names.iter().position(|n| n == "Voross");
        let system = state.galaxy.systems[star.unwrap()].as_ref().unwrap();
        let of = |p: &&Planet| p.owner == Some(me) && p.orbit == 3;
        let p = system.planets.iter().find(of).unwrap();
        let regions = p.body.regions.iter();
        let line = |r: &moo3_sim::system::Region| {
            let areas = r.areas.0.iter().zip(&r.kept);
            let areas = areas.filter_map(|(a, k)| Some(((*a)?, k)));
            let made = areas.flat_map(|(a, k)| super::structures::makes(a, k, shown_calm(p, a)));
            made.map(|(_, w)| w).collect::<Vec<_>>().join(" ")
        };
        regions.map(line).collect()
    };
    let loaded = words(&state);
    assert_eq!(
        loaded,
        [
            "+78 +117 +426",
            "+89 +107 +399",
            "+27 +27 +365",
            "+81 -26 +7% -13 +361",
            "+89 +89 +328",
            "+81 -26 +29% -13 +298",
        ]
    );
    // A turn on nothing counts twice: +10% and +31%, 15 off the unrest. The
    // rest moves with the labourers and the people.
    let next = words(&play(&state, Vec::new()));
    println!("{next:?}");
    assert!(next[3].contains("+10% -15"), "{}", next[3]);
    assert!(next[5].contains("+31% -15"), "{}", next[5]);
}

/// The Planetology Complex (`PlanetCmp`, nine letters, kept as `PlanetCm`)
/// has its name, picture and words in the build list, and once built it
/// stands and brings its cleaning, by the same tag.
#[test]
fn a_building_with_a_long_id_is_named_and_works() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let install = moo3_data::Install::from_env().unwrap().unwrap();
    let tree = moo3_data::rules::tech::load(&install.rules().unwrap()).unwrap();
    let strings = install.strings("English").unwrap();
    let tag = moo3_sim::modifiers::Tag::new("PlanetCmp");
    let home = state.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.buildings.retain(|b| *b != tag);
    let mut item = moo3_sim::shipyard::BuildItem::new(0, 1, Fixed::ONE, Fixed::ZERO, Fixed::ONE);
    (item.cost, item.progress, item.turns) = (100, 99, 1);
    item.building = Some((tag, 0x0300_0000));
    p.planet_queue = vec![item];
    p.budget.balance = 5000;
    let mut d = Desk::new(&state, at, &layouts);
    d.names = Names::from_tech(&tree).with_strings(&strings);
    d.screen.show_queue(1);
    d.row(|a| a == Act::Entry(0));
    let v = d.view(2);
    assert_eq!(v.texts["BldItem0"], "Planetology Complex");
    let words = &v.texts["IDescLst"];
    assert!(words.starts_with("The Planetology Complex is"), "{words}");
    let large = ms::tech_pictures(&d.names, "PlanetCmp").unwrap()[1].clone();
    assert_eq!(v.pictures["IBmapRct"], large);
    // The turn after it is done, half as much again is cleaned for the money.
    let two_turns = |state: &GameState| {
        let after = play(&play(state, Vec::new()), Vec::new());
        let home = after.galaxy.systems[at.0].as_ref().unwrap();
        let p = home.planets.iter().find(|p| p.orbit == at.1).unwrap();
        (p.buildings.contains(&tag), p.budget.pollution.cleaning)
    };
    let (stands, with) = two_turns(&state);
    let mut without = state.clone();
    let home = without.galaxy.systems[at.0].as_mut().unwrap();
    let p = home.planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    p.planet_queue.clear();
    let (none, plain) = two_turns(&without);
    assert_eq!((stands, none), (true, false));
    assert_eq!(Some(with - plain), Fixed::from_ratio(1, 2));
}

/// A queued spaceport stands among PLANETARY's improvements, though it names
/// its region: no place of the region's shows it. An economy area does not.
#[test]
fn a_queued_spaceport_is_listed_as_planetary() {
    let Some((mut state, at, layouts)) = desk() else {
        return;
    };
    let planets = &mut state.galaxy.systems[at.0].as_mut().unwrap().planets;
    let p = planets.iter_mut().find(|p| p.orbit == at.1).unwrap();
    let area = |kind: AreaKind| moo3_sim::shipyard::BuildItem {
        design: kind.code().into(),
        count: 1,
        cost: 174,
        min_turns: 2,
        turns: 0,
        progress: 0,
        building: None,
        troop: false,
        governor: true,
        region: Some(1),
        scrap: false,
    };
    p.improvement_queue = vec![area(AreaKind::Mine), area(AreaKind::Spaceport)];
    let mut d = Desk::new(&state, at, &layouts);
    d.press("PStrBtnR");
    let listed = d.acts().into_iter().filter_map(|a| match a {
        Act::Structure(structures::Line::Improvement(k)) => Some(k),
        _ => None,
    });
    assert_eq!(listed.collect::<Vec<_>>(), [1]);
}

/// The UNREST tab calls a cause by its tag's text: a people by its race's
/// name, a leader "Leader Effect", and by the tag what has no text.
#[test]
fn causes_of_unrest_have_the_originals_names() {
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    let install = moo3_data::Install::from_env().unwrap().unwrap();
    d.names.strings = install.strings("English").unwrap();
    let shown = ["HUMAN", "LEADER", "OppBad", "HighTax", "Piracy"];
    let shown = shown.map(|c| info::cause_name(&d.game(), c));
    let want = [
        "Human",
        "Leader Effect",
        "Oppressometer High",
        "HighTax",
        "Piracy",
    ];
    assert_eq!(shown, want);
}

/// The planet's picture and ENVIRONMENT's maps, which the screen draws
/// itself, keep the help the layouts give their rects.
#[test]
fn what_the_screen_draws_itself_has_its_help() {
    struct Blank;
    impl Painter for Blank {
        fn picture(&mut self, _: &str) -> Option<Image> {
            None
        }
        fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
            None
        }
    }
    let Some((state, at, layouts)) = desk() else {
        return;
    };
    let mut d = Desk::new(&state, at, &layouts);
    let key = |d: &Desk, at: [f32; 2]| {
        screen::begin_shown();
        let mut out = d.screen.pieces(&d.game(), &mut Blank);
        screen::transform(&mut out, 1.0, [0.0; 2]);
        screen::help_under(at).and_then(|h| h.key)
    };
    // Where QA rested the pointer on the original, at 800 by 600.
    assert_eq!(key(&d, [120.0, 250.0]).as_deref(), Some("HTPLUNIV"));
    assert_eq!(key(&d, [690.0, 450.0]).as_deref(), Some("HTPLENRC"));
    d.press("ToPlEnv2");
    assert_eq!(d.screen.panel, Some(Panel::Environment));
    assert_eq!(key(&d, [690.0, 240.0]).as_deref(), Some("HTPLENRC"));
    assert_eq!(key(&d, [690.0, 445.0]).as_deref(), Some("HTPLENRO"));
    // The planet and its figures are a still picture meanwhile.
    for at in [[120.0, 250.0], [300.0, 234.0]] {
        assert_eq!(key(&d, at), None, "{at:?}");
    }
    let text = moo3_data::Install::from_env().unwrap().unwrap();
    let text = text.strings("English").unwrap();
    assert!(["HTPLUNIV", "HTPLENRC", "HTPLENRO"]
        .iter()
        .all(|k| text.get(k).is_some()));
}
