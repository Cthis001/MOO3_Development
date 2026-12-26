//! The foreign office's FOREIGN MATRIX tab (`0x437380`): the empire in the
//! middle, picked from Select Empire, with those in contact with it round
//! it; the names Show Empires That lists; and the box an empire's cell
//! opens on what it has with the one in the middle (`FO_DiplomaticInfo`,
//! `0x435d90`). See docs/reverse-engineering/ui-layouts.md, "The foreign
//! matrix".

use moo3_core::EmpireId;
use moo3_data::layout::Layout;
use moo3_sim::diplomacy::{self as d, Relation, Stance};
use moo3_sim::GameState;

use crate::diplomacy_screen::{flag, Layouts};
use crate::dropdown::{self, Dropdown, Item};
use crate::image::{Image, Placed};
use crate::main_screen::{
    listed, race_code, relation_colour, relation_level, senate_tab_open, worded, Names,
    SENATE_BUTTON,
};
use crate::screen::{self, Area, Painter, TextStyle, View};
use crate::scroll_bar::Bar;

/// The box's layout, and the names in it the game fills or reads.
pub const INFO: &str = "FO_DiplomaticInfo";
const INFO_BOX: &str = "DipInfoR";
const INFO_STACK: &str = "RelatnsR";
const INFO_ROW: &str = "RelTpTmp";
const INFO_METERS: &str = "RelMtrsR";
const INFO_CLOSE: &str = "CloseRct";
const ARROW: &str = "pic_relationsarrow";

/// Around the matrix: the black panel, the drop-downs, the list and the
/// two buttons.
const PANEL: &str = "MatrxRct";
const CENTRE: &str = "CntRaceR";
const PICK_BOX: &str = "MatrxCnR";
const SHOW_BOX: &str = "ShowCvDR";
const LIST_BOX: &str = "CvLstRct";
const LIST: &str = "CvLstLst";
const NEXT: &str = "NxtRcesR";
const PREVIOUS: &str = "PrvRcesR";

/// How many empires fit round the one in the middle.
const CELLS: usize = 16;

/// The gap between the box's rows (`AUTOSTCK`).
const ROW_GAP: f32 = 5.0;

/// The names' lift in the cells: `0x4368f0` sets the text's drop to -4.
const NAME_LIFT: f32 = -4.0;

/// `FODRCS00` to `05`.
const CRITERIA: [&str; 6] = [
    "I have an alliance with",
    "I have a non-aggression pact with",
    "I have a trade agreement with",
    "I have diplomatic contact with",
    "I have enforced peace with",
    "I am at war with",
];

/// `MTXRL`, `BRDRP`, `MTXTA` and `MTXTR`.
const RELATIONSHIPS: [&str; 6] = [
    "Alliance",
    "Non-Aggression Pact",
    "Trade Agreement",
    "Diplomatic Channels",
    "Enforced Peace",
    "At War",
];
const FRONTS: [&str; 5] = [
    "Quiet Front",
    "Defensive Front",
    "Total War",
    "Total War",
    "Unknown Opponent",
];
const TRADES: [&str; 5] = [
    "Economic",
    "Intelligence",
    "Open Border Trade",
    "Research",
    "Unknown Trade Agreement",
];
const TREATIES: [&str; 4] = [
    "Non-aggression Pact",
    "Defensive Alliance",
    "Military Alliance",
    "Unknown Treaty Type",
];

/// Which drop-down is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Empire,
    Criterion,
}

/// What is picked and open on the tab.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matrix {
    /// The empire in the middle, the player's own until one is picked
    /// (`0x8f5a88`).
    centre: Option<EmpireId>,
    /// The empires past the first sixteen show (`0x9581b5`).
    later: bool,
    /// The line of Show Empires That.
    criterion: usize,
    /// Where its list's bar is.
    bar: Bar,
    menu: Option<Menu>,
    /// The empire whose box is open (`0x9d9428`).
    info: Option<EmpireId>,
}

/// The game the tab shows.
#[derive(Clone, Copy)]
pub struct Game<'a> {
    pub state: &'a GameState,
    pub names: &'a Names,
    /// The player's empire.
    pub me: EmpireId,
}

impl Game<'_> {
    fn name(&self, e: EmpireId) -> String {
        let e = self.state.empire(e);
        e.map(|e| e.name.clone()).unwrap_or_default()
    }

    fn relation(&self, a: EmpireId, b: EmpireId) -> Option<&Relation> {
        self.state.diplomacy.relation(a, b)
    }

    /// Those in contact with `e`, by their ids.
    fn contacts(&self, e: EmpireId) -> Vec<(EmpireId, &Relation)> {
        let all = self.state.empires.iter().filter(|o| o.id != e);
        all.filter_map(|o| Some((o.id, self.relation(e, o.id)?)))
            .filter(|(_, r)| r.contact > 0)
            .collect()
    }

    /// Select Empire's lines: the player and its contacts, by their ids.
    fn choices(&self) -> Vec<EmpireId> {
        let met = |e: EmpireId| self.relation(self.me, e).is_some_and(|r| r.contact > 0);
        let all = self.state.empires.iter().map(|e| e.id);
        all.filter(|e| *e == self.me || met(*e)).collect()
    }

    /// The empires line `criterion` of Show Empires That names
    /// (`0x42f350`): always the player's own relations, whoever is in the
    /// middle. A war counts only when it was declared; one that began with
    /// an attack has a red line but is not named.
    fn meeting(&self, criterion: usize) -> Vec<String> {
        let mut out = Vec::new();
        for (e, r) in self.contacts(self.me) {
            let treaty = r.treaty.as_ref().map(|t| t.kind);
            let shows = match criterion {
                0 => matches!(treaty, Some(d::DEFENSIVE_ALLIANCE | d::FULL_ALLIANCE)),
                1 => treaty == Some(d::NON_AGGRESSION_PACT),
                2 => !r.trade.is_empty(),
                3 => true,
                // The original looks for an agreement of this kind, and
                // there is none, so its list is always empty.
                4 => r.stance == Stance::EnforcedPeace,
                _ => r.war_declaration.is_some(),
            };
            if shows {
                out.push(self.name(e));
            }
        }
        out
    }

    /// The box's rows on what `centre` has with `other`: a relationship and
    /// the lines under it. Here too only a declared war shows.
    fn rows(&self, centre: EmpireId, other: EmpireId) -> Vec<(String, Vec<String>)> {
        let kind = |n| listed(self.names, "MTXRL", n, &RELATIONSHIPS);
        let mut rows = Vec::new();
        if let Some(r) = self.relation(centre, other) {
            if r.war_declaration.is_some() {
                let front = r.side(centre).map_or(d::NO_POLICY, |s| s.border_policy);
                let front = listed(self.names, "BRDRP", usize::from(front), &FRONTS);
                rows.push((kind(5), vec![front]));
            }
            if !r.trade.is_empty() {
                let line = |kind| match kind {
                    d::ECONOMIC_TRADE => 0,
                    d::INTELLIGENCE_TRADE => 1,
                    d::OPEN_BORDER_TRADE => 2,
                    d::RESEARCH_TRADE => 3,
                    _ => 4,
                };
                let lines = r.trade.iter().map(|m| line(m.kind));
                let lines = lines.map(|n| listed(self.names, "MTXTA", n, &TRADES));
                rows.push((kind(2), lines.collect()));
            }
            if let Some(t) = &r.treaty {
                let line = match t.kind {
                    d::NON_AGGRESSION_PACT => 0,
                    d::DEFENSIVE_ALLIANCE => 1,
                    d::FULL_ALLIANCE => 2,
                    _ => 3,
                };
                // An alliance too stands under the pact's name.
                let line = listed(self.names, "MTXTR", line, &TREATIES);
                rows.push((kind(1), vec![line]));
            }
        }
        if rows.is_empty() {
            rows.push((kind(3), Vec::new()));
        }
        rows
    }
}

impl Matrix {
    /// The foreign office opens: the player in the middle again
    /// (`0x43bb50`).
    pub fn open(&mut self) {
        *self = Self::default();
    }

    /// The tab is chosen: nothing open on it, the first line of Show
    /// Empires That. The empire in the middle stays (`0x437380`).
    pub fn chosen(&mut self) {
        *self = Self {
            centre: self.centre,
            ..Self::default()
        };
    }

    fn centre(&self, game: &Game<'_>) -> EmpireId {
        let known = game.choices();
        self.centre.filter(|e| known.contains(e)).unwrap_or(game.me)
    }

    /// The empires in the cells.
    fn cells<'a>(&self, game: &'a Game<'_>) -> Vec<(EmpireId, &'a Relation)> {
        let from = if self.later { CELLS } else { 0 };
        let all = game.contacts(self.centre(game));
        all.into_iter().skip(from).take(CELLS).collect()
    }

    /// The empire whose box is open, while it is in a cell.
    fn opened(&self, game: &Game<'_>) -> Option<EmpireId> {
        let info = self.info?;
        let cells = self.cells(game);
        cells.iter().any(|(e, _)| *e == info).then_some(info)
    }

    /// Fills the screen's view (`0x436f00`, `0x4368f0`, `0x436d00`).
    pub fn fill(&self, game: &Game<'_>, view: &mut View) {
        let centre = self.centre(game);
        if !senate_tab_open(game.state, game.me) {
            view.buttons.insert(SENATE_BUTTON.into(), 3);
        }
        view.texts.insert("EmpNameR".into(), game.name(centre));
        if let Some(c) = race_code(game.state, centre) {
            view.pictures
                .insert("RacePicR".into(), format!("pic_mtx_{c}_lg"));
        }
        // The legend's lines in their relations' colours.
        for level in 0..RELATIONSHIPS.len() {
            view.tints
                .insert(format!("FoMtrxL{level}"), relation_colour(level));
        }
        view.texts.insert(PICK_BOX.into(), game.name(centre));
        let criterion = self.criterion.min(CRITERIA.len() - 1);
        view.texts
            .insert(SHOW_BOX.into(), self.criteria(game).swap_remove(criterion));
        view.texts
            .insert(LIST.into(), game.meeting(criterion).join("/p"));
        view.scroll.insert(LIST.into(), self.bar);
        view.bare.push(LIST.into());
        if self.later || game.contacts(centre).len() <= CELLS {
            view.buttons.insert(NEXT.into(), 3);
        }
        if !self.later {
            view.buttons.insert(PREVIOUS.into(), 3);
        }
        let opened = self.opened(game);
        if opened.is_some() {
            // Neither opens while a box is up.
            view.buttons.insert(PICK_BOX.into(), 3);
            view.buttons.insert(SHOW_BOX.into(), 3);
        }
        let cells = self.cells(game);
        for (n, (other, r)) in cells.iter().enumerate() {
            // The cell names the empire (`EmpNameT`); its relation shows
            // in its line's colour. The n-th line runs from the middle to
            // the n-th cell.
            let cell = cell_name(n);
            view.texts.insert(cell.clone(), game.name(*other));
            view.nudge.insert(cell.clone(), [0.0, NAME_LIFT]);
            if let Some(c) = race_code(game.state, *other) {
                view.pictures
                    .insert(cell.clone(), format!("pic_mtx_{c}_sm"));
            }
            if opened == Some(*other) {
                view.buttons.insert(cell.clone(), 2);
                view.colours.insert(cell, [255; 3]);
            }
            let colour = relation_colour(relation_level(r));
            view.tints.insert(format!("RelLineR#{}", n + 1), colour);
        }
        for n in cells.len()..CELLS {
            view.hide.push(cell_name(n));
            view.hide.push(format!("RelLineR#{}", n + 1));
        }
    }

    fn criteria(&self, game: &Game<'_>) -> Vec<String> {
        let words = |(n, or): (usize, &&str)| worded(game.names, &format!("FODRCS{n:02}"), or);
        CRITERIA.iter().enumerate().map(words).collect()
    }

    /// The open drop-down's list.
    fn list(&self, game: &Game<'_>, areas: &[Area]) -> Option<Dropdown> {
        let (name, lines, picked) = match self.menu? {
            Menu::Empire => {
                let all = game.choices();
                let centre = self.centre(game);
                let picked = all.iter().position(|e| *e == centre).unwrap_or(0);
                let lines = all.into_iter().map(|e| game.name(e)).collect();
                (PICK_BOX, lines, picked)
            }
            Menu::Criterion => (SHOW_BOX, self.criteria(game), self.criterion),
        };
        let area = named(areas, name)?;
        let items = lines.into_iter().map(Item::from).collect();
        Some(Dropdown::open(area.at, area.size, items, picked))
    }

    /// Where the open box goes: right of its cell, a pixel over it, and no
    /// lower than the black panel's foot.
    fn info_at(&self, game: &Game<'_>, areas: &[Area], info: &Layout) -> Option<[f32; 2]> {
        let opened = self.opened(game)?;
        let cells = self.cells(game);
        let n = cells.iter().position(|(e, _)| *e == opened)?;
        let cell = named(areas, &cell_name(n))?;
        let panel = named(areas, PANEL)?;
        let own = screen::areas(info, [0.0, 0.0], &View::default());
        let tall = named(&own, INFO_BOX)?.size[1];
        Some([
            cell.at[0] + cell.size[0] - 1.0,
            cell.at[1].min(panel.at[1] + panel.size[1] - tall),
        ])
    }

    /// Closes the open list; whether one was.
    pub fn close_list(&mut self) -> bool {
        self.menu.take().is_some()
    }

    /// A press at `q` with the screen `layout` at `origin`: whether it was
    /// for the tab.
    pub fn press(
        &mut self,
        game: &Game<'_>,
        layouts: &Layouts,
        (layout, origin): (&Layout, [f32; 2]),
        q: [f32; 2],
        right: bool,
    ) -> bool {
        let mut view = View::default();
        self.fill(game, &mut view);
        let areas = screen::areas(layout, origin, &view);
        if self.menu.is_some() {
            let line = self.list(game, &areas).and_then(|l| l.line_at(q));
            let menu = self.menu.take();
            screen::set_pressed(dropdown::CLOSE);
            match (menu, line) {
                (Some(Menu::Empire), Some(line)) => {
                    self.centre = game.choices().get(line).copied();
                    self.later = false;
                }
                (Some(Menu::Criterion), Some(line)) => {
                    self.criterion = line;
                    self.bar = Bar::default();
                }
                _ => {}
            }
            return true;
        }
        let info = layouts.get(&INFO.to_ascii_lowercase());
        if let Some((info, at)) = info.and_then(|l| Some((l, self.info_at(game, &areas, l)?))) {
            let own = info_areas(info, at);
            if named(&own, INFO_BOX).is_some_and(|a| a.contains(q)) {
                if screen::hit(&own, q).is_some_and(|a| a.name == INFO_CLOSE) {
                    self.info = None;
                }
                return true;
            }
        }
        if let Some(area) = named(&areas, LIST_BOX).filter(|a| a.contains(q)) {
            if q[0] >= area.at[0] + area.size[0] - screen::SCROLL_ARROW {
                self.bar = screen::bar_pressed(q[1] - area.at[1], LIST, self.bar);
            }
            return true;
        }
        let Some(name) = screen::hit(&areas, q).map(|a| a.name.clone()) else {
            return false;
        };
        let greyed = view.buttons.get(&name) == Some(&3);
        match name.as_str() {
            _ if greyed && [PICK_BOX, SHOW_BOX, NEXT, PREVIOUS].contains(&name.as_str()) => {}
            // A drop-down box takes the left button alone (`0x6fed60`).
            PICK_BOX | SHOW_BOX if right => {}
            PICK_BOX => self.menu = Some(Menu::Empire),
            SHOW_BOX => self.menu = Some(Menu::Criterion),
            NEXT | PREVIOUS => {
                self.later = name == NEXT;
                self.info = None;
            }
            _ => {
                let cells = self.cells(game);
                let cell = (0..cells.len()).find(|n| cell_name(*n) == name);
                let Some(cell) = cell else {
                    return false;
                };
                // Pressing the open one again closes its box.
                let e = cells[cell].0;
                self.info = (self.opened(game) != Some(e)).then_some(e);
            }
        }
        true
    }

    /// The wheel over the list at `q`: whether it was over it.
    pub fn wheel(&mut self, areas: &[Area], q: [f32; 2], by: isize) -> bool {
        let over = named(areas, LIST_BOX).is_some_and(|a| a.contains(q));
        if over {
            self.bar = screen::scroll_step(LIST, self.bar, by);
        }
        over
    }

    /// What goes over the laid out screen: the empires' flags, the box and
    /// an open drop-down's list.
    pub fn pieces(
        &self,
        game: &Game<'_>,
        layouts: &Layouts,
        (layout, origin): (&Layout, [f32; 2]),
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let areas = screen::areas(layout, origin, &View::default());
        let mut out = Vec::new();
        // `FlagRect`, made at run time: at 88,4 of the middle panel and
        // 76,0 of a cell.
        let mut mark = |rect: &str, at: [f32; 2], e: EmpireId| {
            if let Some(a) = named(&areas, rect) {
                let at = [a.at[0] + at[0], a.at[1] + at[1]];
                out.push(fill([255; 4], at, [26.0, 26.0]));
                out.push(fill(
                    [0, 0, 0, 255],
                    [at[0] + 1.0, at[1] + 1.0],
                    [24.0, 24.0],
                ));
                out.extend(flag(game.state, e, at, [26.0, 26.0], paint));
            }
        };
        mark(CENTRE, [88.0, 4.0], self.centre(game));
        for (n, (e, _)) in self.cells(game).into_iter().enumerate() {
            mark(&cell_name(n), [76.0, 0.0], e);
        }
        if let Some(info) = layouts.get(&INFO.to_ascii_lowercase()) {
            if let (Some(other), Some(at)) = (self.opened(game), self.info_at(game, &areas, info)) {
                out.extend(self.info_pieces(game, other, (info, at), paint));
            }
        }
        if let Some(list) = self.list(game, &areas) {
            out.extend(list.pictures(paint));
        }
        out
    }

    /// The box on what the middle empire has with `other`.
    fn info_pieces(
        &self,
        game: &Game<'_>,
        other: EmpireId,
        (info, at): (&Layout, [f32; 2]),
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let centre = self.centre(game);
        let origin = info_origin(info, at);
        let [mine, theirs, relation] = figures(game, centre, other);
        let mut view = View::default();
        // The rows and the arrows go where the game puts them, below.
        view.hide.push(INFO_ROW.into());
        view.hide.push("@4,0".into());
        view.texts
            .insert("CassBelR#2".into(), format!("{mine}, {theirs}"));
        view.texts.insert("CurrRelR#2".into(), relation.to_string());
        let mut out = screen::lay_out(info, origin, &view, paint);
        let areas = info_areas(info, at);
        if let Some(arrow) = paint.picture(ARROW) {
            let half = (arrow.width / 2) as f32;
            // By their help: the middle one's casus belli, then how the
            // other feels about it.
            let meters = named(&areas, INFO_METERS).map_or([0.0; 2], |a| a.at);
            for (y, value) in [(25.0, mine), (40.0, theirs), (89.0, relation)] {
                let meter = areas
                    .iter()
                    .find(|a| (a.at[1] - meters[1] - y).abs() < 0.5 && a.size[1] <= 10.0);
                let Some(meter) = meter else {
                    continue;
                };
                let part = (value + 200) as f32 / 400.0;
                let x = meter.at[0] + part * meter.size[0] - half;
                out.push(Placed::at(arrow.clone(), [x, meter.at[1]]));
            }
        }
        let Some(stack) = named(&areas, INFO_STACK) else {
            return out;
        };
        let row = named(&areas, INFO_ROW).map_or([0.0, 0.0], |a| a.size);
        let step = line_step(info, paint);
        let mut y = 0.0;
        for (kind, lines) in game.rows(centre, other) {
            let tall = row[1] + step * lines.len() as f32;
            if y + tall > stack.size[1] {
                break;
            }
            let mut view = View::default();
            view.texts.insert(INFO_ROW.into(), kind);
            view.texts.insert(format!("{INFO_ROW}#2"), lines.join("/p"));
            let at = [origin[0], origin[1] + y];
            out.extend(screen::lay_out_rect(info, INFO_ROW, at, &view, paint));
            y += tall + ROW_GAP;
        }
        out
    }
}

/// The middle empire's casus belli with the other, the other's with it,
/// and their relation.
fn figures(game: &Game<'_>, centre: EmpireId, other: EmpireId) -> [i32; 3] {
    let Some(r) = game.relation(centre, other) else {
        return [0; 3];
    };
    let casus = |e| r.side(e).map_or(0, |s| s.casus_belli);
    [casus(centre), casus(other), r.relation]
}

/// How far apart a row's agreements are.
fn line_step(info: &Layout, paint: &mut dyn Painter) -> f32 {
    const PLAIN: f32 = 14.0;
    let node = info.nodes.iter().find(|n| n.name.text() == INFO_ROW);
    let style = node.and_then(|n| {
        let hooks = info.hooks(n);
        let mut texts = hooks.iter().filter(|h| h.class.text() == "SRTEXT");
        TextStyle::of(texts.nth(1)?)
    });
    style.and_then(|s| paint.line_step(&s)).unwrap_or(PLAIN)
}

fn cell_name(n: usize) -> String {
    format!("MtrxRc{n:02}")
}

fn named<'a>(areas: &'a [Area], name: &str) -> Option<&'a Area> {
    areas.iter().find(|a| a.name == name)
}

/// The box's layout has its own place in it, which the game sets.
fn info_origin(info: &Layout, at: [f32; 2]) -> [f32; 2] {
    let own = screen::areas(info, [0.0, 0.0], &View::default());
    let own = named(&own, INFO_BOX).map_or([0.0, 0.0], |a| a.at);
    [at[0] - own[0], at[1] - own[1]]
}

fn info_areas(info: &Layout, at: [f32; 2]) -> Vec<Area> {
    screen::areas(info, info_origin(info, at), &View::default())
}

fn fill(rgba: [u8; 4], at: [f32; 2], size: [f32; 2]) -> Placed {
    let mut image = Image::new(1, 1);
    image.rgba = rgba.to_vec();
    Placed { image, at, size }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_sim::diplomacy::{Message, Party};
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

    fn game_of(count: u32) -> GameState {
        let setups: Vec<_> = (0..count)
            .map(|i| EmpireSetup {
                name: format!("E{}", i + 1),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        GameState::with_empires(5, &GalaxyConfig::default(), &setups)
    }

    fn meet(a: u32, b: u32) -> Relation {
        let party = |id| Party {
            id: EmpireId(id),
            species: 0,
            government: 0,
            no_slaves: false,
            mods: Default::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: false,
            stars: Default::default(),
        };
        d::new_relation(&Default::default(), &party(a), &party(b), 1)
    }

    fn message(kind: u8) -> Message {
        Message::new(kind, EmpireId(1), EmpireId(2), 0, false)
    }

    #[test]
    fn the_box_lists_the_war_the_trade_and_the_treaty() {
        let mut state = game_of(4);
        let mut r = meet(1, 2);
        r.relation = 40;
        r.sides[0].casus_belli = -30;
        r.sides[1].casus_belli = 12;
        r.sides[1].border_policy = d::QUIET_FRONT;
        state.diplomacy.relations = vec![r];
        let names = Names::default();
        let (me, them) = (EmpireId(1), EmpireId(2));
        let rows = |state: &GameState, a, b| {
            let names = &names;
            Game { state, names, me }.rows(a, b)
        };
        let bare = |kind: &str| (kind.to_owned(), Vec::new());
        assert_eq!(rows(&state, me, them), [bare("Diplomatic Channels")]);
        // The numbers go from the middle empire's side.
        let game = Game {
            state: &state,
            names: &names,
            me,
        };
        assert_eq!(figures(&game, me, them), [-30, 12, 40]);
        assert_eq!(figures(&game, them, me), [12, -30, 40]);

        let row = |kind: &str, lines: &[&str]| {
            let lines = lines.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
            (kind.to_owned(), lines)
        };
        let r = &mut state.diplomacy.relations[0];
        r.trade = vec![message(d::RESEARCH_TRADE), message(d::ECONOMIC_TRADE)];
        r.treaty = Some(message(d::FULL_ALLIANCE));
        let agreed = [
            row("Trade Agreement", &["Research", "Economic"]),
            row("Non-Aggression Pact", &["Military Alliance"]),
        ];
        assert_eq!(rows(&state, me, them), agreed);
        let r = &mut state.diplomacy.relations[0];
        (r.trade, r.treaty, r.stance) = (Vec::new(), None, Stance::War);
        // A war nobody declared does not show here.
        assert_eq!(rows(&state, me, them), [bare("Diplomatic Channels")]);
        state.diplomacy.relations[0].war_declaration = Some(message(d::DECLARE_WAR));
        // The middle empire's own rules of engagement.
        let war = |front| [row("At War", &[front])];
        assert_eq!(rows(&state, me, them), war("Defensive Front"));
        assert_eq!(rows(&state, them, me), war("Quiet Front"));
    }

    #[test]
    fn the_menus_pick_the_middle_empire_and_what_is_listed() {
        let mut state = game_of(5);
        state.diplomacy.relations = vec![meet(1, 2), meet(1, 3), meet(2, 4)];
        state.diplomacy.relations[1].stance = Stance::War;
        let names = Names::default();
        let me = EmpireId(1);
        let game = Game {
            state: &state,
            names: &names,
            me,
        };
        let filled = |m: &Matrix| {
            let mut view = View::default();
            m.fill(&game, &mut view);
            view
        };
        // The player can put itself or an empire it has met in the middle,
        // and then sees whom that one has met, known to it or not.
        assert_eq!(game.choices(), [1, 2, 3].map(EmpireId));
        let mut m = Matrix::default();
        assert_eq!(filled(&m).texts["MtrxRc01"], "E3");
        m.centre = Some(EmpireId(2));
        let view = filled(&m);
        assert_eq!(view.texts["EmpNameR"], "E2");
        assert_eq!(view.texts["MtrxRc00"], "E1");
        assert_eq!(view.texts["MtrxRc01"], "E4");
        assert_eq!(view.hide.len(), 28);
        // The list is always the player's own.
        m.criterion = 3;
        assert_eq!(filled(&m).texts[LIST], "E2/pE3");
        // A war that began with an attack has a red line, but only a
        // declared one is listed.
        m.criterion = 5;
        assert_eq!(filled(&m).texts[LIST], "");
        let mut declared = state.clone();
        declared.diplomacy.relations[1].war_declaration = Some(message(d::DECLARE_WAR));
        let game = Game {
            state: &declared,
            ..game
        };
        let mut view = View::default();
        m.fill(&game, &mut view);
        assert_eq!(view.texts[LIST], "E3");
        // An open box holds its cell down and greys the drop-downs.
        m.info = Some(EmpireId(4));
        let view = filled(&m);
        assert_eq!(view.buttons["MtrxRc01"], 2);
        assert_eq!(view.buttons[PICK_BOX], 3);
        // The tab chosen again keeps the middle one; the office opened
        // again starts at the player.
        m.chosen();
        assert_eq!(
            (m.centre, m.info, m.criterion),
            (Some(EmpireId(2)), None, 0)
        );
        m.open();
        assert_eq!(m, Matrix::default());
    }

    #[test]
    fn more_than_sixteen_empires_take_two_pages() {
        let mut state = game_of(20);
        state.diplomacy.relations = (2..20).map(|e| meet(1, e)).collect();
        let names = Names::default();
        let game = Game {
            state: &state,
            names: &names,
            me: EmpireId(1),
        };
        let mut m = Matrix::default();
        let mut view = View::default();
        m.fill(&game, &mut view);
        assert_eq!(view.buttons.get(NEXT), None);
        assert_eq!(view.buttons.get(PREVIOUS), Some(&3));
        assert_eq!(view.texts["MtrxRc15"], "E17");
        m.later = true;
        let mut view = View::default();
        m.fill(&game, &mut view);
        assert_eq!(view.buttons.get(NEXT), Some(&3));
        assert_eq!(view.buttons.get(PREVIOUS), None);
        assert_eq!(view.texts["MtrxRc01"], "E19");
        assert_eq!(view.hide.len(), 28);
    }
}
