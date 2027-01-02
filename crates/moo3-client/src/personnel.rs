//! The Personnel screen (plan 6.9 and 6.10): the original's
//! `Leaders_Screen`, with its LEADERS and ESPIONAGE tabs. The espionage
//! tab recruits spies, takes recruits out of training, and sends spies
//! abroad, home or into retirement (orders `0x2a`, `0x2b`, `0x1d`, `0x1c`
//! and `0x1e`).
//!
//! The shipped screens have no control for the intelligence budget or the
//! office's other settings (orders 1 and 9 to `0xd`): nothing a person
//! clicks in the original sends them, so the client does not either.

use moo3_core::EmpireId;
use moo3_sim::spies::{order, status, Spy};
use moo3_sim::{Command, GameState};

use moo3_data::layout::Layout;

use crate::diplomacy_screen::large_flag;
use crate::dropdown::{Dropdown, Item};
use crate::image::Placed;
use crate::main_screen::{shown_empire, ScreenContent};
use crate::screen::{self, Area, Painter, View};
use crate::scroll_bar::{self, Bar, Fit};
use crate::sitrep::SpyLink;

/// The screen with the LEADERS tab open, and as the original lays it out
/// with the ESPIONAGE tab open. The Personnel button opens the tab last
/// shown (`0x4487f0` reads field 2 of the interface state at `+0x98` of
/// `0x9d8d94`: 0 `Leaders_Screen`, else `Leaders_Screen_EspOpen`); the
/// tabs' handlers `0x448420` and `0x4484b0` set it, and it starts at 1
/// (`0x4b2d79`), so a game's first opening shows ESPIONAGE.
pub const SCREEN: &str = "Leaders_Screen";
pub const ESPIONAGE_SCREEN: &str = "Leaders_Screen_EspOpen";
/// The tabs' targets (`SMRTAPTR`).
pub const LEADERS_TAB: &str = "Leaders_Leaders";
pub const ESPIONAGE_TAB: &str = "Leaders_Espionage";
/// The espionage tab's right half: AGENTS IN THE FIELD (in the screen's
/// own layout) and LIST OF SPIES (laid over it), and where they go.
pub const AGENTS_TAB: &str = "Leaders_Esp_Agents";
pub const SPIES_TAB: &str = "Leaders_Esp_ListSpy";
pub const RIGHT_AT: &str = "espApDst";
pub const AGENTS_PANEL: &str = "espAIFRc";
/// The AGENT INSERTION panel, its button on the spy list, and where it
/// goes.
pub const INSERTION: &str = "Leaders_Esp_AgtIns";
pub const INSERTION_AT: &str = "espAgIDR";
/// The strut between the two.
pub const INSERTION_STRUT: &str = "Leaders_Esp_AIStrut";

/// The espionage tab's rects.
pub const CIRCLE_BOX: &str = "espRMCDD";
pub const CIRCLE_TEXT: &str = "espSRPMC";
pub const RECRUIT: &str = "espRReST";
pub const TRAINING: &str = "espSRCTA";
pub const DELETE: &str = "espRDeTr";
pub const UPKEEP: &str = "espRMtAU";
pub const AGENTS: &str = "espSRNIA";
pub const RECALL: &str = "espRReAg";
pub const SPIES: &str = "espSRLis";
pub const RETIRE: &str = "espRReCB";
pub const AGENT_PICTURE: &str = "espRAIPi/_pic";
pub const INSERT_LIST: &str = "espSRRmA";
pub const INSERT: &str = "espRInAg";
pub const CANCEL: &str = "espRCanc";
/// How many agents an empire of either list holds.
const AGENTS_THERE: &str = "espRSpNu";
/// The leaders tab's list of the High Council.
pub const COUNCIL: &str = "leaInfSR";

/// The leaders tab's button (the original gives it no name of its own),
/// and the text on the picked leader with its box's size.
pub const DISMISS: &str = "EUINRect@69,2";
const DISMISS_SIZE: [f32; 2] = [246.0, 40.0];
const ABOUT_SIZE: [f32; 2] = [317.0, 83.0];
const ABOUT: &str = "SR000000";
/// AGENT INSERTION's tab, on the spy list.
const INSERTION_TAB: &str = "espRApAI";

/// The screen's lists, each drawn a row at a time from a layout of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    /// The High Council's cards, two in a row (`0x444290`).
    Council,
    /// The spies in training (`0x445680`).
    Training,
    /// The empires that hold agents, and those one can be put into
    /// (`0x446000`).
    Agents,
    Insert,
    /// Every spy (`0x445990`).
    Spies,
}

/// Where a list goes, and what its rows are drawn from.
struct Parts {
    /// The rect the rows go in, and the box round it with its scroll bar.
    rows: &'static str,
    frame: &'static str,
    /// The row's layout, and the rect in it that is lit when picked.
    template: &'static str,
    lit: &'static str,
}

impl List {
    /// The lists in the panel laid out by `layout`.
    fn within(layout: &str) -> &'static [List] {
        match layout {
            SCREEN => &[List::Council],
            ESPIONAGE_SCREEN => &[List::Training, List::Agents],
            SPIES_TAB => &[List::Spies],
            INSERTION => &[List::Insert],
            _ => &[],
        }
    }

    fn parts(self) -> Parts {
        let (rows, frame, template, lit) = match self {
            List::Council => (COUNCIL, "leaScrHd", "Leader_Record", "leaRecoR"),
            List::Training => (TRAINING, "espRCTAS", "Leaders_Esp_Train", "espRInfo"),
            List::Agents => (AGENTS, "espRNIAS", "Leaders_Esp_Empire", "espEmpRc"),
            List::Insert => (INSERT_LIST, "espRRmAS", "Leaders_Esp_Empire", "espEmpRc"),
            List::Spies => (SPIES, "espRLisS", "Leaders_Esp_ListItem", "espLstIt"),
        };
        Parts {
            rows,
            frame,
            template,
            lit,
        }
    }

    /// How `count` rows fit the list's box in `layout`. The council's cards
    /// all show.
    fn fit(self, layout: &Layout, count: usize) -> Fit {
        let row = match self {
            List::Council => return Fit::even(0, 0.0, f32::MAX),
            List::Training => 25.0,
            List::Spies => 17.0,
            List::Agents | List::Insert => 44.0,
        };
        let frame = self.parts().frame;
        Fit::in_layout(layout, frame, count as f32 * row)
    }

    /// Where row `n` goes in the whole list, for rows of `size`. The
    /// council's cards stand two abreast (`AUTOSTCK`, 9 and 13 apart).
    fn offset(self, n: usize, size: [f32; 2]) -> [f32; 2] {
        match self {
            List::Council => {
                let step = [size[0] + 9.0, size[1] + 13.0];
                [(n % 2) as f32 * step[0], (n / 2) as f32 * step[1]]
            }
            _ => [0.0, n as f32 * size[1]],
        }
    }
}

/// What a press on a list hit: a row of it, or its scroll bar, which moves
/// to where it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Row(List, usize),
    Bar(List, Bar),
}

/// What a press does to the orders of this turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Queue(Command),
    /// Takes the order back.
    Withdraw(Command),
}

/// What the screen shows: the game, whose office it is, and the orders
/// queued this turn.
#[derive(Clone, Copy)]
pub struct Office<'a> {
    pub state: &'a GameState,
    pub player: Option<EmpireId>,
    pub queued: &'a [Command],
    pub strings: Option<&'a moo3_data::Strings>,
}

/// What the screen has picked; it lasts while the game runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picks {
    /// The ESPIONAGE tab is open (else LEADERS).
    pub espionage: bool,
    /// LIST OF SPIES is open (else AGENTS IN THE FIELD).
    pub spy_list: bool,
    /// AGENT INSERTION is open over the spy list.
    pub inserting: bool,
    /// RECRUIT THIS SPY TYPE and DELETE SELECTED have been checked since the screen opened: by a
    /// press on it or on DELETE SELECTED, or by the tab opened from LEADERS
    /// (`0x4484b0`). A screen that opens on the tab checks it before it is
    /// up (`0x445140` finds no button), so it is lit on a full line too.
    pub checked: bool,
    /// The circle to recruit, 1 to 6 (0 reads as 1).
    pub circle: u8,
    /// The circles' drop-down list is open.
    pub menu: bool,
    /// Where the bar of each list is, by [`List`], and of the text on the
    /// leader.
    bars: [Bar; 5],
    about: Bar,
    /// The picked row of the training line (the last when past it), of
    /// the leaders, of the agents in the field, of the spies and of the
    /// insertion list.
    pub training: usize,
    pub leader: usize,
    pub field: Option<EmpireId>,
    pub spy: Option<u16>,
    pub insert_to: Option<EmpireId>,
    /// The spy of a SitRep link, till LIST OF SPIES is next opened
    /// (`0x8f7ec8`).
    pub linked: Option<SpyLink>,
    /// Such a link left LIST OF SPIES with no spy picked.
    pub no_spy: bool,
    /// The screen was up when last drawn.
    up: bool,
}

impl Picks {
    /// The picks a game starts with: the ESPIONAGE tab open, as in the
    /// original.
    pub fn first() -> Self {
        Self {
            espionage: true,
            ..Self::default()
        }
    }

    /// Opens the ESPIONAGE tab from LEADERS (`0x4484b0`).
    pub fn open_espionage(&mut self) {
        if !self.espionage {
            self.checked = true;
            self.espionage = true;
            self.open_agents();
        }
    }

    /// AGENTS IN THE FIELD, where ESPIONAGE opens every time: its page is
    /// made anew from its layout (`0x735ea0`), whose tab for that list
    /// opens by itself.
    pub fn open_agents(&mut self) {
        self.spy_list = false;
        self.inserting = false;
    }

    /// The screen is about to be drawn, or not (`up`). As it opens it lists
    /// the spies anew, the first one picked (`0x447240`).
    pub fn shown(&mut self, up: bool) {
        if up && !self.up {
            self.open_agents();
            (self.spy, self.no_spy) = (None, false);
        }
        // It checks its buttons anew too.
        self.checked &= up;
        self.up = up;
    }

    /// Opens the LEADERS tab, on its first leader (`0x444ef0`).
    pub fn open_leaders(&mut self) {
        self.espionage = false;
        self.checked = false;
        self.leader = 0;
        self.about = Bar::default();
        self.bars[List::Council as usize] = Bar::default();
    }

    pub fn circle(&self) -> u8 {
        self.circle.clamp(1, LAST_CIRCLE)
    }
}

/// The circles a person can recruit: Military to Scientific (circle 0,
/// none, is "NOT an option").
pub const LAST_CIRCLE: u8 = 6;

/// A string by key, or the key itself.
fn word(strings: Option<&moo3_data::Strings>, key: &str) -> String {
    strings.and_then(|s| s.get(key)).unwrap_or(key).to_owned()
}

/// A circle's name (string list `LSCir`).
pub fn circle_name(strings: Option<&moo3_data::Strings>, circle: u8) -> String {
    strings
        .and_then(|s| s.list("LSCir"))
        .and_then(|l| l.get(usize::from(circle)))
        .cloned()
        .unwrap_or_else(|| format!("Circle {circle}"))
}

/// The name of `OperativeNames` row `n`, as the situation reports give it.
pub fn operative_name(state: &GameState, n: i64) -> String {
    let names = state.races.as_ref().map(|r| &r.spies.name_texts);
    usize::try_from(n)
        .ok()
        .and_then(|i| names?.get(i).cloned())
        .unwrap_or_else(|| format!("Operative {}", n + 1))
}

fn empire_name(state: &GameState, id: EmpireId) -> String {
    state
        .empire(id)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("Empire {}", id.0))
}

/// The empires a spy can be put into (`0x446000` with 1): every one the
/// viewer has met, the New Orions too, in empire order.
fn others(state: &GameState, me: EmpireId) -> Vec<EmpireId> {
    state
        .empires
        .iter()
        .filter(|e| e.alive && e.id != me)
        .filter(|e| {
            // Only empires the player has met: on the first turn the
            // original's list is empty.
            state
                .diplomacy
                .relation(me, e.id)
                .is_some_and(|r| r.contact > 0)
        })
        .map(|e| e.id)
        .collect()
}

/// The order a spy will have after this turn's queued orders.
fn spy_order(spy: &Spy, slot: u16, queued: &[Command]) -> (u8, Option<EmpireId>) {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::InsertSpy { spy, target } if *spy == slot => {
                Some((order::INSERT, Some(*target)))
            }
            Command::ExtractSpy { spy } if *spy == slot => Some((order::EXTRACT, None)),
            Command::RetireSpy { spy } if *spy == slot => Some((order::RETIRE, None)),
            _ => None,
        })
        .unwrap_or((spy.order, spy.order_target))
}

/// The player's spies, by office slot.
fn own_spies(state: &GameState, me: EmpireId) -> Vec<(u16, &Spy)> {
    state
        .spies
        .office(me)
        .map(|o| {
            o.spies
                .iter()
                .enumerate()
                .filter_map(|(i, s)| Some((u16::try_from(i).ok()?, s.as_ref()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// The spies as LIST OF SPIES has them (`0x448e30`): those abroad, then
/// those at home, each from the office's last to its first.
fn listed_spies(state: &GameState, me: EmpireId) -> Vec<(u16, &Spy)> {
    let mut spies = own_spies(state, me);
    spies.reverse();
    spies.sort_by_key(|(_, s)| s.status == status::BENCH);
    spies
}

/// Spies the lists count as infiltrated: inserted this turn or in the
/// field (`0x448ab0` reads both as 3), so not those in prison.
fn infiltrated(spy: &Spy) -> bool {
    matches!(spy.status, status::INSERTED | status::FIELD)
}

fn agents_in(spies: &[(u16, &Spy)], them: EmpireId) -> usize {
    spies
        .iter()
        .filter(|(_, s)| infiltrated(s) && s.target == Some(them))
        .count()
}

/// AGENTS IN THE FIELD: the empires that hold an agent of `me`, in empire
/// order, with how many (`0x446000` with 0). AGENT INSERTION, the same
/// function with 1, lists every empire met.
fn fields(state: &GameState, me: EmpireId) -> Vec<(EmpireId, usize)> {
    let spies = own_spies(state, me);
    state
        .empires
        .iter()
        .map(|e| (e.id, agents_in(&spies, e.id)))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// The picture of an agent of `me`: its owner's species and race number
/// (`0x447c50`, the third figure always 0; a race number over 3 reads as
/// 0, `0x6cb1d0`).
fn agent_picture(state: &GameState, me: EmpireId) -> Option<String> {
    let e = state.empire(me)?;
    let r = &state.races.as_ref()?.race_for(me, e.race)?.race;
    let race = if (0..=3).contains(&r.race) { r.race } else { 0 };
    Some(format!("pic_spy_{}_{race}_0", r.species))
}

/// What a spy is doing (`Current Activity`, and the list's status).
fn activity(state: &GameState, spy: &Spy, strings: Option<&moo3_data::Strings>) -> String {
    let at = |key: &str| {
        let name = spy
            .target
            .map(|t| empire_name(state, t))
            .unwrap_or_default();
        word(strings, key).replace("%value%", &name)
    };
    match spy.status {
        status::BENCH => word(strings, "LDRSESNI"),
        status::PRISON => at("LDRSESIM"),
        _ => at("LDRSESIN"),
    }
}

/// Opens LIST OF SPIES (`0x445b70`). After a SitRep link to a spy it picks
/// the line of the link's number, though that is the spy's place in the
/// office, and the list has the spies in another order: it can pick another
/// spy, or none past the last line (the original's bug 197). 1.3 picks the
/// spy. The place of a spy who is gone is not kept: the pick stays.
pub fn open_spies(state: &GameState, player: Option<EmpireId>, picks: &mut Picks) {
    picks.spy_list = true;
    let line = picks.linked.take().and_then(|link| match link {
        SpyLink::Line(n) => Some(n),
        SpyLink::Named(name) => {
            let spies = own_spies(state, shown_empire(state, player)?);
            let (place, _) = spies.into_iter().find(|(_, s)| s.name == name)?;
            Some(usize::from(place))
        }
    });
    if let Some(line) = line {
        if !state.edition.is_original() {
            let spies = shown_empire(state, player).map(|me| own_spies(state, me));
            let mut slots = spies.unwrap_or_default().into_iter().map(|(slot, _)| slot);
            if let Some(slot) = slots.find(|&slot| usize::from(slot) == line) {
                (picks.spy, picks.no_spy) = (Some(slot), false);
            }
            return;
        }
        picks.spy = spy_row(state, player, line);
        picks.no_spy = picks.spy.is_none();
    }
}

/// A leader of the High Council.
struct Councillor<'a> {
    place: u8,
    name: &'a str,
    rule: &'a moo3_sim::leaders::EntourageRule,
    /// Told to go this turn.
    dismissed: bool,
}

/// A picture's name in the rules (`HumLeader01_`) with its size's ending;
/// none for a sign the leader does not have.
fn sized(picture: &str, ending: &str) -> String {
    if picture.is_empty() {
        String::new()
    } else {
        format!("{picture}{ending}")
    }
}

/// A spy in training, or one taken on this turn.
struct Trainee {
    circle: u8,
    /// What is left to pay.
    cost: i64,
    left: i64,
    /// Its place in the office's line; none for one taken on this turn.
    index: Option<u8>,
    /// Told to go this turn.
    cancelled: bool,
}

impl<'a> Office<'a> {
    fn me(&self) -> Option<EmpireId> {
        shown_empire(self.state, self.player)
    }

    fn word(&self, key: &str) -> String {
        word(self.strings, key)
    }

    /// The High Council: the leaders the empire has hired, not its ruler
    /// and deputy (`0x443b40`).
    fn council(&self) -> Vec<Councillor<'a>> {
        let state = self.state;
        let e = self.me().and_then(|me| state.empire(me));
        let (Some(e), Some(races)) = (e, state.races.as_deref()) else {
            return Vec::new();
        };
        let places = (0u8..).zip(&e.entourage);
        let hired = places.filter_map(|(place, l)| {
            let l = l.as_ref()?;
            let gone = Command::DismissLeader { place };
            Some(Councillor {
                place,
                name: &l.name,
                rule: races.leaders.entourage.get(usize::from(l.leader))?,
                dismissed: self.queued.contains(&gone),
            })
        });
        hired.collect()
    }

    /// The training line: the office's recruits, those told to go too, then
    /// those taken on this turn.
    fn trainees(&self) -> Vec<Trainee> {
        let Some(me) = self.me() else {
            return Vec::new();
        };
        let line = self.state.spies.office(me).map(|o| &o.queue[..]);
        let line = line.unwrap_or_default().iter().enumerate();
        let mut out: Vec<_> = line
            .filter_map(|(i, r)| {
                let r = r.as_ref()?;
                let index = u8::try_from(i).ok()?;
                Some(Trainee {
                    circle: r.circle,
                    // `0x6cd8c0`.
                    cost: if r.time > 0 {
                        r.cost * r.left / r.time
                    } else {
                        0
                    },
                    left: r.left,
                    index: Some(index),
                    cancelled: self.queued.contains(&Command::CancelRecruit { index }),
                })
            })
            .collect();
        out.extend(self.queued.iter().filter_map(|c| {
            let &Command::RecruitSpy { circle } = c else {
                return None;
            };
            // The bare cost, as those already in line (no `SpyCost`).
            let recruit = self.state.spy_recruit(me, circle);
            Some(Trainee {
                circle,
                cost: recruit.as_ref().map_or(0, |r| r.cost),
                left: recruit.map_or(0, |r| r.left),
                index: None,
                cancelled: false,
            })
        }));
        out
    }

    /// Whether the office can take on another recruit (`0x446610`).
    fn room(&self, trainees: usize) -> bool {
        let places = self.me().map_or(0, |me| self.state.spy_places(me));
        i64::try_from(trainees).is_ok_and(|n| n < places)
    }

    /// The agents in `them` and their orders this turn.
    fn agents_there(&self, them: EmpireId) -> Vec<(u16, u8)> {
        let Some(me) = self.me() else {
            return Vec::new();
        };
        own_spies(self.state, me)
            .into_iter()
            .filter(|(_, s)| infiltrated(s) && s.target == Some(them))
            .map(|(slot, s)| (slot, spy_order(s, slot, self.queued).0))
            .collect()
    }

    /// Whether the agents in `them` are told to come home: one is enough
    /// (`0x446800`).
    fn recalled(&self, them: EmpireId) -> bool {
        let agents = self.agents_there(them);
        agents.iter().any(|(_, order)| *order == order::EXTRACT)
    }

    /// The picked row of a list, while it has one.
    fn picked(&self, picks: &Picks, list: List) -> Option<usize> {
        let count = self.count(list);
        match list {
            List::Council => Some(picks.leader.min(count.checked_sub(1)?)),
            List::Training => Some(picks.training.min(count.checked_sub(1)?)),
            List::Agents => {
                let field = picks.field?;
                let all = fields(self.state, self.me()?);
                all.iter().position(|(e, _)| *e == field)
            }
            List::Insert => {
                let to = picks.insert_to?;
                others(self.state, self.me()?).iter().position(|e| *e == to)
            }
            List::Spies => {
                let spy = picked_spy(self.state, self.player, picks)?;
                let all = listed_spies(self.state, self.me()?);
                all.iter().position(|(slot, _)| *slot == spy)
            }
        }
    }

    fn count(&self, list: List) -> usize {
        let Some(me) = self.me() else {
            return 0;
        };
        match list {
            List::Council => self.council().len(),
            List::Training => self.trainees().len(),
            List::Agents => fields(self.state, me).len(),
            List::Insert => others(self.state, me).len(),
            List::Spies => own_spies(self.state, me).len(),
        }
    }

    /// The rows of a list: what each puts in its template.
    fn rows(&self, picks: &Picks, list: List) -> Vec<View> {
        let Some(me) = self.me() else {
            return Vec::new();
        };
        let picked = self.picked(picks, list);
        let lit = list.parts().lit;
        let mut rows: Vec<View> = match list {
            List::Council => {
                let all = self.council();
                let all = all.iter().enumerate();
                all.map(|(i, l)| card(l, picked == Some(i))).collect()
            }
            List::Training => self.training_rows(),
            List::Agents => {
                let all = fields(self.state, me).into_iter();
                all.map(|(e, n)| self.empire_row(e, n)).collect()
            }
            List::Insert => {
                let spies = own_spies(self.state, me);
                let all = others(self.state, me).into_iter();
                all.map(|e| self.empire_row(e, agents_in(&spies, e)))
                    .collect()
            }
            List::Spies => {
                let all = listed_spies(self.state, me);
                all.iter()
                    .map(|(slot, s)| self.spy_line(*slot, s))
                    .collect()
            }
        };
        if let (true, Some(v)) = (list != List::Council, picked.and_then(|p| rows.get_mut(p))) {
            v.tiles.insert(lit.into(), "c4white_semi".into());
        }
        rows
    }

    /// Each trainee's circle, what is left to pay, and the turns till it is
    /// done: one trains at a time, so they add up (`0x4457a0`). One told to
    /// go is dark red (`0x4454c0`).
    fn training_rows(&self) -> Vec<View> {
        let mut turns = 0;
        let rows = self.trainees().into_iter().map(|t| {
            turns += t.left;
            let mut v = View::default();
            for (rect, words) in [
                ("espRInfT", circle_name(self.strings, t.circle)),
                ("espRInCo", format!("{} AU", t.cost)),
                ("espRInTL", turns.to_string()),
            ] {
                v.texts.insert(rect.into(), words);
                let colour = if t.cancelled { DARK_RED } else { BLACK };
                v.colours.insert(rect.into(), colour);
            }
            v
        });
        rows.collect()
    }

    /// An empire and the agents in it; its name is red while they are
    /// called home (`0x446980`).
    fn empire_row(&self, them: EmpireId, agents: usize) -> View {
        let mut v = View::default();
        let name = empire_name(self.state, them);
        v.texts.insert("espREmNa".into(), name);
        v.texts.insert(AGENTS_THERE.into(), agents.to_string());
        let colour = if self.recalled(them) { RED } else { BLACK };
        v.colours.insert("espREmNa".into(), colour);
        v
    }

    /// A spy, its circle, and what it is told to do or else is doing.
    fn spy_line(&self, slot: u16, s: &Spy) -> View {
        let mut v = View::default();
        let status = if spy_order(s, slot, self.queued).0 == order::NONE {
            activity(self.state, s, self.strings)
        } else {
            self.orders(slot, s)
        };
        for (rect, words) in [
            ("espRALNm", operative_name(self.state, s.name)),
            ("espRALCi", circle_name(self.strings, s.circle)),
            ("espRALSt", status),
        ] {
            v.texts.insert(rect.into(), words);
        }
        v
    }

    /// The words for a spy's orders (`0x448ba0`).
    fn orders(&self, slot: u16, s: &Spy) -> String {
        let (ord, target) = spy_order(s, slot, self.queued);
        match ord {
            order::INSERT => {
                let to = target.map(|t| empire_name(self.state, t));
                self.word("LDRSEOIN")
                    .replace("%value%", &to.unwrap_or_default())
            }
            order::EXTRACT => self.word("LDRSEORC"),
            order::RETIRE => self.word("LDRSEORT"),
            _ => self.word("LDRSEONC"),
        }
    }

    /// RECRUIT THIS SPY TYPE; the new one is picked (`0x444ff0`).
    pub fn recruit(&self, picks: &mut Picks) -> Vec<Act> {
        if !self.room(self.trainees().len()) {
            return Vec::new();
        }
        picks.training = usize::MAX;
        let circle = picks.circle();
        vec![Act::Queue(Command::RecruitSpy { circle })]
    }

    /// DELETE SELECTED, or RESUME TRAINING for one already told to go
    /// (`0x446790`). One taken on this turn leaves at once (`0x6ce7d0`).
    pub fn delete(&self, picks: &Picks) -> Vec<Act> {
        let all = self.trainees();
        let picked = self.picked(picks, List::Training);
        let Some(t) = picked.and_then(|p| all.get(p)) else {
            return Vec::new();
        };
        vec![match t.index {
            None => Act::Withdraw(Command::RecruitSpy { circle: t.circle }),
            Some(index) if t.cancelled => Act::Withdraw(Command::CancelRecruit { index }),
            Some(index) => Act::Queue(Command::CancelRecruit { index }),
        }]
    }

    /// RECALL AGENTS: every agent in the picked empire is told to come
    /// home; CANCEL RECALL leaves them with no orders (`0x446940`).
    pub fn recall(&self, picks: &Picks) -> Vec<Act> {
        let Some(them) = picks.field else {
            return Vec::new();
        };
        let agents = self.agents_there(them);
        if !self.recalled(them) {
            let home = |(spy, _)| Act::Queue(Command::ExtractSpy { spy });
            return agents.into_iter().map(home).collect();
        }
        let theirs = |c: &&Command| match c {
            Command::InsertSpy { spy, .. }
            | Command::ExtractSpy { spy }
            | Command::RetireSpy { spy } => agents.iter().any(|(slot, _)| slot == spy),
            _ => false,
        };
        let given = self.queued.iter().filter(theirs);
        given.cloned().map(Act::Withdraw).collect()
    }

    /// The retire box: retires the picked spy, or gives it back the orders
    /// it had (`0x448a40`).
    pub fn retire(&self, picks: &Picks) -> Vec<Act> {
        let spy = picked_spy(self.state, self.player, picks);
        let retire = spy.map(|spy| Command::RetireSpy { spy });
        let act = retire.map(|c| {
            if self.queued.contains(&c) {
                Act::Withdraw(c)
            } else {
                Act::Queue(c)
            }
        });
        act.into_iter().collect()
    }

    /// INSERT AGENT: the picked spy, at home, goes into the picked empire.
    pub fn insert(&self, picks: &Picks) -> Vec<Act> {
        let spy = picked_spy(self.state, self.player, picks).filter(|s| self.at_home(*s));
        let (Some(spy), Some(target)) = (spy, picks.insert_to) else {
            return Vec::new();
        };
        vec![Act::Queue(Command::InsertSpy { spy, target })]
    }

    fn at_home(&self, slot: u16) -> bool {
        let Some(me) = self.me() else {
            return false;
        };
        let spies = own_spies(self.state, me);
        let spy = spies.iter().find(|(i, _)| *i == slot);
        spy.is_some_and(|(_, s)| s.status == status::BENCH)
    }

    /// DISMISS SELECTED LEADER, or CANCEL DISMISS ORDER (`0x443ae0`).
    pub fn dismiss(&self, picks: &Picks) -> Vec<Act> {
        let all = self.council();
        let picked = self.picked(picks, List::Council);
        let Some(l) = picked.and_then(|p| all.get(p)) else {
            return Vec::new();
        };
        let gone = Command::DismissLeader { place: l.place };
        vec![if l.dismissed {
            Act::Withdraw(gone)
        } else {
            Act::Queue(gone)
        }]
    }

    /// The scroll bars of the lists in `layout`: with all of a list shown,
    /// or nothing in it, there is no thumb and the arrows are greyed.
    pub fn bars(&self, layout: &Layout, picks: &Picks, view: &mut View) {
        for &list in List::within(&layout.name) {
            let Some(bar) = screen::bar_name(layout, list.parts().frame) else {
                continue;
            };
            let fit = list.fit(layout, self.count(list));
            picks.bars[list as usize].show_thumb(&bar, fit, view);
        }
    }

    /// The lists in the panel `layout` at `origin`, drawn over it.
    pub fn pieces(
        &self,
        picks: &Picks,
        layouts: &Layouts,
        (layout, origin): (&Layout, [f32; 2]),
        view: &View,
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let areas = screen::areas(layout, origin, view);
        for &list in List::within(&layout.name) {
            let parts = list.parts();
            let (Some(room), Some(row)) = (
                named(&areas, parts.rows),
                layouts.get(&parts.template.to_ascii_lowercase()),
            ) else {
                continue;
            };
            let Some(root) = row.roots().next() else {
                continue;
            };
            let mut size = root.size().unwrap_or_default();
            let flags = match (list, self.me()) {
                (List::Agents, Some(me)) => {
                    fields(self.state, me).into_iter().map(|f| f.0).collect()
                }
                (List::Insert, Some(me)) => others(self.state, me),
                _ => Vec::new(),
            };
            let rows = self.rows(picks, list);
            let fit = list.fit(layout, rows.len());
            let above = picks.bars[list as usize].above(fit);
            let mut drawn = Vec::new();
            for (n, mut v) in rows.into_iter().enumerate() {
                let d = list.offset(n, size);
                let y = d[1] - above;
                if y + size[1] <= 0.0 || y >= fit.room {
                    continue;
                }
                let at = [room.at[0] + d[0], room.at[1] + y];
                if list != List::Council {
                    // A row is as wide as its list (`0x446000`).
                    size[0] = room.size[0];
                    v.sizes.insert(parts.lit.into(), size);
                    if let Some(own) = root.size() {
                        // The count keeps to the right edge (its `AUTOPOS`).
                        let wider = size[0] - own[0];
                        v.shift.insert(AGENTS_THERE.into(), [wider, 0.0]);
                    }
                }
                drawn.extend(screen::lay_out_node_at(row, root, at, &v, paint));
                if list != List::Council {
                    let frame = named(&areas, parts.frame).unwrap_or(room);
                    screen::row_shown(parts.rows, at, size, &inside(frame, room));
                }
                if let Some(e) = flags.get(n) {
                    // `espREmCo`: the empire's flag in its colour.
                    let at = [at[0] + 8.0, at[1] + 7.0];
                    drawn.extend(large_flag(self.state, *e, at, paint));
                }
            }
            match named(&areas, parts.frame) {
                Some(frame) if list != List::Council => {
                    out.extend(scroll_bar::within(drawn, &inside(frame, room)));
                }
                _ => out.extend(drawn),
            }
        }
        if let Some(menu) = self.menu(picks, &areas) {
            out.extend(menu.pictures(paint));
        }
        out
    }

    /// The circles' list, while it is open.
    pub fn menu(&self, picks: &Picks, areas: &[Area]) -> Option<Dropdown> {
        let area = named(areas, CIRCLE_BOX).filter(|_| picks.menu)?;
        let lines = (1..=LAST_CIRCLE).map(|c| Item::from(circle_name(self.strings, c)));
        let picked = usize::from(picks.circle() - 1);
        Some(Dropdown::open(area.at, area.size, lines.collect(), picked))
    }

    /// What a press at `q` hits of the lists in the panel `layout`, laid
    /// out as `areas`.
    pub fn list_at(
        &self,
        picks: &Picks,
        layouts: &Layouts,
        layout: &Layout,
        areas: &[Area],
        q: [f32; 2],
    ) -> Option<Pressed> {
        for &list in List::within(&layout.name) {
            let parts = list.parts();
            let Some(frame) = named(areas, parts.frame).filter(|a| a.contains(q)) else {
                continue;
            };
            let rows = named(areas, parts.rows)?;
            let count = self.count(list);
            let fit = list.fit(layout, count);
            let bar = picks.bars[list as usize];
            let right = frame.at[0] + frame.size[0];
            if list != List::Council && q[0] >= right - screen::SCROLL_ARROW {
                let y = q[1] - frame.at[1];
                return Some(Pressed::Bar(list, bar.press(y, fit)));
            }
            let row = layouts.get(&parts.template.to_ascii_lowercase())?;
            let mut size = row.roots().next()?.size()?;
            if list != List::Council {
                size[0] = rows.size[0];
            }
            let above = bar.above(fit);
            let hit = (0..count).find(|n| {
                let d = list.offset(*n, size);
                let at = [rows.at[0] + d[0], rows.at[1] + d[1] - above];
                (at[0]..at[0] + size[0]).contains(&q[0]) && (at[1]..at[1] + size[1]).contains(&q[1])
            });
            return hit.map(|n| Pressed::Row(list, n));
        }
        None
    }

    /// A row of a list is pressed.
    pub fn pick(&self, picks: &mut Picks, list: List, row: usize) {
        screen::set_pressed(screen::LIST_PICK);
        match list {
            List::Council => {
                picks.leader = row;
                picks.about = Bar::default();
            }
            List::Training => picks.training = row,
            List::Agents => picks.field = field_row(self.state, self.player, row),
            List::Insert => picks.insert_to = empire_row(self.state, self.player, row),
            List::Spies => {
                picks.spy = spy_row(self.state, self.player, row);
                picks.no_spy = false;
                picks.inserting = false;
            }
        }
    }

    /// Moves a list by `by` presses of its arrow.
    pub fn scroll(&self, picks: &mut Picks, layout: &Layout, list: List, by: isize) {
        let fit = list.fit(layout, self.count(list));
        let bar = &mut picks.bars[list as usize];
        *bar = bar.step(by, fit);
    }
}

impl Picks {
    /// A list's bar goes where a press on it put it ([`Pressed::Bar`]).
    pub fn put(&mut self, list: List, bar: Bar) {
        self.bars[list as usize] = bar;
    }

    /// Scrolls LIST OF SPIES, laid out by `layout`, to the spy picked, if
    /// its line is not in the box.
    pub fn show_spy(&mut self, state: &GameState, player: Option<EmpireId>, layout: &Layout) {
        let Some(me) = shown_empire(state, player) else {
            return;
        };
        let spies = listed_spies(state, me);
        let Some(line) = spies.iter().position(|(slot, _)| self.spy == Some(*slot)) else {
            return;
        };
        let fit = List::Spies.fit(layout, spies.len());
        let high = fit.tall / spies.len() as f32;
        let (top, above) = (
            line as f32 * high,
            self.bars[List::Spies as usize].above(fit),
        );
        if top < above || top + high > above + fit.room {
            self.put(List::Spies, Bar::at(top, fit));
        }
    }

    /// The wheel turned `by` presses of an arrow over the text on the leader.
    pub fn scroll_about(&mut self, by: isize) {
        self.about = screen::scroll_step(ABOUT, self.about, by);
    }

    /// A press at `q` on the text on the leader's scroll bar: whether it
    /// was there.
    pub fn press_about(&mut self, areas: &[Area], q: [f32; 2]) -> bool {
        let mut boxes = areas.iter().filter(|a| a.size == ABOUT_SIZE);
        let Some(bar) = boxes.find(|a| a.contains(q)) else {
            return false;
        };
        if q[0] >= bar.at[0] + bar.size[0] - screen::SCROLL_ARROW {
            self.about = screen::bar_pressed(q[1] - bar.at[1], ABOUT, self.about);
        }
        true
    }
}

/// Whether `q` is on the box with the text on the leader.
pub fn on_about(areas: &[Area], q: [f32; 2]) -> bool {
    areas.iter().any(|a| a.size == ABOUT_SIZE && a.contains(q))
}

/// Whether `a` is DISMISS SELECTED LEADER.
pub fn is_dismiss(a: &Area) -> bool {
    a.name == "EUINRect" && a.size == DISMISS_SIZE
}

type Layouts = std::collections::HashMap<String, Layout>;

/// The rows' words: black, dark red (`0x4454c0`, 20,0,5 of 31) and red.
const BLACK: [u8; 3] = [0; 3];
const DARK_RED: [u8; 3] = [165, 0, 41];
const RED: [u8; 3] = [255, 0, 0];

/// The part of the box `frame` that its `rows` show in: as far from its foot
/// as from its top.
fn inside(frame: &Area, rows: &Area) -> Area {
    let edge = rows.at[1] - frame.at[1];
    let mut area = frame.clone();
    area.at[1] += edge;
    area.size[1] -= 2.0 * edge;
    area
}

fn named<'a>(areas: &'a [Area], name: &str) -> Option<&'a Area> {
    areas.iter().find(|a| a.name == name)
}

/// A leader's card (`0x444290`): the portrait, the three signs and the
/// name, in a frame that says whether it is picked and told to go
/// (`0x444130`).
fn card(l: &Councillor<'_>, picked: bool) -> View {
    let mut v = View::default();
    let frame = match (picked, l.dismissed) {
        (false, false) => "c4vii_wb_1pb",
        (false, true) => "c4black_wb_2pb",
        (true, false) => "c4iii_wb_1pb",
        (true, true) => "c4x2_1pb",
    };
    v.tiles.insert("leaRecoR".into(), frame.into());
    v.pictures
        .insert("EUINRect@2,2".into(), sized(&l.rule.picture, "SML"));
    for (at, y) in [8, 46, 84].into_iter().enumerate() {
        let sign = l.rule.icons.get(at).map_or("", |s| &s.0);
        v.pictures
            .insert(format!("EUINRect@127,{y}"), sized(sign, "sm"));
    }
    v.texts.insert("@9,124".into(), l.name.to_owned());
    v
}

/// The LEADERS tab: the High Council and the picked leader's details
/// (`0x4444f0`).
pub fn leaders_content(office: &Office<'_>, picks: &Picks) -> ScreenContent {
    let mut c = ScreenContent::default();
    if office.me().is_none() {
        return c;
    }
    let council = office.council();
    let v = &mut c.view;
    let header = if council.is_empty() {
        office.word("LDRSPHCO")
    } else {
        let count = council.len().to_string();
        office.word("LDRSCOUN").replace("%value%", &count)
    };
    v.texts.insert("_leftbox//@15,13".into(), header);
    let picked = office.picked(picks, List::Council);
    let shown = picked.and_then(|p| council.get(p));
    let name = shown.map_or("", |l| l.name).to_owned();
    let about = shown.map(|l| office.word(&l.rule.description).replace("%Value1%", &name));
    v.texts.insert("leaRSLeI//@3,3".into(), name);
    v.texts.insert(ABOUT.into(), about.unwrap_or_default());
    if shown.is_some() {
        v.scroll.insert(ABOUT.into(), picks.about);
    }
    for (at, y) in [21, 98, 172].into_iter().enumerate() {
        let sign = shown.and_then(|l| l.rule.icons.get(at));
        let sign = sign.filter(|(_, words)| !words.is_empty() && words != "NONE");
        let words = sign.map(|(_, words)| office.word(words));
        v.texts
            .insert(format!("leaRSLeI//@70,{y}"), words.unwrap_or_default());
        let place = format!("EUINRect@14,{y}");
        match sign {
            Some((picture, _)) => {
                v.pictures.insert(place, sized(picture, "lg"));
            }
            // Its black square goes too.
            None => v.hide.push(place),
        }
    }
    let portrait = shown.map_or(String::new(), |l| sized(&l.rule.picture, "LRG"));
    v.pictures.insert("EUINRect@2,2".into(), portrait);
    let button = match shown {
        Some(l) if l.dismissed => "LDRSDISC",
        _ => "LDRSDISL",
    };
    v.texts.insert("@16,12".into(), office.word(button));
    if shown.is_none() {
        v.buttons.insert(DISMISS.into(), 3);
    }
    c
}

/// The spies' upkeep this turn (office slot 30), as the ledger shows it.
pub fn upkeep(state: &GameState, me: EmpireId) -> i64 {
    match (&state.races, state.spies.office(me), state.empire(me)) {
        (Some(rules), Some(office), Some(e)) => office
            .spies
            .iter()
            .flatten()
            .map(|s| moo3_sim::spies::upkeep(&rules.spies, office, s, e.heavy_foot))
            .sum(),
        _ => 0,
    }
}

/// The ESPIONAGE tab's left half and AGENTS IN THE FIELD.
pub fn espionage_content(office: &Office<'_>, picks: &Picks) -> ScreenContent {
    let (state, strings) = (office.state, office.strings);
    let mut c = ScreenContent::default();
    let Some(me) = office.me() else {
        return c;
    };
    let circle = picks.circle();
    let v = &mut c.view;
    let words = strings
        .and_then(|s| s.list("EsMCi"))
        .and_then(|l| l.get(usize::from(circle)))
        .cloned()
        .unwrap_or_default();
    // The box names the circle, as the original's (no cost: cthis's
    // screenshots).
    v.texts
        .insert(CIRCLE_BOX.into(), circle_name(strings, circle));
    v.texts.insert(CIRCLE_TEXT.into(), words);
    v.texts
        .insert(UPKEEP.into(), format!("{} AU", upkeep(state, me)));
    let trainees = office.trainees();
    // 1.3 asks every time it draws them (`docs/original-bugs.md`, 158, 176).
    let checked = picks.checked || !state.edition.is_original();
    if checked && !office.room(trainees.len()) {
        v.buttons.insert(RECRUIT.into(), 3);
    }
    let picked = office.picked(picks, List::Training);
    let button = match picked.and_then(|p| trainees.get(p)) {
        Some(t) if t.cancelled => "LDRSEDCA",
        Some(_) => "LDRSEDES",
        None => {
            // Not checked as the screen opens either (`0x4451c0`).
            if checked {
                v.buttons.insert(DELETE.into(), 3);
            }
            "LDRSEDES"
        }
    };
    v.texts
        .insert(format!("{DELETE}//@12,4"), office.word(button));
    if picks.spy_list {
        v.hide.push(AGENTS_PANEL.into());
        return c;
    }
    // RECALL AGENTS is greyed until an empire is picked.
    if office.picked(picks, List::Agents).is_none() {
        v.buttons.insert(RECALL.into(), 3);
    }
    let back = picks.field.is_some_and(|them| office.recalled(them));
    let button = if back { "LDRSECRE" } else { "LDRSEREC" };
    v.texts
        .insert(format!("{RECALL}//@12,4"), office.word(button));
    c
}

/// The empire on row `row` of AGENTS IN THE FIELD.
pub fn field_row(state: &GameState, player: Option<EmpireId>, row: usize) -> Option<EmpireId> {
    let me = shown_empire(state, player)?;
    fields(state, me).get(row).map(|(them, _)| *them)
}

/// The empire on row `row` of AGENT INSERTION.
pub fn empire_row(state: &GameState, player: Option<EmpireId>, row: usize) -> Option<EmpireId> {
    let me = shown_empire(state, player)?;
    others(state, me).get(row).copied()
}

/// The spy on row `row` of LIST OF SPIES.
pub fn spy_row(state: &GameState, player: Option<EmpireId>, row: usize) -> Option<u16> {
    let me = shown_empire(state, player)?;
    listed_spies(state, me).get(row).map(|(slot, _)| *slot)
}

/// The spy LIST OF SPIES has picked: the one clicked, else the first (the
/// list opens with its first line picked, `0x445b70`).
pub fn picked_spy(state: &GameState, player: Option<EmpireId>, picks: &Picks) -> Option<u16> {
    if picks.no_spy {
        return None;
    }
    let me = shown_empire(state, player)?;
    let spies = listed_spies(state, me);
    let slot = |i: &(u16, &Spy)| i.0;
    let clicked = spies.iter().map(slot).find(|s| picks.spy == Some(*s));
    clicked.or_else(|| spies.first().map(slot))
}

/// LIST OF SPIES and the picked agent's details (`0x447cb0`; `0x4479b0`
/// with no spy).
pub fn spy_list_content(office: &Office<'_>, picks: &Picks) -> ScreenContent {
    let (state, strings) = (office.state, office.strings);
    let mut c = ScreenContent::default();
    let Some(me) = office.me() else {
        return c;
    };
    let spies = own_spies(state, me);
    let picked = picked_spy(state, office.player, picks);
    let v = &mut c.view;
    let picked = picked.and_then(|p| spies.iter().find(|(slot, _)| *slot == p));
    let texts = match picked {
        Some((slot, s)) => {
            let f = state.spy_figures(me, s);
            [
                operative_name(state, s.name),
                circle_name(strings, s.circle),
                activity(state, s, strings),
                office.orders(*slot, s),
                f.cloak.to_string(),
                f.luck.to_string(),
                f.dagger.to_string(),
                f.loyalty.to_string(),
            ]
        }
        None => ["", "", "", "", "0", "0", "0", "0"].map(str::to_owned),
    };
    let rects = [
        "espRRCod", "espRRCir", "espRRAct", "espRROrd", "espRRClo", "espRRLuc", "espRRDag",
        "espRRLoy",
    ];
    for (rect, words) in rects.into_iter().zip(texts) {
        v.texts.insert(rect.into(), words);
    }
    let retired =
        picked.is_some_and(|(slot, s)| spy_order(s, *slot, office.queued).0 == order::RETIRE);
    v.checks.insert(RETIRE.into(), retired);
    if picked.is_none() {
        v.buttons.insert(RETIRE.into(), 3);
    }
    // Only a spy at home can be put into an empire (`0x448920`).
    if !picked.is_some_and(|(slot, _)| office.at_home(*slot)) {
        v.buttons.insert(INSERTION_TAB.into(), 3);
    }
    if let Some(picture) = picked.and_then(|_| agent_picture(state, me)) {
        v.pictures.insert(AGENT_PICTURE.into(), picture);
    }
    c
}

/// AGENT INSERTION: INSERT AGENT is greyed until an empire is picked.
pub fn insertion_content(office: &Office<'_>, picks: &Picks) -> ScreenContent {
    let mut c = ScreenContent::default();
    if office.picked(picks, List::Insert).is_none() {
        c.view.buttons.insert(INSERT.into(), 3);
    }
    c
}

/// Whether the picked spy can be put into an empire.
pub fn can_insert(office: &Office<'_>, picks: &Picks) -> bool {
    picked_spy(office.state, office.player, picks).is_some_and(|s| office.at_home(s))
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

    fn game() -> GameState {
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        GameState::with_empires(4, &GalaxyConfig::default(), &setups)
    }

    /// Puts `a` and `b` in contact.
    pub fn meet(state: &mut GameState, a: EmpireId, b: EmpireId) {
        use moo3_sim::diplomacy as d;
        let party = |id| d::Party {
            id,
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
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        if let Some(r) = state.diplomacy.relation_mut(a, b) {
            r.contact = 1;
            return;
        }
        let r = d::new_relation(
            &moo3_data::rules::DiplomacyRules::default(),
            &party(lo),
            &party(hi),
            1,
        );
        let rel = &mut state.diplomacy.relations;
        let at = rel.partition_point(|x| x.empires < (lo, hi));
        rel.insert(at, r);
    }

    /// Gives `me` a spy on the bench and one abroad in `them`.
    fn with_spies(state: &mut GameState, me: EmpireId, them: EmpireId) {
        let rules = moo3_data::rules::SpyRules::default();
        let recruit = moo3_sim::spies::Recruit {
            circle: 2,
            ..Default::default()
        };
        let mut rng = moo3_core::GameRng::new(1);
        let office = state.spies.office_mut(me);
        let home = moo3_sim::spies::new_spy(&rules, office, me, &recruit, &mut rng);
        let mut away = moo3_sim::spies::new_spy(&rules, office, me, &recruit, &mut rng);
        away.status = status::FIELD;
        away.target = Some(them);
        office.spies = vec![Some(home), None, Some(away)];
    }

    fn office<'a>(state: &'a GameState, me: EmpireId, queued: &'a [Command]) -> Office<'a> {
        Office {
            state,
            player: Some(me),
            queued,
            strings: None,
        }
    }

    /// Gives `me` recruits in training: circles 1, 2, ... of 8 turns and
    /// 160 AU, the first half done.
    fn with_recruits(state: &mut GameState, me: EmpireId, n: u8) {
        let recruit = |i: u8| moo3_sim::spies::Recruit {
            circle: i + 1,
            time: 8,
            left: if i == 0 { 4 } else { 8 },
            cost: 160,
            ..Default::default()
        };
        state.spies.office_mut(me).queue = (0..n).map(|i| Some(recruit(i))).collect();
    }

    #[test]
    fn the_training_line_adds_up_the_turns_and_deletes_and_resumes() {
        let mut state = game();
        let me = state.empires[1].id;
        with_recruits(&mut state, me, 2);
        let o = office(&state, me, &[]);
        let mut picks = Picks::default();
        let rows = o.rows(&picks, List::Training);
        let cells = |v: &View| (v.texts["espRInCo"].clone(), v.texts["espRInTL"].clone());
        assert_eq!(cells(&rows[0]), ("80 AU".into(), "4".into()));
        assert_eq!(cells(&rows[1]), ("160 AU".into(), "12".into()));
        // The list opens on its first row.
        assert!(rows[0].tiles.contains_key("espRInfo"));
        assert!(!rows[1].tiles.contains_key("espRInfo"));
        picks.training = 1;
        let gone = Command::CancelRecruit { index: 1 };
        assert_eq!(o.delete(&picks), [Act::Queue(gone.clone())]);
        // It stays in the line, red, and can be taken back.
        let queued = [gone.clone()];
        let o = office(&state, me, &queued);
        let rows = o.rows(&picks, List::Training);
        assert_eq!(rows[1].colours["espRInfT"], DARK_RED);
        let c = espionage_content(&o, &picks);
        assert_eq!(c.view.texts["espRDeTr//@12,4"], "LDRSEDCA");
        assert_eq!(o.delete(&picks), [Act::Withdraw(gone)]);
    }

    #[test]
    fn a_recruit_taken_on_this_turn_leaves_at_once() {
        let state = game();
        let me = state.empires[1].id;
        let queued = [Command::RecruitSpy { circle: 3 }];
        let o = office(&state, me, &queued);
        let picks = Picks {
            training: usize::MAX,
            ..Picks::default()
        };
        assert_eq!(o.rows(&picks, List::Training).len(), 1);
        assert_eq!(o.delete(&picks), [Act::Withdraw(queued[0].clone())]);
        // Without rules there is no room for another.
        assert_eq!(o.recruit(&mut picks.clone()), []);
        // Its button is lit all the same until something is pressed.
        let c = espionage_content(&o, &picks);
        assert_eq!(c.view.buttons.get(RECRUIT), None);
        let pressed = Picks {
            checked: true,
            ..picks.clone()
        };
        let c = espionage_content(&o, &pressed);
        assert_eq!(c.view.buttons.get(RECRUIT), Some(&3));
        // An empty line's button is greyed once something is pressed, and
        // RECALL AGENTS from the start.
        let c = espionage_content(&office(&state, me, &[]), &pressed);
        assert_eq!(c.view.buttons.get(DELETE), Some(&3));
        let c = espionage_content(&office(&state, me, &[]), &picks);
        assert_eq!(c.view.buttons.get(DELETE), None);
        assert_eq!(c.view.buttons.get(RECALL), Some(&3));
    }

    /// The tab opened from LEADERS greys RECRUIT THIS SPY TYPE on a full
    /// line; the screen opened on it does not.
    #[test]
    fn espionage_opened_from_leaders_has_its_button_checked() {
        let mut picks = Picks::first();
        picks.open_espionage();
        assert!(!picks.checked, "it was open already");
        picks.open_leaders();
        assert!(!picks.checked);
        picks.open_espionage();
        assert!(picks.espionage && picks.checked);
    }

    #[test]
    fn spies_are_listed_inserted_recalled_and_retired() {
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        with_spies(&mut state, me, them);
        // Spies go only into empires the player has met.
        meet(&mut state, me, them);
        let o = office(&state, me, &[]);
        let mut picks = Picks {
            spy_list: true,
            ..Picks::default()
        };
        // Spies abroad come first; the empty slot is skipped.
        assert_eq!(o.rows(&picks, List::Spies).len(), 2);
        assert_eq!(spy_row(&state, Some(me), 0), Some(2));
        assert_eq!(spy_row(&state, Some(me), 1), Some(0));
        // The list opens on its first spy; one abroad cannot be put in.
        assert_eq!(picked_spy(&state, Some(me), &picks), Some(2));
        assert!(!can_insert(&o, &picks));
        o.pick(&mut picks, List::Spies, 1);
        assert!(can_insert(&o, &picks));
        assert_eq!(insertion_content(&o, &picks).view.buttons[INSERT], 3);
        o.pick(&mut picks, List::Insert, 0);
        assert_eq!(picks.insert_to, Some(them));
        let insert = Command::InsertSpy {
            spy: 0,
            target: them,
        };
        assert_eq!(o.insert(&picks), [Act::Queue(insert.clone())]);
        // Told to retire the box is ticked and says so; unticked, the spy
        // has the orders it had before.
        let retire = Command::RetireSpy { spy: 0 };
        assert_eq!(o.retire(&picks), [Act::Queue(retire.clone())]);
        let queued = [insert, retire.clone()];
        let o = office(&state, me, &queued);
        let shown = spy_list_content(&o, &picks);
        assert_eq!(shown.view.checks.get(RETIRE), Some(&true));
        assert_eq!(shown.view.texts["espRROrd"], "LDRSEORT");
        assert_eq!(o.retire(&picks), [Act::Withdraw(retire)]);
        let shown = spy_list_content(&office(&state, me, &queued[..1]), &picks);
        assert_eq!(shown.view.texts["espRROrd"], "LDRSEOIN");
    }

    /// ESPIONAGE opens on AGENTS IN THE FIELD each time, and a SitRep's
    /// link to a spy tells only on LIST OF SPIES, by the wrong number.
    #[test]
    fn espionage_opens_on_the_agents_in_the_field() {
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        with_spies(&mut state, me, them);
        // The rules here have no names to tell them apart by.
        let spies = &mut state.spies.office_mut(me).spies;
        for (n, spy) in (40..).zip(spies.iter_mut().flatten()) {
            spy.name = n;
        }
        let (id, me) = (me, Some(me));
        let mut picks = Picks::first();
        picks.shown(true);
        assert!(!picks.spy_list);
        open_spies(&state, me, &mut picks);
        office(&state, id, &[]).pick(&mut picks, List::Spies, 1);
        // It stays while the screen is up, and shuts with it or its tab.
        picks.shown(true);
        assert!(picks.spy_list);
        picks.open_leaders();
        picks.open_espionage();
        assert!(!picks.spy_list);
        assert_eq!(picked_spy(&state, me, &picks), Some(0));
        open_spies(&state, me, &mut picks);
        assert_eq!(picked_spy(&state, me, &picks), Some(0));
        picks.shown(false);
        picks.shown(true);
        assert!(!picks.spy_list);
        assert_eq!(picked_spy(&state, me, &picks), Some(2));
        // A link's number is the spy's place, 0 for a new spy, and taken for
        // a line: place 0 is on the second line, and place 2 past the last.
        // A spy who is gone changes nothing.
        let named = |place: usize| {
            let office = state.spies.office(id).unwrap();
            SpyLink::Named(office.spies[place].as_ref().unwrap().name)
        };
        for (link, spy) in [
            (SpyLink::Line(1), Some(0)),
            (SpyLink::Named(-5), Some(0)),
            (SpyLink::Line(0), Some(2)),
            (named(0), Some(2)),
            (named(2), None),
        ] {
            picks.linked = Some(link);
            open_spies(&state, me, &mut picks);
            assert_eq!(picked_spy(&state, me, &picks), spy, "{link:?}");
        }
        assert!(!can_insert(&office(&state, id, &[]), &picks));
        open_spies(&state, me, &mut picks);
        assert!(picks.no_spy);
        office(&state, id, &[]).pick(&mut picks, List::Spies, 0);
        assert_eq!(picked_spy(&state, me, &picks), Some(2));
    }

    /// In 1.3 a SitRep's link picks the spy it names, a full line greys
    /// RECRUIT THIS SPY TYPE at once and an empty one DELETE SELECTED.
    #[test]
    fn links_and_buttons_go_by_what_is_there_in_1_3() {
        let mut state = game();
        let (id, them) = (state.empires[1].id, state.empires[2].id);
        with_spies(&mut state, id, them);
        state.edition = moo3_sim::Edition::V1_3;
        let spies = &mut state.spies.office_mut(id).spies;
        for (n, spy) in (40..).zip(spies.iter_mut().flatten()) {
            spy.name = n;
        }
        let me = Some(id);
        let mut picks = Picks::default();
        let name = |place: usize| {
            let office = state.spies.office(id).unwrap();
            office.spies[place].as_ref().unwrap().name
        };
        for (link, spy) in [
            (SpyLink::Named(name(0)), 0),
            (SpyLink::Named(name(2)), 2),
            (SpyLink::Line(0), 0),
            (SpyLink::Line(2), 2),
            // One who is gone changes nothing.
            (SpyLink::Line(1), 2),
            (SpyLink::Named(-5), 2),
        ] {
            picks.linked = Some(link);
            open_spies(&state, me, &mut picks);
            assert_eq!(picked_spy(&state, me, &picks), Some(spy), "{link:?}");
        }
        // Without rules there is no room in the line.
        let c = espionage_content(&office(&state, id, &[]), &Picks::first());
        assert_eq!(c.view.buttons.get(DELETE), Some(&3));
        assert_eq!(c.view.buttons.get(RECRUIT), Some(&3));
        let line = &mut state.spies.office_mut(id).queue;
        let one = moo3_sim::spies::Recruit {
            circle: 1,
            time: 3,
            left: 3,
            cost: 9,
            ..Default::default()
        };
        line.push(Some(one));
        let c = espionage_content(&office(&state, id, &[]), &Picks::first());
        assert_eq!(c.view.buttons.get(DELETE), None);
        // The original's asks neither as the screen opens.
        state.edition = moo3_sim::Edition::Original;
        state.spies.office_mut(id).queue.clear();
        let c = espionage_content(&office(&state, id, &[]), &Picks::first());
        assert_eq!(c.view.buttons.get(DELETE), None);
        assert_eq!(c.view.buttons.get(RECRUIT), None);
    }

    #[test]
    fn agents_are_recalled_and_the_recall_is_taken_back() {
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        with_spies(&mut state, me, them);
        let mut picks = Picks::default();
        let o = office(&state, me, &[]);
        assert_eq!(o.recall(&picks), []);
        o.pick(&mut picks, List::Agents, 0);
        let home = Command::ExtractSpy { spy: 2 };
        assert_eq!(o.recall(&picks), [Act::Queue(home.clone())]);
        let queued = [home.clone()];
        let o = office(&state, me, &queued);
        assert_eq!(o.rows(&picks, List::Agents)[0].colours["espREmNa"], RED);
        let c = espionage_content(&o, &picks);
        assert_eq!(c.view.texts["espRReAg//@12,4"], "LDRSECRE");
        assert_eq!(o.recall(&picks), [Act::Withdraw(home)]);
    }

    #[test]
    fn agents_in_the_field_names_only_empires_with_one() {
        let mut state = game();
        let (me, met, them) = (
            state.empires[0].id,
            state.empires[1].id,
            state.empires[2].id,
        );
        with_spies(&mut state, me, them);
        meet(&mut state, me, met);
        meet(&mut state, me, them);
        let rows = |state: &GameState, list| -> Vec<_> {
            let rows = office(state, me, &[]).rows(&Picks::default(), list);
            let cells = |v: &View| (v.texts["espREmNa"].clone(), v.texts["espRSpNu"].clone());
            rows.iter().map(cells).collect()
        };
        let name = state.empires[2].name.clone();
        assert_eq!(rows(&state, List::Agents), [(name, "1".to_owned())]);
        assert_eq!(field_row(&state, Some(me), 0), Some(them));
        assert_eq!(field_row(&state, Some(me), 1), None);
        // AGENT INSERTION lists every empire met, with its count.
        let all = rows(&state, List::Insert);
        let counts: Vec<_> = all.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(counts, ["0", "1"]);
        // An agent in prison is not in the field.
        let office = state.spies.office_mut(me);
        office.spies[2].as_mut().unwrap().status = status::PRISON;
        assert!(rows(&state, List::Agents).is_empty());
    }

    #[test]
    fn a_spy_can_be_put_into_the_new_orions_once_met() {
        let mut state = game();
        let orions = moo3_sim::empire::NEW_ORIONS;
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        meet(&mut state, me, them);
        assert_eq!(empire_row(&state, Some(me), 0), Some(them));
        meet(&mut state, me, orions);
        assert_eq!(empire_row(&state, Some(me), 0), Some(orions));
        assert_eq!(empire_row(&state, Some(me), 1), Some(them));
        with_spies(&mut state, me, them);
        let picks = Picks {
            spy: Some(0),
            insert_to: Some(orions),
            ..Picks::default()
        };
        let insert = Command::InsertSpy {
            spy: 0,
            target: orions,
        };
        assert_eq!(office(&state, me, &[]).insert(&picks), [Act::Queue(insert)]);
    }

    /// On the original's own LIST OF SPIES the words AGENT INSERTION are grey
    /// while the picked spy is in the field, and not while at home.
    #[test]
    fn the_insertion_tabs_words_grey_for_a_spy_away() {
        use crate::image::Image;
        use crate::screen::{self, Painter, TextStyle, GREYED_WORDS};
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        struct Words(Vec<(String, Option<[u8; 3]>)>);
        impl Painter for Words {
            fn picture(&mut self, _: &str) -> Option<Image> {
                Some(Image::new(40, 80))
            }
            fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image> {
                self.0.push((line.to_uppercase(), style.colour));
                Some(Image::new(5, 5))
            }
        }
        let files = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
        let mut all = files.iter().flat_map(|(_, f)| &f.layouts);
        let layout = all.find(|l| l.name == SPIES_TAB).unwrap();
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        with_spies(&mut state, me, them);
        for (spy, grey) in [(0, false), (2, true)] {
            let picks = Picks {
                spy: Some(spy),
                ..Picks::default()
            };
            let c = spy_list_content(&office(&state, me, &[]), &picks);
            let mut words = Words(Vec::new());
            screen::lay_out(layout, [0.0; 2], &c.view, &mut words);
            let tab = words.0.iter().find(|(w, _)| w.contains("INSERTION"));
            let colour = tab.unwrap().1;
            assert_eq!(colour == Some(GREYED_WORDS), grey, "{spy}: {colour:?}");
        }
    }

    #[test]
    fn a_pick_stays_until_its_spy_is_gone() {
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        let picks = Picks::default();
        assert_eq!(picked_spy(&state, Some(me), &picks), None);
        let none = spy_list_content(&office(&state, me, &[]), &picks);
        assert_eq!(none.view.texts["espRRClo"], "0");
        assert_eq!(none.view.buttons.get(RETIRE), Some(&3));
        with_spies(&mut state, me, them);
        let clicked = Picks {
            spy: Some(2),
            ..picks
        };
        assert_eq!(picked_spy(&state, Some(me), &clicked), Some(2));
        state.spies.office_mut(me).spies[2] = None;
        assert_eq!(picked_spy(&state, Some(me), &clicked), Some(0));
    }

    #[test]
    fn an_empty_council_greys_its_button() {
        let state = game();
        let me = state.empires[1].id;
        let c = leaders_content(&office(&state, me, &[]), &Picks::default());
        assert_eq!(c.view.texts["_leftbox//@15,13"], "LDRSPHCO");
        assert_eq!(c.view.buttons.get(DISMISS), Some(&3));
        assert!(c.view.hide.contains(&"EUINRect@14,98".to_owned()));
    }

    #[test]
    fn a_leader_is_dismissed_and_the_order_taken_back() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = state.empires[1].id;
        let picks = Picks::default();
        state.empires[1].entourage = Default::default();
        state.empires[1].entourage[2] = Some(moo3_sim::leaders::Entourage {
            leader: 0,
            luck: 1,
            name: "Ann".into(),
        });
        let rule = state.races.as_deref().unwrap().leaders.entourage[0].clone();
        let o = office(&state, me, &[]);
        let c = leaders_content(&o, &picks);
        assert_eq!(c.view.texts["leaRSLeI//@3,3"], "Ann");
        let portrait = format!("{}LRG", rule.picture);
        assert_eq!(c.view.pictures["EUINRect@2,2"], portrait);
        assert!(rule.icons[0].0.starts_with("leader_"));
        let sign = format!("{}lg", rule.icons[0].0);
        assert_eq!(c.view.pictures["EUINRect@14,21"], sign);
        let gone = Command::DismissLeader { place: 2 };
        assert_eq!(o.dismiss(&picks), [Act::Queue(gone.clone())]);
        let queued = [gone.clone()];
        let o = office(&state, me, &queued);
        assert_eq!(leaders_content(&o, &picks).view.texts["@16,12"], "LDRSDISC");
        let card = &o.rows(&picks, List::Council)[0];
        assert_eq!(card.tiles["leaRecoR"], "c4x2_1pb");
        assert_eq!(o.dismiss(&picks), [Act::Withdraw(gone)]);
    }
}
