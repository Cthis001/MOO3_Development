#![allow(clippy::unwrap_used, clippy::panic)]

use super::*;
use crate::main_screen::{new_design_view, set_design_box, CONFIRM_AT, SHIPYARDS};
use moo3_sim::designer::{count_of, total, total_of};

const ME: Option<EmpireId> = Some(EmpireId(1));

/// A new game with the install's rules and layouts; `None` without one.
fn desk() -> Option<(GameState, Layouts)> {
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
    Some((state, all))
}

struct Desk<'a> {
    state: &'a GameState,
    all: &'a Layouts,
    names: Names,
    nd: NewDesign,
}

impl Desk<'_> {
    fn press_at(&mut self, q: [f32; 2]) -> bool {
        self.press_with(q, false)
    }

    fn press_with(&mut self, q: [f32; 2], right: bool) -> bool {
        let design = find(self.all, SHIPYARDS).unwrap();
        let at = (design, [0.0, 0.0]);
        click(
            q,
            right,
            self.all,
            at,
            self.state,
            ME,
            &self.names,
            &mut self.nd,
        )
    }

    fn corner(&self) -> [f32; 2] {
        panel_at(find(self.all, SHIPYARDS).unwrap(), [0.0, 0.0]).unwrap()
    }

    /// Presses 5 pixels inside a control at `spot` of the panel.
    fn press(&mut self, spot: [f32; 2]) {
        let at = self.corner();
        assert!(self.press_at([at[0] + spot[0] + 5.0, at[1] + spot[1] + 5.0]));
    }

    /// Presses 5 pixels inside a control at `spot` of the WEAPONS tab.
    fn press_tab(&mut self, spot: [f32; 2]) {
        self.press([spot[0] + TAB_AT[0], spot[1] + TAB_AT[1]]);
    }

    fn button(&mut self, kind: usize) {
        let design = find(self.all, SHIPYARDS).unwrap();
        let (_, at) = button(design, [0.0, 0.0], kind).unwrap();
        assert!(self.press_at([at[0] + 5.0, at[1] + 5.0]));
    }

    fn panel(&self) -> &Panel {
        self.nd.panel.as_ref().unwrap()
    }

    fn catalog(&self) -> Catalog {
        let e = self.state.empire(EmpireId(1)).unwrap();
        main_screen::design_catalog(self.state, e).unwrap().0
    }

    fn items(&self) -> usize {
        self.nd.draft.as_ref().unwrap().design.items.len()
    }

    /// Picks line `line` of the open list.
    fn line(&mut self, line: usize) {
        let list = self
            .panel()
            .list(self.corner(), &self.catalog(), &self.names)
            .unwrap();
        let y = list.at[1] + list.size[1] * (line as f32 + 0.5);
        assert!(self.press_at([list.at[0] + 5.0, y]));
    }
}

fn new<'a>(state: &'a GameState, all: &'a Layouts) -> Desk<'a> {
    Desk {
        state,
        all,
        names: Names::default(),
        nd: NewDesign::default(),
    }
}

#[test]
fn the_buttons_open_and_shut_the_panels() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    for (kind, cancel) in CANCEL.into_iter().enumerate() {
        d.button(kind);
        assert_eq!(d.panel().kind, kind);
        // What it covers is greyed and its button lit.
        let (v, _) = new_design_view(&state, ME, &d.names, &d.nd).unwrap();
        for key in [main_screen::AUTO_BUILD, CONFIRM_AT, OTHER_TAB] {
            assert_eq!(v.buttons.get(key), Some(&3));
        }
        assert_eq!(v.buttons.get(PANEL_BUTTONS[kind]), Some(&2));
        let before = d.items();
        d.press(cancel);
        assert!(d.nd.panel.is_none());
        assert_eq!(d.items(), before);
    }
    d.button(0);
    d.button(1);
    assert_eq!(d.panel().kind, 1);
    d.button(1);
    assert!(d.nd.panel.is_none());
}

#[test]
fn direct_fire_goes_in_with_its_options() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    let before = {
        d.button(0);
        d.items()
    };
    assert_eq!(d.panel().tab, DIRECT);
    // Up twice, down once.
    d.press_tab([43.0, 132.0]);
    d.press_tab([43.0, 132.0]);
    assert_eq!(d.panel().counts[0], 3);
    d.press_tab([43.0, 145.0]);
    assert_eq!((d.panel().counts[0], d.panel().count), (2, 2));
    // The figures are for one weapon: cost, space, damage, range, recharge.
    let c = d.catalog();
    let figures = |d: &Desk| {
        let f = d.panel().figures(&c, &d.nd.chassis_options, &d.names);
        f.unwrap().lines
    };
    let lines = figures(&d);
    let titles: Vec<_> = lines.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Cost:",
            "Space Used:",
            "Max Damage:",
            "Max Range:",
            "Recharge:"
        ]
    );
    // The last mount of the list.
    d.press_tab([5.0, 83.0]);
    d.line(c.mounts.len() - 1);
    assert_eq!(d.panel().second, c.mounts.len() - 1);
    if c.mounts.len() > 1 {
        assert_ne!(figures(&d), lines);
    }
    d.press(CONFIRM[0]);
    assert!(d.nd.panel.is_none());
    assert_eq!((d.items(), d.nd.part_pick), (before + 1, 0));
    let draft = d.nd.draft.as_ref().unwrap();
    assert_eq!(count_of(&draft.design.items[1]), 2);
    // A new technology leaves HOW MANY? but adds one (`0x5070d0`).
    d.button(0);
    d.press_tab([43.0, 132.0]);
    d.press_tab([7.0, 30.0]);
    d.line(0);
    assert_eq!((d.panel().counts[0], d.panel().count), (2, 1));
    // A click beside an open list only closes it.
    d.press_tab([7.0, 30.0]);
    assert!(d.press_at([1.0, 1.0]));
    assert_eq!(d.panel().open, None);
    // The right button opens none.
    let at = d.corner();
    d.press_with([at[0] + TAB_AT[0] + 12.0, at[1] + TAB_AT[1] + 35.0], true);
    assert_eq!(d.panel().open, None);
}

#[test]
fn missiles_and_fighters_have_their_own_tabs() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    d.button(0);
    let c = d.catalog();
    d.press([12.0 + 175.0, 7.0]);
    assert_eq!(d.panel().tab, MISSILES);
    d.press_tab([117.0, 151.0]);
    d.press_tab([43.0, 151.0]);
    d.press_tab([43.0, 151.0]);
    assert_eq!(d.panel().counts, [3, 2]);
    let had = d.items();
    d.press(CONFIRM[0]);
    assert_eq!(d.items(), had + usize::from(!c.warheads.is_empty()));
    d.button(0);
    d.press([12.0, 7.0]);
    assert_eq!((d.panel().tab, d.panel().counts), (FIGHTERS, [1, 1]));
    let shut = |tab: usize| {
        let mut p = d.panel().clone();
        p.open_tab(tab, &Default::default());
        p.views(&c, &d.names)[0].colours.contains_key(DIRECT_WORDS)
    };
    assert_eq!([FIGHTERS, MISSILES, DIRECT].map(shut), [true, true, false]);
}

#[test]
fn a_chassis_option_stays_on_with_its_box_unticked() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    d.button(0);
    let mut p = d.panel().clone();
    let mut options = [Vec::new(), Vec::new()];
    p.open_tab(MISSILES, &Default::default());
    p.tick(4, Tick::Option(0), &mut options);
    p.tick(0, Tick::Mod(1), &mut options);
    assert_eq!(
        (options[MISSILES].clone(), p.mods.clone()),
        (vec![0], vec![1])
    );
    let c = d.catalog();
    // A technology clears the modifications alone.
    p.pick(0, 0, &c);
    assert!(p.mods.is_empty() && !p.ticks[0] && p.ticks[4]);
    p.open_tab(MISSILES, &Default::default());
    assert_eq!((p.ticks, options[MISSILES].len()), ([false; 8], 1));
    let HandPart::Rack { options: on, .. } = p.part(&c, &options) else {
        panic!()
    };
    assert_eq!(on, [0]);
}

#[test]
fn the_speed_box_stops_at_the_best_speed() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    d.button(1);
    let c = d.catalog();
    let most = d.panel().most(&c);
    assert!(most > 0);
    assert_eq!(d.panel().speed.text, most.to_string());
    d.press([150.0, 89.0]);
    assert!(d.panel().typing);
    let mut type_key = |k: Key| key(&k, &state, ME, &mut d.nd);
    type_key(Key::Text("9".into()));
    let panel = |nd: &NewDesign| nd.panel.clone().unwrap();
    assert_eq!(panel(&d.nd).speed.text, most.to_string());
    let mut type_key = |k: Key| key(&k, &state, ME, &mut d.nd);
    type_key(Key::Backspace);
    let wanted = most / 10;
    assert_eq!(panel(&d.nd).speed.text, wanted.to_string());
    d.press(CONFIRM[1]);
    let draft = d.nd.draft.as_ref().unwrap();
    assert_eq!(total_of(&draft.design, total::SPEED).round(), wanted);
    // Warp Engines.
    d.button(1);
    d.press([150.0, 20.0]);
    d.line(1);
    assert!(d.panel().warp);
    assert_eq!(d.panel().speed.text, d.panel().most(&c).to_string());
}

#[test]
fn defense_opens_on_the_designs_own_and_specials_on_the_first() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    d.button(2);
    let c = d.catalog();
    let own = d.nd.draft.as_ref().unwrap().design.armor_class;
    assert_eq!(place_of(&c.armors, &own), Some(d.panel().armor[0]));
    let can = d.panel().can_shield(&c);
    let views = d.panel().views(&c, &d.names);
    assert_eq!(views[0].checks["_shields/EUINRect"], can);
    assert_eq!(views[0].buttons.contains_key("_ddbot@44,107"), !can);
    // The last thickness, without shields.
    d.press([48.0, 117.0]);
    d.line(c.thicknesses.len() - 1);
    d.press([302.0, 149.0]);
    assert_eq!(d.panel().shielded, !can);
    d.press(CONFIRM[2]);
    let last = designer::base_of(&c.thicknesses.last().unwrap().item).unwrap();
    let draft = d.nd.draft.as_ref().unwrap();
    assert_eq!(draft.design.armor_thickness, last.application);
    d.button(3);
    assert_eq!(d.panel().special, 0);
    if c.specials.len() > 1 {
        d.press([LIST_AT[0], LIST_AT[1] + ROW[1]]);
        assert_eq!(d.panel().special, 1);
    }
}

#[test]
fn a_box_changes_the_design_in_place() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    d.button(0);
    d.press(CONFIRM[0]);
    let before = d.nd.draft.as_ref().unwrap().design.clone();
    let words = |nd: &NewDesign, key: &str| {
        let (v, _) = new_design_view(&state, ME, &Names::default(), nd).unwrap();
        v.texts[key].clone()
    };
    let (kind, room) = ("DetlRect/@9,58", main_screen::CAPACITY);
    let (old_kind, old_room) = (words(&d.nd, kind), words(&d.nd, room));
    let hull = usize::from(d.nd.hull == 0);
    set_design_box(0, hull, &state, ME, &mut d.nd);
    let now = &d.nd.draft.as_ref().unwrap().design;
    assert_eq!(
        (&now.name, now.items.len()),
        (&before.name, before.items.len())
    );
    assert_ne!(now.hull, before.hull);
    // The capacity follows at once, the details with the next full showing.
    assert_ne!(words(&d.nd, room), old_room);
    assert_eq!(words(&d.nd, kind), old_kind);
    d.button(0);
    d.press(CONFIRM[0]);
    assert_ne!(words(&d.nd, kind), old_kind);
    // The mission in words, in its box and the details.
    set_design_box(2, 0, &state, ME, &mut d.nd);
    d.button(0);
    d.press(CONFIRM[0]);
    assert_eq!(
        words(&d.nd, main_screen::DESIGN_BOXES[2]),
        "Long Range Attack"
    );
    assert!(words(&d.nd, kind).ends_with("Long Range Attack"));
    // An overfull design is red. CONFIRM DESIGN stays lit, and says so.
    let draft = d.nd.draft.as_mut().unwrap();
    draft.set_count(1, 999);
    assert!(total_of(&draft.design, total::USED) > total_of(&draft.design, total::CAPACITY));
    let (v, _) = new_design_view(&state, ME, &d.names, &d.nd).unwrap();
    assert_eq!(v.buttons.get(CONFIRM_AT), None);
    assert_eq!(v.colours[room], [255, 0, 0]);
    assert_eq!(
        main_screen::new_design_click(4, &state, ME, &mut d.nd),
        None
    );
    assert_eq!(d.nd.asks, Some(main_screen::DesignAsk::Invalid));
}

#[test]
fn a_panel_opened_from_another_leaves_confirm_design_grey() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    let grey = |nd: &NewDesign| {
        let (v, _) = new_design_view(&state, ME, &Names::default(), nd).unwrap();
        v.buttons.get(CONFIRM_AT) == Some(&3)
    };
    // One panel opened and shut lights it again.
    d.button(0);
    assert!(grey(&d.nd));
    d.press(CANCEL[0]);
    assert!(!grey(&d.nd));
    // Not so after a second one opened from the first.
    d.button(0);
    d.button(1);
    d.press(CANCEL[1]);
    assert!(d.nd.panel.is_none() && grey(&d.nd));
    d.button(2);
    d.press(CANCEL[2]);
    assert!(grey(&d.nd));
    // Nor by a box or a picked line, and it takes no press.
    set_design_box(2, 0, &state, ME, &mut d.nd);
    let line = main_screen::PartClick::Line(1);
    main_screen::new_design_parts(line, &state, ME, &mut d.nd);
    assert!(grey(&d.nd));
    let order = main_screen::new_design_click(4, &state, ME, &mut d.nd);
    assert_eq!((order, d.nd.asks), (None, None));
    // A panel's CONFIRM and AUTO-BUILD show the design whole.
    let mut other = d.nd.clone();
    main_screen::new_design_click(3, &state, ME, &mut other);
    assert!(!grey(&other));
    d.button(2);
    d.press(CONFIRM[2]);
    assert!(!grey(&d.nd));
}

#[test]
fn a_long_list_in_a_panel_scrolls() {
    use crate::dropdown::{self, SHOWN};
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    d.button(0);
    d.press_tab([7.0, 30.0]);
    let mut c = d.catalog();
    let one = c.weapons[0].clone();
    c.weapons.resize(SHOWN + 3, one);
    let list = || d.panel().list(d.corner(), &c, &d.names).unwrap();
    let first = |l: &Dropdown| l.line_at([l.at[0] + 5.0, l.at[1] + 5.0]);
    dropdown::begin();
    assert_eq!(first(&list()), Some(0));
    list().pictures(&mut dropdown::tests::Fake);
    assert!(dropdown::wheel(4));
    assert_eq!(first(&list()), Some(2));
}

/// The arrows of WEAPONS' counts repeat while held, with the pointer on
/// them, from 1 to 999, on each of its tabs.
#[test]
fn a_held_count_arrow_goes_on() {
    let Some((state, all)) = desk() else { return };
    let mut d = new(&state, &all);
    let design = find(&all, SHIPYARDS).unwrap();
    let on = |d: &Desk, q| on_held(q, &all, (design, [0.0, 0.0]), &d.nd);
    d.button(0);
    assert!(!holding(&d.nd));
    for (tab, which) in [(DIRECT, 0), (MISSILES, 0), (MISSILES, 1), (FIGHTERS, 0)] {
        d.nd.panel
            .as_mut()
            .unwrap()
            .open_tab(tab, &Default::default());
        let (spot, _) = d.panel().spinners()[which];
        let place = |arrow: [f32; 2]| [spot[0] + arrow[0], spot[1] + arrow[1]];
        let middle = |d: &Desk, arrow| {
            let (at, p) = (d.corner(), place(arrow));
            [0, 1].map(|i| at[i] + TAB_AT[i] + p[i] + 5.0)
        };
        let (up, down) = (middle(&d, ARROWS[0]), middle(&d, ARROWS[1]));
        d.press_tab(place(ARROWS[0]));
        assert_eq!(d.panel().counts[which], 2);
        assert!(holding(&d.nd) && on(&d, up) && !on(&d, down));
        for _ in 0..1100 {
            held_step(&mut d.nd);
        }
        assert_eq!(d.panel().counts[which], MOST);
        let_go(&mut d.nd);
        assert!(!holding(&d.nd) && !on(&d, up));
        held_step(&mut d.nd);
        d.press_tab(place(ARROWS[1]));
        assert_eq!(d.panel().counts[which], MOST - 1);
        assert!(on(&d, down));
        for _ in 0..1100 {
            held_step(&mut d.nd);
        }
        assert_eq!(d.panel().counts[which], 1);
    }
    // A press elsewhere holds nothing.
    d.press_tab([7.0, 30.0]);
    assert!(!holding(&d.nd));
}

/// The game with every technology known to the player.
fn with_all_known(mut state: GameState) -> GameState {
    use moo3_sim::projects::state::COMPLETE;
    let me = state.empires.iter_mut().find(|e| Some(e.id) == ME);
    for app in &mut me.unwrap().tech.apps {
        app.project.get_or_insert_default().state = COMPLETE;
    }
    state
}

impl Desk<'_> {
    /// The figures under STATISTICS.
    fn figures(&self) -> Option<Vec<String>> {
        let p = self.panel();
        let f = p.figures(&self.catalog(), &self.nd.chassis_options, &self.names)?;
        Some(f.lines.into_iter().map(|l| l.1).collect())
    }

    /// The figures of system drive `i`.
    fn of_engine(&self, i: usize) -> Option<Vec<String>> {
        let one = HandPart::Engine {
            engine: i,
            speed: Fixed::ZERO,
        };
        let lines =
            main_screen::part_lines(&self.names, &one.one(&self.catalog())?, self.nd.edition);
        let shown = lines.into_iter().filter(|l| FIGURES.contains(&l.0));
        Some(shown.map(|l| l.2).collect())
    }

    /// Picks the last of a list of `n` lines.
    fn last_line(&mut self, at: [f32; 2], n: usize) {
        self.press(at);
        self.line(n - 1);
    }
}

const TECHNOLOGY: [f32; 2] = [150.0, 55.0];

/// ENGINES opens on the first system drive without figures, whatever the
/// design has, until one is put in (`0x51b9e0`, `0x506ea0`).
#[test]
fn engines_open_on_the_first_without_figures() {
    let Some((state, all)) = desk() else { return };
    let state = with_all_known(state);
    let mut d = new(&state, &all);
    let c = d.catalog();
    let n = c.engines.len();
    assert!(n > 2 && c.warps.len() > 1);
    // The design's own is the best one.
    main_screen::start_design(&state, ME, &mut d.nd);
    let best = HandPart::Engine {
        engine: n - 1,
        speed: Fixed::from_int(1),
    };
    assert!(designer::add_by_hand(
        d.nd.draft.as_mut().unwrap(),
        &c,
        &best
    ));
    d.button(1);
    assert_eq!(d.panel().engine, 0);
    let first = designer::best_speed(&c.engines[0]).to_string();
    assert_eq!(d.panel().speed.text, first);
    assert_eq!(d.figures(), None);
    // Picking another writes its speed, but no figures yet.
    d.last_line(TECHNOLOGY, n);
    let most = designer::best_speed(&c.engines[n - 1]).to_string();
    assert_eq!(d.panel().speed.text, most);
    assert_eq!(d.figures(), None);
    // A warp drive has its figures always; none is left behind.
    d.press([150.0, 20.0]);
    d.line(1);
    assert!(d.figures().is_some());
    d.press([150.0, 20.0]);
    d.line(0);
    assert_eq!((d.panel().engine, d.figures()), (0, None));

    // Put in, it is what the panel opens on, with its figures.
    d.last_line(TECHNOLOGY, n);
    d.press(CONFIRM[1]);
    d.button(1);
    assert_eq!(d.panel().engine, n - 1);
    assert_eq!(d.figures(), d.of_engine(n - 1));
    // One too slow for that speed leaves the old figures there.
    d.press(TECHNOLOGY);
    d.line(0);
    assert_eq!(d.panel().engine, 0);
    assert_eq!(d.panel().speed.text, first);
    assert_eq!(d.figures(), d.of_engine(n - 1));
    assert_ne!(d.of_engine(0), d.of_engine(n - 1));
    // CANCEL does not make it the one the panel opens on.
    d.press(CANCEL[1]);
    d.button(1);
    assert_eq!(d.panel().engine, n - 1);
    d.press(CANCEL[1]);
    // Another design keeps the pick, not the figures.
    main_screen::seed_new_design(&state, ME, &mut d.nd);
    d.button(1);
    assert_eq!((d.panel().engine, d.figures()), (n - 1, None));
}

/// SELECT SHIELDS opens on the shield last put in, not the design's own
/// (`0x51beb0`); AUTO-BUILD puts its engine and shield in as CONFIRM does
/// (`0x504480`), also when its design does not show.
#[test]
fn shields_and_auto_build_are_remembered() {
    let Some((state, all)) = desk() else { return };
    let state = with_all_known(state);
    let mut d = new(&state, &all);
    let c = d.catalog();
    let (n, sizes) = (c.shields.len(), c.shield_sizes.len());
    assert!(n > 1 && sizes > 1);
    let shield = |tech, size| HandPart::Defense {
        armor: 0,
        thickness: 0,
        shield: Some((tech, size)),
    };
    main_screen::start_design(&state, ME, &mut d.nd);
    let draft = d.nd.draft.as_mut().unwrap();
    assert!(designer::add_by_hand(draft, &c, &shield(n - 1, sizes - 1)));
    d.button(2);
    assert_eq!(d.panel().shield, [0, 0]);
    let boxes = d.panel().boxes(&c, &d.names);
    let tech = boxes[2].at;
    d.press(tech);
    d.line(1);
    assert_eq!(d.panel().shield, [1, 0]);
    d.press(CONFIRM[2]);
    d.button(2);
    assert_eq!(d.panel().shield, [1, 0]);
    d.press(CANCEL[2]);

    for confirmed in [false, true] {
        d.nd = NewDesign::default();
        // A star ship with an engine, a warp drive and shields.
        let last = c.styles.len() - 1;
        set_design_box(1, last, &state, ME, &mut d.nd);
        d.nd.confirmed = confirmed;
        main_screen::new_design_click(3, &state, ME, &mut d.nd);
        assert_eq!(d.nd.name.field.text.is_empty(), confirmed);
        let kept = d.nd.last_parts.clone();
        assert_eq!(kept.engine, Some(c.engines.len() - 1));
        assert_eq!(kept.warp, Some(c.warps.len() - 1));
        assert!(kept.speed.is_some());
        d.nd.confirmed = false;
        d.button(1);
        assert_eq!(d.panel().engine, c.engines.len() - 1);
        assert_eq!(d.figures(), d.of_engine(c.engines.len() - 1));
    }
}

/// The strut's picture is 50 wide and its place 42: both ends stay whole.
#[test]
fn a_strut_leaves_out_its_middle() {
    let mut image = crate::image::Image::new(50, 1);
    for x in [3, 38] {
        image.rgba[x * 4] = 255;
    }
    let parts = unsqueezed(Placed::nine_slice(&image, [100.0, 0.0], [42.0, 1.0]));
    let mut lit = Vec::new();
    for p in &parts {
        assert_eq!(p.image.width as f32, p.size[0]);
        for (x, c) in p.image.rgba.chunks(4).enumerate() {
            if c[0] == 255 {
                lit.push(p.at[0] as usize + x);
            }
        }
    }
    assert_eq!(lit, [103, 130]);
}
