//! The PROPOSE NEW BILL panel (`FO_ProposeNewBill_P2`): the bills one may
//! put forward (`0x43a8f0`), and for the picked one what it does and the
//! empires it can be about (`0x43a1e0`). PROPOSE THIS BILL is `0x43a710`.

use moo3_core::EmpireId;
use moo3_data::layout::Layout;
use moo3_sim::senate::{kind, punish, seat};
use moo3_sim::{Command, GameState};

use super::{lay_out_list, on_bar, set_bar, template, Game, Layouts};
use crate::diplomacy_screen::named;
use crate::dropdown::{self, Dropdown, Item};
use crate::image::Placed;
use crate::main_screen::shown_empire;
use crate::screen::{self, Painter, View};
use crate::scroll_bar::{self as bar, Bar};
use crate::system_screen::{race_word, GREYED};

pub const PANEL: &str = "FO_ProposeNewBill_P2";
/// The panel's rect in its layout.
pub const ROOT: &str = "NewBllR2";
pub const SHUT: &str = "ToNwBll1";
pub const EMPIRE: &str = "RegEmprR";
pub const SEND: &str = "ProSBRct";
/// The list of bills, its rows' template and the list itself.
pub const BILLS: &str = "BlLstRct";
const ROW: &str = "AvlBillR";
const ROWS: &str = "AvBllLst";
/// The details' box and its text.
pub const DETAILS: &str = "BlDtlRct";
pub const WORDS: &str = "BlDtlLst";

/// The bills that end a punishment, and which (`0x5c1180`).
const CEASES: [(u8, u8); 5] = [
    (kind::CEASE_SANCTIONS, punish::SANCTIONS),
    (kind::CEASE_EMBARGO, punish::EMBARGO),
    (kind::CEASE_REDUCTION, punish::REDUCTION),
    (kind::CEASE_LIMITED_WAR, punish::LIMITED_WAR),
    (kind::CEASE_TOTAL_WAR, punish::TOTAL_WAR),
];

/// What a click on the panel does.
#[derive(Debug, PartialEq)]
pub enum Press {
    /// It is not on the panel.
    Off,
    /// Nothing for the tab to do.
    Done,
    /// The heading: the panel shuts.
    Shut,
    /// The bill goes to the senate, and the panel shuts.
    Send(Command),
}

/// What is picked on the panel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Propose {
    kind: Option<u8>,
    target: Option<EmpireId>,
    /// REGARDING EMPIRE's list is open.
    menu: bool,
    bars: [Bar; 2],
}

/// The bill the player put forward this turn: one a turn (`0x9581d0`,
/// emptied as a turn starts at `0x43bf00`).
fn sent(game: &Game) -> Option<(u8, EmpireId)> {
    game.queued.iter().find_map(|c| match c {
        Command::SenatePropose { kind, target } => Some((*kind, *target)),
        _ => None,
    })
}

/// The bills listed, in the sheet's order, by kind and `Proposal Name`:
/// membership while a living empire has no seat (`0x5c11e0`), and a bill
/// that ends a punishment while an empire bears it (`0x5c1180`).
pub fn rows(game: &Game) -> Vec<(u8, String)> {
    let Some(races) = game.state.races.as_ref() else {
        return Vec::new();
    };
    let senate = &game.state.senate;
    let living = || game.state.empires.iter().filter(|e| e.alive);
    let listed = |k: u8| {
        if k == kind::MEMBERSHIP {
            return living().any(|e| senate.seat(e.id) == seat::OUT);
        }
        let ends = CEASES.iter().find(|(c, _)| *c == k);
        ends.is_none_or(|(_, p)| living().any(|e| senate.is_punished(e.id, *p)))
    };
    let kinds = races.senate.proposals.iter().filter_map(|p| {
        let k = kind::IDS.iter().position(|id| *id == p.id)?;
        let name = game.strings.get(&p.proposal_name).map(str::trim);
        let name = name.unwrap_or(&p.name).to_owned();
        Some((u8::try_from(k).ok()?, name))
    });
    kinds.filter(|(k, _)| listed(*k)).collect()
}

/// The empires bill `k` can be about, never `me`: for membership those
/// with no seat (`0x439aa0`), for a bill that ends a punishment those that
/// bear it (`0x439da0`), for expulsion and reduction those with a seat
/// (`0x439c20`), else every living empire (`0x439fd0`).
pub fn targets(state: &GameState, me: EmpireId, k: u8) -> Vec<EmpireId> {
    let senate = &state.senate;
    let ends = CEASES.iter().find(|(c, _)| *c == k).map(|(_, p)| *p);
    let fits = |e: EmpireId| match (k, ends) {
        (_, Some(p)) => senate.is_punished(e, p),
        (kind::MEMBERSHIP, _) => !senate.sits(e),
        (kind::EXPULSION | kind::REDUCTION, _) => senate.sits(e),
        _ => true,
    };
    let empires = state.empires.iter();
    empires
        .filter(|e| e.alive && e.id != me && fits(e.id))
        .map(|e| e.id)
        .collect()
}

/// An empire's line in REGARDING EMPIRE: "Human Empire - Kinokovi".
fn line(game: &Game, id: EmpireId) -> String {
    let Some(e) = game.state.empire(id) else {
        return String::new();
    };
    let race = game.state.races.as_ref().and_then(|r| {
        let race = r.race_for(id, e.race)?.race;
        let word = race_word(game.strings, race.species, race.race);
        Some(word.unwrap_or_else(|| race.name.clone()))
    });
    let words = game.strings.get("FODSELCT");
    let words = words.unwrap_or("%race% Empire - %empireName%");
    words
        .trim()
        .replace("%race%", &race.unwrap_or_default())
        .replace("%empireName%", &e.name)
}

impl Propose {
    /// The bill picked: the one gone in this turn, else the list's first,
    /// until another is.
    pub fn picked(&self, game: &Game) -> Option<u8> {
        let rows = rows(game);
        let listed = |k: &u8| rows.iter().any(|(r, _)| r == k);
        let sent = sent(game).map(|(k, _)| k);
        self.kind
            .filter(listed)
            .or(sent.filter(listed))
            .or(rows.first().map(|(k, _)| *k))
    }

    /// The empires on the drop-down and the one its box shows.
    fn choices(&self, game: &Game) -> (Vec<EmpireId>, Option<usize>) {
        let me = shown_empire(game.state, game.player);
        let (Some(me), Some(k)) = (me, self.picked(game)) else {
            return (Vec::new(), None);
        };
        let all = targets(game.state, me, k);
        let place = |t: EmpireId| all.iter().position(|e| *e == t);
        let shown = match sent(game) {
            Some((_, t)) => place(t),
            None => self
                .target
                .and_then(place)
                .or((!all.is_empty()).then_some(0)),
        };
        (all, shown)
    }

    /// Whether the player cannot put forward a bill at all.
    fn barred(game: &Game) -> bool {
        let me = shown_empire(game.state, game.player);
        me.is_some_and(|me| super::barred(game.state, me))
    }

    /// The order PROPOSE THIS BILL sends. An observer's goes too, though
    /// the senate refuses it (`original-bugs.md`, 120), but not in 1.3.
    pub fn order(&self, game: &Game) -> Option<Command> {
        if Self::barred(game) {
            return None;
        }
        let (all, shown) = self.choices(game);
        Some(Command::SenatePropose {
            kind: self.picked(game).filter(|_| sent(game).is_none())?,
            target: *all.get(shown?)?,
        })
    }

    pub fn view(&self, game: &Game) -> View {
        let mut v = View {
            hide: vec![ROWS.into(), WORDS.into()],
            ..View::default()
        };
        let (all, shown) = self.choices(game);
        let words = shown.map_or_else(String::new, |i| line(game, all[i]));
        v.texts.insert(EMPIRE.into(), words);
        let races = game.state.races.as_ref();
        let id = self.picked(game).map(|k| kind::IDS[usize::from(k)]);
        let rule = id.and_then(|id| races?.senate.proposal(id));
        let summary = rule.and_then(|r| game.strings.get(&r.summary));
        v.texts
            .insert(WORDS.into(), summary.unwrap_or("").trim().to_owned());
        let done = sent(game).is_some();
        let dead = done || Self::barred(game);
        for (rect, grey) in [(SEND, dead), (EMPIRE, done || all.is_empty())] {
            if grey {
                v.buttons.insert(rect.into(), 3);
                v.colours.insert(rect.into(), GREYED);
            }
        }
        v
    }

    pub fn menu_open(&self) -> bool {
        self.menu
    }

    /// Closes REGARDING EMPIRE's list; whether it was open.
    pub fn close_menu(&mut self) -> bool {
        std::mem::take(&mut self.menu)
    }

    /// REGARDING EMPIRE's list, while it is open.
    pub fn list(&self, game: &Game, layout: &Layout, at: [f32; 2]) -> Option<Dropdown> {
        let areas = screen::areas(layout, at, &self.view(game));
        let area = named(&areas, EMPIRE).filter(|_| self.menu)?;
        let (all, shown) = self.choices(game);
        let items: Vec<Item> = all.into_iter().map(|e| line(game, e).into()).collect();
        Some(Dropdown::open(area.at, area.size, items, shown?))
    }

    /// The panel, its layout laid out from `at`, but for its ground.
    pub fn pieces(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let Some((layout, row)) = template(layouts, PANEL, ROW) else {
            return Vec::new();
        };
        let mut view = self.view(game);
        let areas = screen::areas(layout, at, &view);
        let rows = rows(game);
        let high = row.size().unwrap_or([291.0, 20.0])[1];
        let words = view.texts.get(WORDS).cloned().unwrap_or_default();
        let tall = screen::asked_height(layout, WORDS, &words, paint);
        bar::keep(BILLS, vec![high; rows.len()]);
        bar::keep(DETAILS, vec![tall]);
        for (name, bar) in [BILLS, DETAILS].into_iter().zip(self.bars) {
            set_bar(layout, &areas, name, bar, &mut view);
        }
        let mut out = screen::lay_out(layout, at, &view, paint);

        if let Some(area) = named(&areas, BILLS) {
            let above = self.bars[0].above(bar::fit(area, &bar::kept(BILLS)));
            let picked = self.picked(game);
            let mut drawn = Vec::new();
            for (i, (k, words)) in rows.into_iter().enumerate() {
                let mut v = View::default();
                v.texts.insert(ROW.into(), words);
                v.colours.insert(ROW.into(), [0; 3]);
                let lit = f32::from(u8::from(picked == Some(k)));
                v.fades.insert(ROW.into(), lit);
                let y = area.at[1] + high * i as f32 - above;
                let at = [area.at[0], y];
                screen::row_shown(BILLS, at, [area.size[0] - bar::WIDE, high], area);
                drawn.extend(screen::lay_out_node_at(layout, row, at, &v, paint));
            }
            let end = [area.at[0] + area.size[0], area.at[1] + area.size[1]];
            out.extend(
                drawn
                    .into_iter()
                    .filter_map(|p| bar::clip(p, [area.at, end])),
            );
        }
        if let Some(area) = named(&areas, DETAILS) {
            let list = (WORDS, words.as_str(), tall);
            out.extend(lay_out_list(layout, area, list, self.bars[1], paint));
        }
        if let Some(list) = self.list(game, layout, at) {
            out.extend(list.pictures(paint));
        }
        out
    }

    pub fn click(&mut self, game: &Game, layout: &Layout, at: [f32; 2], q: [f32; 2]) -> Press {
        // An open list takes the click: a line picks, anything else shuts
        // it.
        if let Some(list) = self.list(game, layout, at) {
            self.menu = false;
            screen::set_pressed(dropdown::CLOSE);
            if let Some(i) = list.line_at(q) {
                self.target = self.choices(game).0.get(i).copied();
            }
            return Press::Done;
        }
        let areas = screen::areas(layout, at, &self.view(game));
        let hit = screen::hit(&areas, q).map(|a| a.name.as_str());
        match hit {
            Some(SHUT) => return Press::Shut,
            Some(SEND) => return self.order(game).map_or(Press::Done, Press::Send),
            Some(EMPIRE) => {
                self.menu = sent(game).is_none() && self.choices(game).1.is_some();
                return Press::Done;
            }
            _ => {}
        }
        for (name, bar) in [BILLS, DETAILS].into_iter().zip(&mut self.bars) {
            let on = named(&areas, name).filter(|a| a.contains(q) && on_bar(a, q));
            if let Some(a) = on {
                *bar = bar.press(q[1] - a.at[1], bar::fit(a, &bar::kept(name)));
                return Press::Done;
            }
        }
        if let Some(a) = named(&areas, BILLS).filter(|a| a.contains(q)) {
            let heights = bar::kept(BILLS);
            let above = self.bars[0].above(bar::fit(a, &heights));
            let row = bar::row_at(&heights, q[1] - a.at[1] + above);
            if let Some((k, _)) = row.and_then(|r| rows(game).into_iter().nth(r)) {
                if self.picked(game) != Some(k) {
                    screen::set_pressed(screen::LIST_PICK);
                    (self.kind, self.target) = (Some(k), None);
                    self.bars[1] = Bar::default();
                }
            }
            return Press::Done;
        }
        match named(&areas, ROOT).is_some_and(|a| a.contains(q)) {
            true => Press::Done,
            false => Press::Off,
        }
    }

    /// The wheel at `q`: whether it was over a list.
    pub fn wheel(
        &mut self,
        game: &Game,
        layout: &Layout,
        (at, q): ([f32; 2], [f32; 2]),
        by: isize,
    ) -> bool {
        let areas = screen::areas(layout, at, &self.view(game));
        for (name, bar) in [BILLS, DETAILS].into_iter().zip(&mut self.bars) {
            if let Some(a) = named(&areas, name).filter(|a| a.contains(q)) {
                *bar = bar.step(by, bar::fit(a, &bar::kept(name)));
                return true;
            }
        }
        false
    }
}
