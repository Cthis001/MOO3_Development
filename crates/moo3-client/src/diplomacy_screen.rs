//! The foreign office's DIPLOMACY tab: the MESSAGES IN-BOX, Initiate New
//! Diplomatic Exchange and View Incoming Messages.
//!
//! The original builds each into the tab's rect (`DiploRct`): the in-box
//! at `0x4355a0`, a new exchange at `0x432480` and the incoming messages
//! at `0x434370`, the last two both in `FO_Diplomacy_NewMsg_panel`. See
//! `docs/reverse-engineering/ui-layouts.md`, "Foreign office: diplomacy".
//!
//! Nothing here changes the game: a click gives back a [`Command`], and
//! what has been sent this turn is read from the orders queued.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5cae60: Puts together an ambassador's words from the text tables.
// - 0x5cb590: Puts together an ambassador's words from the text tables.
// - 0x5cb620: Puts together an ambassador's words from the text tables.
// - 0x5cc8b0: Puts together an ambassador's words from the text tables.
// - 0x5cca70: Puts together an ambassador's words from the text tables.
// - 0x5ccc90: Puts together an ambassador's words from the text tables.
// - 0x5ccd10: Puts together an ambassador's words from the text tables.
// - 0x5ccfb0: Puts together an ambassador's words from the text tables.
// - 0x5cd020: Puts together an ambassador's words from the text tables.
// - 0x5cd090: Puts together an ambassador's words from the text tables.
// - 0x5cd230: Puts together an ambassador's words from the text tables.
// - 0x5cd700: Puts together an ambassador's words from the text tables.

use std::collections::{BTreeSet, HashMap};

use moo3_core::EmpireId;
use moo3_data::layout::{Kind, Layout, Node};
use moo3_sim::diplomacy::{self as d, status, Message};
use moo3_sim::exchange::{Goods, Item, MAX_ITEMS};
use moo3_sim::offers::{offers, Category, Offer};
use moo3_sim::{Command, GameState};

use crate::ambassador::{self, Dice, People};
use crate::ambassador_v13::{self, Sender, Terms};
use crate::clips::Viewed;
use crate::dropdown::{self, Dropdown};
use crate::image::Placed;
use crate::main_screen::{
    planet_name, race_code, relation_colour, relation_level, shown_empire, Names, RACE_CODES,
};
use crate::screen::{self, Area, Painter, TextStyle, View};
use crate::scroll_bar::{self, Bar};

/// The box of the list of answers or messages; its own text is the heading.
const LIST_HEADING: &str = "MsgOptsR";

/// The in-box, and the panel both kinds of exchange are laid out in.
pub const INBOX: &str = "FO_Diplomacy_MsgInbox_panel";
pub const EXCHANGE: &str = "FO_Diplomacy_NewMsg_panel";
/// Where the boxes go in the in-box, and its two buttons.
pub const INBOX_LIST: &str = "DipEmpsR";
pub const NEW_EXCHANGE: &str = "InitXchR";
pub const VIEW_INCOMING: &str = "ViewIncR";
/// The exchange panel's buttons.
pub const SEND: &str = "SndOffrR";
pub const RETURN: &str = "RetPrevR";
pub const EMPHASIS: &str = "MsgEmphR";
pub const PREVIOUS: &str = "PrevMsgR";
pub const NEXT: &str = "NextMsgR";
pub const VIEW_ITEMS: &str = "ViewItmR";
/// The trade pane, over the ambassador's picture.
pub const TRADE: &str = "TrdeItmR";
/// ADD SELECTED under each side's list: the player's, then theirs.
pub const ADD: [&str; 2] = ["MyAddTrR", "ThAddTrR"];
/// The lists' boxes, the rects the rows go in, their thumbs, and the
/// three chosen items' boxes: a side each.
const TRADE_LIST: [&str; 2] = ["MyTrdRct", "ThTrdRct"];
const TRADE_ROWS: [&str; 2] = ["MyTrdLst", "ThTrdLst"];
const CHOSEN: [&str; 2] = ["MyTrdItm", "ThTrdItm"];
const TYPE_LIST: &str = "MsgTrRct";
const TYPE_ROWS: &str = "MTypeLst";

/// The rows' templates: layout and rect.
const TYPE_HEADER: (&str, &str) = ("FO_Diplomacy_MsgTypeHeader_Template", "MTypHTmp");
const TYPE_TEXT: (&str, &str) = ("FO_Diplomacy_MsgTypeText_Template", "MTypTTmp");
const RESPONSE: (&str, &str) = ("FO_Diplomacy_MsgResponse_Template", "MRspnTmp");
const ITEM_HEADER: (&str, &str) = ("FO_Diplomacy_ExchangeHeader_Template", "MTypHTmp");
const ITEM_TEXT: (&str, &str) = ("FO_Diplomacy_ExchangeItem_Template", "ExItmTmp");
const ITEM_TRADED: (&str, &str) = ("FO_Diplomacy_ItemToTrade_Template", "TrdItemR");

/// How far in from the list the headers are, their arrow (`DinkButn`)
/// before them, and the rows under them: as measured on cthis's
/// screenshots of the original.
const INDENT: f32 = 8.0;
const BRANCH: f32 = 14.0;
/// The arrows before a tree's headers: white for the kinds, black for the
/// goods.
const ARROWS: [&str; 2] = ["but_turndownarrow2", "but_turndownarrow"];

/// The middle emphasis, `State` (or `Formal`), which every message starts
/// at.
pub const MIDDLE: u8 = 3;
const NEW_EMPHASIS: [&str; 7] = [
    "Beg", "Plead", "Reason", "State", "Argue", "Declare", "Demand",
];
const REPLY_EMPHASIS: [&str; 7] = [
    "Humble",
    "Appreciative",
    "Polite",
    "Formal",
    "Cool",
    "Cold",
    "Insulting",
];
const CATEGORIES: [&str; 6] = [
    "Establish Embassy",
    "Pronouncements",
    "Peace Offers",
    "Treaties",
    "Trade Agreements",
    "Exchanges",
];
const ITEM_CATEGORIES: [&str; 6] = [
    "Money",
    "Ships",
    "Planets",
    "Technology",
    "Pronouncements",
    "3rd Party Pronouncements",
];
const REPLIES: [&str; 5] = ["Refuse", "No Answer", "Stall", "Counter-offer", "Accept"];
const RELATIONSHIPS: [&str; 6] = [
    "Alliance",
    "Non-Aggression Pact",
    "Trade Agreement",
    "Diplomatic Channels",
    "Enforced Peace",
    "At War",
];

/// The ambassadors' still pictures (table `0x8f54c4`), in the order of
/// [`RACE_CODES`].
const AMBASSADORS: [&str; 17] = [
    "cynoid",
    "eoladi",
    "evon",
    "grendarl",
    "human",
    "imsaeis",
    "ithkul",
    "klackon",
    "meklar",
    "nommo",
    "psilon",
    "raas",
    "sakkra",
    "silicoid",
    "tachidi",
    "trilarian",
    "antaran",
];

/// Which of [`AMBASSADORS`] an empire's is.
fn ambassador_of(state: &GameState, them: EmpireId) -> Option<usize> {
    let code = race_code(state, them)?;
    RACE_CODES.iter().position(|r| *r == code)
}

fn still_of(ambassador: usize) -> Option<String> {
    let name = AMBASSADORS.get(ambassador)?;
    Some(format!("pic_dip_{name}00"))
}

/// What the screen reads to draw itself and to take a click.
#[derive(Clone, Copy)]
pub struct Game<'a> {
    pub state: &'a GameState,
    pub names: &'a Names,
    pub player: Option<EmpireId>,
    pub queued: &'a [Command],
}

/// The game's layouts, by their names in lower case.
pub type Layouts = HashMap<String, Layout>;

/// Which of the tab's panels shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Panel {
    #[default]
    Inbox,
    New,
    Incoming,
}

/// A row of the list on the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Category(Category),
    Offer(Offer),
    /// An answer, by its [`status`].
    Reply(u8),
}

/// What is picked on one side of the trade pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// A header, by its place in the string list `EXITM`.
    Category(usize),
    Goods(Goods),
    /// One of the three chosen items.
    Chosen(usize),
}

/// The message or answer being put together.
#[derive(Debug, Clone, PartialEq)]
struct Draft {
    row: Option<Row>,
    emphasis: u8,
    /// The emphasis drop-down is open.
    menu: bool,
    folded: BTreeSet<Category>,
    /// The items chosen: the player's to give, and theirs.
    chosen: [Vec<Goods>; 2],
    pick: [Option<Pick>; 2],
    /// A side whose button is grey, whatever is picked there, until the next
    /// click on an item of it: the other side's list was made afresh
    /// (`0x430850` greys both buttons).
    stale: [bool; 2],
    folded_items: [BTreeSet<usize>; 2],
    /// Items taken off the offer, which go to the end of their category.
    returned: [Vec<Goods>; 2],
    /// ITEMS BEING TRADED is open.
    traded: bool,
    /// How far the list on the left and each side's are scrolled.
    scroll: [Bar; 3],
}

impl Default for Draft {
    fn default() -> Self {
        Draft {
            row: None,
            emphasis: MIDDLE,
            menu: false,
            folded: BTreeSet::new(),
            chosen: Default::default(),
            pick: [None; 2],
            stale: [false; 2],
            folded_items: Default::default(),
            returned: Default::default(),
            traded: false,
            scroll: [Bar::default(); 3],
        }
    }
}

/// The DIPLOMACY tab: which panel shows, about whom, and what is picked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Exchange {
    pub panel: Panel,
    pub them: Option<EmpireId>,
    /// Which of their messages shows, from 0.
    pub page: usize,
    /// The turn the rest belongs to.
    turn: u32,
    draft: Draft,
    /// The messages looked at this turn, by sender and place in the read
    /// list: an empire's box glows until all of its are (`+0x38`).
    seen: BTreeSet<(EmpireId, u32)>,
}

/// What a click did besides changing the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Click {
    pub order: Option<Command>,
    /// Whose theme is to play from now on (`Some(None)`: nobody's), if
    /// that changes.
    pub theme: Option<Option<EmpireId>>,
}

/// An exchange or message sent this turn, read from the orders queued.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    kind: u8,
    against: Option<EmpireId>,
    emphasis: u8,
    items: [Vec<Goods>; 2],
}

/// The new exchange queued for `them`, if any: one an empire a turn.
fn sent(queued: &[Command], them: EmpireId) -> Option<Sent> {
    queued.iter().find_map(|c| match c {
        Command::SendMessage {
            to, kind, emphasis, ..
        } if *to == them => Some(Sent {
            kind: *kind,
            against: None,
            emphasis: *emphasis,
            items: Default::default(),
        }),
        Command::CallAlly {
            to,
            against,
            emphasis,
        } if *to == them => Some(Sent {
            kind: d::FULFILL_OBLIGATION,
            against: Some(*against),
            emphasis: *emphasis,
            items: Default::default(),
        }),
        Command::SendOffer {
            to,
            kind,
            emphasis,
            gives,
            asks,
        } if *to == them => Some(Sent {
            kind: *kind,
            against: None,
            emphasis: *emphasis,
            items: [gives.clone(), asks.clone()],
        }),
        _ => None,
    })
}

/// The answer queued to message `index` from `them`: its status, its
/// emphasis and what a counter-offer asks for.
fn answer(queued: &[Command], them: EmpireId, index: u32) -> Option<(u8, u8, Vec<Goods>)> {
    queued.iter().rev().find_map(|c| match c {
        Command::ReplyMessage {
            to,
            index: i,
            status,
            emphasis,
        } if *to == them && *i == index => Some((*status, *emphasis, Vec::new())),
        Command::CounterMessage {
            to,
            index: i,
            emphasis,
            asks,
        } if *to == them && *i == index => Some((status::COUNTER, *emphasis, asks.clone())),
        _ => None,
    })
}

/// The kinds' names, by the string ids of `ForeignRelations`' rows, whose
/// headings (`Exhange Items`) the game does not show.
const KIND_NAMES: [&str; 34] = [
    "DPEstEmb", "DPAttaby", "DPWarnin", "DPThreat", "DPCncEmb", "DPEndTrb", "DPImpSnc", "DPIncSnc",
    "DPEmbrgo", "DPEndTrA", "DPEndTrt", "DPEndYEm", "DPEasEmb", "DPEndYSc", "DPDecWar", "DPTribut",
    "DPCeasFr", "DPArmist", "DPPeaceT", "DPConSur", "DPUncSur", "DPNonAgg", "DPDefAll", "DPFllAll",
    "DPFulOff", "DPEconom", "DPImpEco", "DPIntell", "DPOpBrdT", "DPResear", "DPImpRes", "DP__Gift",
    "DPDemand", "DPExchng",
];

/// The empires the viewer is in contact with, in empire order.
pub fn diplomacy_empires(state: &GameState, viewer: EmpireId) -> Vec<EmpireId> {
    let met = |e: EmpireId| {
        let relation = state.diplomacy.relation(viewer, e);
        relation.is_some_and(|r| r.contact > 0)
    };
    state
        .empires
        .iter()
        .map(|e| e.id)
        .filter(|&e| e != viewer && met(e))
        .collect()
}

/// The empires with a box in the in-box: those alive the viewer is in
/// contact with.
fn boxed(state: &GameState, viewer: EmpireId) -> Vec<EmpireId> {
    let mut all = diplomacy_empires(state, viewer);
    all.retain(|e| state.empire(*e).is_some_and(|e| e.alive));
    all
}

/// The messages `viewer` read this turn, which all show in the in-box
/// (`0x43bf00`): those from `them`, and its own that `them` answered. By
/// their place in the read list (the index `ReplyMessage` takes).
pub fn incoming(state: &GameState, viewer: EmpireId, them: EmpireId) -> Vec<(u32, &Message)> {
    let read = state
        .diplomacy
        .relation(viewer, them)
        .and_then(|r| r.side(viewer))
        .map(|s| s.read.as_slice())
        .unwrap_or_default();
    read.iter()
        .enumerate()
        .filter_map(|(n, m)| Some((u32::try_from(n).ok()?, m)))
        .collect()
}

/// Whether a message wants an answer of `viewer` (`+0x44`, `0x43bf00`): a
/// pronouncement is only read, and so is a last answer to either side's
/// proposal. A gift does, though in the original it is given whatever the answer.
fn wants_answer(m: &Message, viewer: EmpireId) -> bool {
    let open = match m.status {
        status::REFUSED | status::NO_ANSWER | status::ACCEPTED => false,
        status::COUNTER => m.from == viewer,
        _ => true,
    };
    open && d::can_counter(m.kind)
}

/// The answers to a message, in the order of the string list `RSPNS`: No
/// Answer is never listed, and a counter-offer takes no counter-offer.
fn replies(m: &Message, viewer: EmpireId) -> Vec<u8> {
    if !wants_answer(m, viewer) {
        return Vec::new();
    }
    [
        status::REFUSED,
        status::STALL,
        status::COUNTER,
        status::ACCEPTED,
    ]
    .into_iter()
    .filter(|&s| s != status::COUNTER || (m.from != viewer && d::can_counter(m.kind)))
    .collect()
}

/// What a message trades, the viewer's side and then theirs: with a
/// counter-offer to the viewer's own proposal, what that wants besides.
fn traded(m: &Message, viewer: EmpireId) -> [Vec<Goods>; 2] {
    let goods = |l: &[Item]| -> Vec<Goods> { l.iter().map(|i| i.goods).collect() };
    let [given, asked] = [goods(&m.items[0]), goods(&m.items[1])];
    if m.from == viewer {
        let mut mine = given;
        mine.extend(goods(&m.counter));
        [mine, asked]
    } else {
        [asked, given]
    }
}

/// An item's category, by its place in the string list `EXITM`.
fn category(g: Goods) -> usize {
    match g {
        Goods::Planet { .. } => 2,
        Goods::Tech(_) => 3,
        Goods::Promise { against: None, .. } => 4,
        Goods::Promise { .. } => 5,
    }
}

impl Game<'_> {
    fn viewer(&self) -> Option<EmpireId> {
        shown_empire(self.state, self.player)
    }

    /// What the ambassador of `them` says of their message at `index`.
    ///
    /// The original puts every message of the turn into words at once, in
    /// empire order (`0x43bf00`), and some kinds repeat the row of the one
    /// before, so this goes through them all too.
    fn words(&self, them: EmpireId, index: u32) -> Option<String> {
        let me = self.viewer()?;
        let own = self.state.empire(me)?;
        let strings = &self.names.strings;
        let species = self.species(me)?;
        let (ruler, title) = own
            .ruler
            .as_ref()
            .map(|r| (r.name.full(), r.name.title.trim().to_owned()))
            .unwrap_or_default();
        let mine = self.empire(me);
        if !self.state.edition.is_original() {
            let name = self.empire(them);
            let people = People {
                them: &name,
                me: &mine,
                ruler: &ruler,
                title: &title,
                species,
            };
            return self.plain_words(people, me, (them, index));
        }
        let mut row = 0;
        let mut found = None;
        for from in boxed(self.state, me) {
            let name = self.empire(from);
            let people = People {
                them: &name,
                me: &mine,
                ruler: &ruler,
                title: &title,
                species,
            };
            for (n, m) in incoming(self.state, me, from) {
                let mut dice = Dice::new(ambassador::seed(self.state.turn, n, m));
                let words = &self.names.diplo;
                let said = ambassador::speak(words, strings, people, m, me, &mut dice, &mut row);
                if (from, n) == (them, index) {
                    found = said;
                }
            }
        }
        found
    }

    /// An empire's species, as the ambassadors' sheets name it.
    fn species(&self, id: EmpireId) -> Option<&str> {
        let own = self.state.empire(id)?;
        let race = self.state.races.as_deref()?.race_for(id, own.race);
        let strings = &self.names.strings;
        let species = race.and_then(|r| usize::try_from(r.race.species).ok())?;
        strings
            .list("SPECS")
            .and_then(|l| l.get(species))
            .map(String::as_str)
            .or_else(|| strings.get(&format!("SPECS{species:03X}")))
    }

    /// [`Game::words`] in a game of version 1.3: each message by itself.
    fn plain_words(
        &self,
        people: People,
        me: EmpireId,
        (them, index): (EmpireId, u32),
    ) -> Option<String> {
        let messages = incoming(self.state, me, them);
        let (_, m) = messages.into_iter().find(|(n, _)| *n == index)?;
        let ruler = self.state.empire(them)?.ruler.as_ref();
        let sender = Sender {
            species: self.species(them).unwrap_or_default(),
            nature: ruler.map_or(0, |r| r.nature),
            priority: ruler.map_or(0, |r| r.priority),
        };
        let mut terms = Terms::of(m, m.against.map(|e| self.empire(e)));
        let told = |side: &str, items: &[Item]| -> Vec<String> {
            items.iter().map(|i| self.told_goods(side, i)).collect()
        };
        terms.given = told("ours", &m.items[0]);
        terms.asked = told("yours", &m.items[1]);
        // The one who answers asks it of the one who proposed.
        let side = if m.from == me { "yours" } else { "ours" };
        terms.counter = told(side, &m.counter);
        let mut dice = Dice::new(ambassador::seed(self.state.turn, index, m));
        let (words, strings) = (&self.names.diplo, &self.names.strings);
        ambassador_v13::speak(words, strings, people, sender, &terms, m, me, &mut dice)
    }

    /// An item as an ambassador names it, whose side gives it ("ours") or
    /// is asked for it ("yours").
    fn told_goods(&self, side: &str, item: &Item) -> String {
        let (what, enemy) = match item.goods {
            Goods::Tech(_) => ("tech".to_owned(), None),
            Goods::Planet { .. } => ("planet".to_owned(), None),
            Goods::Promise {
                kind,
                against: None,
            } => (kind.to_string(), None),
            Goods::Promise {
                kind,
                against: Some(e),
            } => (format!("against.{kind}"), Some(self.empire(e))),
        };
        let tribute = d::whole_tribute(item);
        let name = self.goods(item.goods);
        ambassador_v13::goods(side, &what, name.trim(), enemy.as_deref(), tribute)
    }

    fn word(&self, key: &str, english: &str) -> String {
        self.names.strings.get(key).unwrap_or(english).to_owned()
    }

    fn listed(&self, list: &str, i: usize, english: &[&str]) -> String {
        let own = self.names.strings.list(list).and_then(|l| l.get(i));
        own.map(String::as_str)
            .or_else(|| english.get(i).copied())
            .unwrap_or_default()
            .to_owned()
    }

    fn empire(&self, id: EmpireId) -> String {
        let e = self.state.empire(id);
        e.map(|e| e.name.clone()).unwrap_or_default()
    }

    fn race(&self, id: EmpireId) -> String {
        crate::system_screen::empire_race(self.state, self.names, id).unwrap_or_default()
    }

    /// A kind of message's name.
    fn kind(&self, kind: u8) -> String {
        let key = KIND_NAMES.get(usize::from(kind));
        if let Some(name) = key.and_then(|k| self.names.strings.get(k)) {
            return name.trim().to_owned();
        }
        let rules = self.state.races.as_ref();
        let row = rules.and_then(|r| r.diplomacy.messages.get(usize::from(kind)));
        row.map_or_else(|| format!("Message {kind}"), |m| m.name.clone())
    }

    fn goods(&self, goods: Goods) -> String {
        match goods {
            Goods::Tech(app) => {
                let rules = self.state.races.as_ref();
                let rule = rules.and_then(|r| r.research.applications.get(usize::from(app)));
                rule.map_or_else(String::new, |a| {
                    self.names.techs.get(&a.id).unwrap_or(&a.id).clone()
                })
            }
            Goods::Planet { star, orbit } => {
                let star = star.0 as usize;
                let system = self.state.galaxy.systems.get(star).and_then(Option::as_ref);
                let at = system.and_then(|s| s.planets.iter().position(|p| p.orbit == orbit));
                at.map_or_else(String::new, |i| planet_name(self.state, star, i))
            }
            Goods::Promise { kind, against } => match against {
                Some(e) => format!("{}: {}", self.kind(kind), self.empire(e)),
                None => self.kind(kind),
            },
        }
    }

    /// How many ships are in an empire's task forces (`0x4319d0`), those
    /// away on an Antaran expedition left out: the original keeps them in
    /// a list of their own (empire `+0x274`).
    fn strength(&self, id: EmpireId) -> usize {
        ships_in_service(self.state, id)
    }

    fn worlds(&self, id: EmpireId) -> usize {
        let systems = self.state.galaxy.systems.iter().flatten();
        let planets = systems.flat_map(|s| &s.planets);
        planets.filter(|p| p.owner == Some(id)).count()
    }
}

fn ships_in_service(state: &GameState, id: EmpireId) -> usize {
    let forces = &state.fleets.task_forces;
    let home = |t: &moo3_core::TaskForceId| {
        let t = forces.get(t.0 as usize);
        t.is_some_and(|t| !t.expedition)
    };
    let ships = state.fleets.ships.iter();
    ships
        .filter(|s| s.owner == id && !s.gone && s.task_force.as_ref().is_some_and(home))
        .count()
}

/// Sets how far apart a list's rows are: `gap` under every row of a
/// branch, and a pixel under each branch.
fn spaced<T>(mut lines: Vec<Line<T>>, gap: f32) -> Vec<Line<T>> {
    let heads: Vec<bool> = lines.iter().map(|l| l.open.is_some()).collect();
    for (i, l) in lines.iter_mut().enumerate() {
        let last = heads.get(i + 1).copied().unwrap_or(true);
        let under = if heads[i] { 0.0 } else { gap };
        l.pitch = l.size[1] + under + f32::from(u8::from(last && heads[0]));
    }
    lines
}

/// How far apart the rows of the list in the box `name` are, a name of more
/// than one line making its row taller (`0x72bb00`): only the painter knows
/// how words wrap, so a click goes by the rows last drawn.
fn heights<T>(name: &str, lines: &[Line<T>]) -> Vec<f32> {
    let kept = scroll_bar::kept(name);
    if kept.len() == lines.len() {
        return kept;
    }
    lines.iter().map(|l| l.pitch).collect()
}

/// Works out [`heights`] and keeps them.
fn measure<T>(
    name: &'static str,
    lines: &[Line<T>],
    layouts: &Layouts,
    paint: &mut dyn Painter,
) -> Vec<f32> {
    let mut high = |l: &Line<T>| {
        let asked = layouts
            .get(&l.template.0.to_ascii_lowercase())
            .map_or(0.0, |t| {
                screen::asked_height(t, l.template.1, &l.words, paint)
            });
        l.pitch + (asked - l.size[1]).max(0.0)
    };
    let rows: Vec<f32> = lines.iter().map(&mut high).collect();
    scroll_bar::keep(name, rows.clone());
    rows
}

pub(crate) fn root<'a>(layouts: &'a Layouts, name: &str) -> Option<(&'a Layout, &'a Node)> {
    let layout = layouts.get(&name.to_ascii_lowercase())?;
    let node = layout.nodes.iter().find(|n| n.kind == Kind::Rect)?;
    Some((layout, node))
}

fn template_size(layouts: &Layouts, name: &str, english: [f32; 2]) -> [f32; 2] {
    root(layouts, name)
        .and_then(|(_, n)| n.size())
        .unwrap_or(english)
}

pub(crate) fn named<'a>(areas: &'a [Area], name: &str) -> Option<&'a Area> {
    areas.iter().find(|a| a.name == name)
}

/// A line of a list ready to draw or to click.
struct Line<T> {
    row: T,
    words: String,
    /// Its template and how far in it sits.
    template: (&'static str, &'static str),
    size: [f32; 2],
    /// From its top to the next row's, by the original's screenshots.
    pitch: f32,
    x: f32,
    /// A header's arrow: whether it is open.
    open: Option<bool>,
    picked: bool,
    /// Its help's words, if the game gives it any.
    help: String,
}

/// What a click on a list hit.
enum Hit<T> {
    /// The scroll bar was pressed.
    Scroll(Bar),
    /// A header's arrow.
    Fold(T),
    Row(T),
    Nothing,
}

fn list_hit<T: Copy>(lines: &[Line<T>], bar: Bar, area: &Area, q: [f32; 2]) -> Hit<T> {
    let heights = heights(&area.name, lines);
    let fit = scroll_bar::fit(area, &heights);
    let p = [q[0] - area.at[0], q[1] - area.at[1]];
    if scroll_bar::over(area, q) {
        return Hit::Scroll(bar.press(p[1], fit));
    }
    let row = scroll_bar::row_at(&heights, p[1] + bar.above(fit));
    let Some(line) = row.map(|i| &lines[i]) else {
        return Hit::Nothing;
    };
    if p[0] >= line.x {
        Hit::Row(line.row)
    } else if line.open.is_some() {
        Hit::Fold(line.row)
    } else {
        Hit::Nothing
    }
}

impl Exchange {
    /// The screen as it stands on `game`'s turn: who was picked and what
    /// was put together on an earlier turn is gone, and so is an exchange with an empire that
    /// is no more or out of contact.
    fn now(&self, game: &Game) -> Exchange {
        let mut x = self.clone();
        if x.turn != game.state.turn {
            x = Exchange {
                turn: game.state.turn,
                ..Exchange::default()
            };
        }
        let known = game
            .viewer()
            .map(|me| boxed(game.state, me))
            .unwrap_or_default();
        if x.them.is_some_and(|t| !known.contains(&t)) {
            x.them = None;
        }
        if x.them.is_none() {
            x.panel = Panel::Inbox;
        }
        if x.panel == Panel::Incoming && x.message(game).is_none() {
            x.panel = Panel::Inbox;
        }
        x
    }

    /// The DIPLOMACY tab chosen, or the foreign office opened at it
    /// (`0x435b10`): the in-box, with nobody picked.
    pub fn open(&mut self) {
        self.close();
        self.them = None;
    }

    /// Goes back to the in-box; the empire stays picked (`0x42fb30`).
    fn close(&mut self) {
        self.panel = Panel::Inbox;
        self.draft = Draft::default();
    }

    /// The two empires of the exchange.
    fn pair(&self, game: &Game) -> Option<(EmpireId, EmpireId)> {
        Some((game.viewer()?, self.them?))
    }

    /// The message shown, and its place in the read list.
    fn message<'a>(&self, game: &Game<'a>) -> Option<(u32, &'a Message)> {
        let (me, them) = self.pair(game)?;
        incoming(game.state, me, them).get(self.page).copied()
    }

    /// Whether what shows has been sent: it can be looked at only.
    fn locked(&self, game: &Game) -> bool {
        let Some(them) = self.them else {
            return true;
        };
        match self.panel {
            Panel::Inbox => true,
            Panel::New => sent(game.queued, them).is_some(),
            Panel::Incoming => self.message(game).is_none_or(|(i, m)| {
                !wants_answer(m, game.viewer().unwrap_or(m.to))
                    || answer(game.queued, them, i).is_some()
            }),
        }
    }

    /// What is picked, chosen and said: the draft's, or what was sent.
    fn picked(&self, game: &Game) -> (Option<Row>, u8, [Vec<Goods>; 2]) {
        let mine = || {
            (
                self.draft.row,
                self.draft.emphasis,
                self.draft.chosen.clone(),
            )
        };
        let Some((me, them)) = self.pair(game) else {
            return mine();
        };
        match self.panel {
            Panel::Inbox => mine(),
            Panel::New => sent(game.queued, them).map_or_else(mine, |s| {
                let all = offers(game.state, me, them);
                let row = all
                    .iter()
                    .flat_map(|(_, l)| l)
                    .find(|o| o.kind == s.kind && o.against == s.against);
                (row.map(|o| Row::Offer(*o)), s.emphasis, s.items)
            }),
            Panel::Incoming => self
                .message(game)
                .and_then(|(i, _)| answer(game.queued, them, i))
                .map_or_else(mine, |(s, e, asks)| {
                    (Some(Row::Reply(s)), e, [Vec::new(), asks])
                }),
        }
    }

    /// Which sides of the trade pane hold lists to pick from; `None` when
    /// it is closed.
    fn sides(&self, game: &Game) -> Option<[bool; 2]> {
        match self.picked(game).0? {
            Row::Offer(o) => match o.kind {
                d::GIFT => Some([true, false]),
                d::DEMAND => Some([false, true]),
                d::EXCHANGE => Some([true, true]),
                _ => None,
            },
            Row::Reply(status::COUNTER) => Some([false, true]),
            _ => None,
        }
    }

    /// The goods a side of the trade pane lists, by category: what is
    /// there to give or ask for, less what is chosen. Their planets are all
    /// listed, seen or not, as the original does (`0x430850`); in 1.3 only
    /// those the player has found ([`crate::found`]), and any taken out of
    /// the offer, to be put back.
    fn stock(&self, game: &Game, side: usize) -> Vec<(usize, Vec<Goods>)> {
        let open = self.sides(game).is_some_and(|s| s[side]);
        let Some((me, them)) = self.pair(game).filter(|_| open) else {
            return Vec::new();
        };
        // The one who proposes is whose items are counted from.
        let sender = if self.panel == Panel::Incoming {
            them
        } else {
            me
        };
        let (giver, taker) = if side == 0 { (me, them) } else { (them, me) };
        let chosen = self.picked(game).2;
        let back = &self.draft.returned[side];
        let mut all: Vec<Goods> = moo3_sim::exchange::all_goods(game.state, giver, taker, sender)
            .into_iter()
            .map(|(i, _)| i.goods)
            .filter(|g| !chosen[side].contains(g) && listed(game.state, me, back, *g))
            .collect();
        // Stable: those never taken off keep their order.
        all.sort_by_key(|g| back.iter().position(|b| b == g).map_or(0, |i| i + 1));
        (2..ITEM_CATEGORIES.len())
            .map(|c| {
                let list = all.iter().copied().filter(|&g| category(g) == c);
                (c, list.collect::<Vec<_>>())
            })
            .filter(|(_, l)| !l.is_empty())
            .collect()
    }

    /// Whether SEND OFFER is lit.
    pub fn can_send(&self, game: &Game) -> bool {
        self.order(game).is_some()
    }

    /// The order SEND OFFER gives, if what is picked can be sent.
    pub fn order(&self, game: &Game) -> Option<Command> {
        // Someone only watching sends nothing.
        game.player?;
        let (me, to) = self.pair(game)?;
        if self.locked(game) {
            return None;
        }
        let emphasis = self.draft.emphasis;
        let [gives, asks] = self.draft.chosen.clone();
        match (self.panel, self.draft.row?) {
            (Panel::New, Row::Offer(o)) => {
                let all = offers(game.state, me, to);
                if !all.iter().any(|(_, l)| l.contains(&o)) {
                    return None;
                }
                match o.kind {
                    d::GIFT | d::DEMAND | d::EXCHANGE => {
                        let ready = (o.kind == d::DEMAND || !gives.is_empty())
                            && (o.kind == d::GIFT || !asks.is_empty());
                        ready.then_some(Command::SendOffer {
                            to,
                            kind: o.kind,
                            emphasis,
                            gives,
                            asks,
                        })
                    }
                    d::FULFILL_OBLIGATION => Some(Command::CallAlly {
                        to,
                        against: o.against?,
                        emphasis,
                    }),
                    kind => Some(Command::SendMessage {
                        to,
                        kind,
                        emphasis,
                        justified: o.justified,
                    }),
                }
            }
            (Panel::Incoming, Row::Reply(status)) => {
                let (index, m) = self.message(game)?;
                if !replies(m, me).contains(&status) {
                    return None;
                }
                if status == status::COUNTER {
                    return (!asks.is_empty()).then_some(Command::CounterMessage {
                        to,
                        index,
                        emphasis,
                        asks,
                    });
                }
                Some(Command::ReplyMessage {
                    to,
                    index,
                    status,
                    emphasis,
                })
            }
            _ => None,
        }
    }

    /// Opens a new exchange with the empire picked, or the one sent.
    fn open_new(&mut self) {
        self.panel = Panel::New;
        self.draft = Draft::default();
    }

    /// Opens their messages at the first not answered, else the first
    /// (`0x434eb0`), which starts their theme.
    fn open_incoming(&mut self, game: &Game, click: &mut Click) {
        let Some((me, them)) = self.pair(game) else {
            return;
        };
        let all = incoming(game.state, me, them);
        if all.is_empty() {
            return;
        }
        let open = |(i, _): &(u32, &Message)| answer(game.queued, them, *i).is_none();
        self.panel = Panel::Incoming;
        self.show_message(game, all.iter().position(open).unwrap_or(0));
        click.theme = Some(Some(them));
    }

    fn show_message(&mut self, game: &Game, page: usize) {
        self.page = page;
        self.draft = Draft::default();
        if let (Some(them), Some((i, _))) = (self.them, self.message(game)) {
            self.seen.insert((them, i));
        }
    }

    /// SEND OFFER: gives the order, and goes back to the in-box, or from
    /// an answer to the next message not answered yet.
    fn send(&mut self, game: &Game, click: &mut Click) {
        let Some(order) = self.order(game) else {
            return;
        };
        if let (Panel::Incoming, Some((me, them))) = (self.panel, self.pair(game)) {
            let now = self.page;
            let all = incoming(game.state, me, them);
            let next =
                (now + 1..all.len()).find(|&n| answer(game.queued, them, all[n].0).is_none());
            if let Some(n) = next {
                click.order = Some(order);
                self.show_message(game, n);
                return;
            }
        }
        click.order = Some(order);
        self.back(click);
    }

    fn back(&mut self, click: &mut Click) {
        self.close();
        click.theme = Some(None);
    }

    /// Picks a row of the list on the left.
    fn pick_row(&mut self, row: Row) {
        screen::set_pressed(screen::LIST_PICK);
        if self.draft.row == Some(row) {
            return;
        }
        // Another kind starts with nothing chosen.
        self.draft.row = Some(row);
        self.draft.chosen = Default::default();
        self.draft.returned = Default::default();
        self.draft.pick = [None; 2];
        self.draft.stale = [false; 2];
        self.draft.folded_items = Default::default();
        self.draft.scroll[1..].fill(Bar::default());
        self.draft.traded = false;
    }

    /// ADD SELECTED or REMOVE SELECTED on a side.
    fn move_item(&mut self, side: usize) {
        match self.draft.pick[side] {
            Some(Pick::Goods(g)) if self.draft.chosen[side].len() < MAX_ITEMS => {
                self.draft.chosen[side].push(g);
                self.draft.returned[side].retain(|x| *x != g);
            }
            Some(Pick::Chosen(i)) if i < self.draft.chosen[side].len() => {
                let g = self.draft.chosen[side].remove(i);
                self.draft.returned[side].push(g);
            }
            _ => return,
        }
        // The list is made afresh, open and with nothing picked.
        self.draft.pick[side] = None;
        self.draft.stale[1 - side] = true;
        self.draft.folded_items[side].clear();
    }

    /// Whether a side's button is lit, and whether it takes an item off.
    fn button(&self, game: &Game, side: usize) -> (bool, bool) {
        let free = !self.locked(game) && !self.draft.traded && !self.draft.stale[side];
        match self.draft.pick[side] {
            Some(Pick::Goods(_)) => (free && self.draft.chosen[side].len() < MAX_ITEMS, false),
            Some(Pick::Chosen(_)) => (free, true),
            _ => (false, false),
        }
    }

    fn type_lines(&self, game: &Game, layouts: &Layouts) -> Vec<Line<Row>> {
        let Some((me, them)) = self.pair(game) else {
            return Vec::new();
        };
        let picked = self.picked(game).0;
        let mut out = Vec::new();
        if self.panel == Panel::Incoming {
            let list = self.message(game).map(|(_, m)| replies(m, me));
            for s in list.unwrap_or_default() {
                out.push(Line {
                    row: Row::Reply(s),
                    words: game.listed("RSPNS", usize::from(s), &REPLIES),
                    template: RESPONSE,
                    size: template_size(layouts, RESPONSE.0, [304.0, 19.0]),
                    pitch: 0.0,
                    x: 0.0,
                    open: None,
                    picked: picked == Some(Row::Reply(s)),
                    help: game.listed("HTFDR", usize::from(s), &[]),
                });
            }
            return spaced(out, 0.0);
        }
        for (c, list) in offers(game.state, me, them) {
            let open = !self.draft.folded.contains(&c);
            out.push(Line {
                row: Row::Category(c),
                words: game.listed("PROTC", c.index(), &CATEGORIES),
                template: TYPE_HEADER,
                size: template_size(layouts, TYPE_HEADER.0, [296.0, 17.0]),
                pitch: 0.0,
                x: INDENT,
                open: Some(open),
                picked: picked == Some(Row::Category(c)),
                help: String::new(),
            });
            for o in list.into_iter().filter(|_| open) {
                let mut words = game.kind(o.kind);
                if let Some(e) = o.against {
                    words = format!("{words}: {}", game.empire(e));
                }
                out.push(Line {
                    row: Row::Offer(o),
                    words,
                    template: TYPE_TEXT,
                    size: template_size(layouts, TYPE_TEXT.0, [290.0, 17.0]),
                    pitch: 0.0,
                    x: BRANCH,
                    open: None,
                    picked: picked == Some(Row::Offer(o)),
                    help: game.listed("HTFDX", usize::from(o.kind), &[]),
                });
            }
        }
        spaced(out, 1.0)
    }

    fn item_lines(&self, game: &Game, layouts: &Layouts, side: usize) -> Vec<Line<Pick>> {
        let mut out = Vec::new();
        if self.draft.traded {
            let me = game.viewer();
            let list = me.zip(self.message(game)).map(|(me, (_, m))| {
                let mut both = traded(m, me);
                // The player's own counter-offer wants more of theirs.
                both[1].extend(self.picked(game).2[1].iter().copied());
                both
            });
            for &g in list.iter().flat_map(|l| &l[side]) {
                out.push(Line {
                    row: Pick::Goods(g),
                    words: game.goods(g),
                    template: ITEM_TRADED,
                    size: template_size(layouts, ITEM_TRADED.0, [161.0, 16.0]),
                    pitch: 0.0,
                    x: 0.0,
                    open: None,
                    picked: false,
                    help: String::new(),
                });
            }
            return spaced(out, 0.0);
        }
        let picked = self.draft.pick[side];
        for (c, list) in self.stock(game, side) {
            let open = !self.draft.folded_items[side].contains(&c);
            out.push(Line {
                row: Pick::Category(c),
                words: game.listed("EXITM", c, &ITEM_CATEGORIES),
                template: ITEM_HEADER,
                size: template_size(layouts, ITEM_HEADER.0, [161.0, 17.0]),
                pitch: 0.0,
                x: INDENT,
                open: Some(open),
                picked: picked == Some(Pick::Category(c)),
                help: String::new(),
            });
            for g in list.into_iter().filter(|_| open) {
                out.push(Line {
                    row: Pick::Goods(g),
                    words: game.goods(g),
                    template: ITEM_TEXT,
                    size: template_size(layouts, ITEM_TEXT.0, [150.0, 16.0]),
                    pitch: 0.0,
                    x: BRANCH,
                    open: None,
                    picked: picked == Some(Pick::Goods(g)),
                    help: String::new(),
                });
            }
        }
        spaced(out, 0.0)
    }

    /// The message being viewed, for its ambassador's clips.
    pub fn viewed(&self, game: &Game) -> Option<Viewed> {
        if self.panel != Panel::Incoming {
            return None;
        }
        let (_, them) = self.pair(game)?;
        let (index, m) = self.message(game)?;
        let race = ambassador_of(game.state, them)?;
        Some(Viewed {
            message: (game.state.turn, them.0, index),
            race,
            still: still_of(race)?,
            emphasis: m.emphasis,
            seed: ambassador::seed(game.state.turn, index, m),
        })
    }

    /// Whether a new exchange shows.
    pub fn is_new(&self) -> bool {
        self.panel == Panel::New
    }

    /// Whether the trade pane shows, over the ambassador.
    pub fn trades(&self, game: &Game) -> bool {
        let x = self.now(game);
        x.panel != Panel::Inbox && x.pair(game).is_some() && x.trading(game)
    }

    fn trading(&self, game: &Game) -> bool {
        self.sides(game).is_some() || self.draft.traded
    }

    /// Whether the message shown trades anything to look at.
    fn has_items(&self, game: &Game) -> bool {
        self.panel == Panel::Incoming
            && self.message(game).is_some_and(|(_, m)| {
                matches!(m.kind, d::GIFT | d::DEMAND | d::EXCHANGE)
                    || !m.counter.is_empty()
                    || self
                        .them
                        .and_then(|t| answer(game.queued, t, self.message(game)?.0))
                        .is_some_and(|a| a.0 == status::COUNTER)
            })
    }

    /// The exchange panel's words, buttons and pictures.
    fn view(&self, game: &Game) -> View {
        let mut v = View::default();
        // The original shows both halves of the list's heading at once.
        if !game.state.edition.is_original() {
            let both = game.word("FODRSPND", "[ RESPOND WITH / OFFER ] THE FOLLOWING:");
            let answering = self.panel == Panel::Incoming;
            if let Some(one) = ambassador_v13::heading(&both, answering) {
                v.texts.insert(LIST_HEADING.into(), one);
            }
        }
        let Some((me, them)) = self.pair(game) else {
            return v;
        };
        let (_, emphasis, chosen) = self.picked(game);
        let locked = self.locked(game);
        for rows in [TYPE_ROWS, TRADE_ROWS[0], TRADE_ROWS[1]] {
            v.hide.push(rows.into());
        }
        // The emphasis, and its box greyed once the message has gone.
        let words = if self.panel == Panel::Incoming {
            game.listed("RPEMP", usize::from(emphasis), &REPLY_EMPHASIS)
        } else {
            game.listed("PREMP", usize::from(emphasis), &NEW_EMPHASIS)
        };
        let answerable = self.panel != Panel::Incoming
            || self.message(game).is_some_and(|(_, m)| wants_answer(m, me));
        v.texts
            .insert(EMPHASIS.into(), if answerable { words } else { "".into() });
        if locked {
            v.buttons.insert(EMPHASIS.into(), 3);
        }
        if !self.can_send(game) {
            v.buttons.insert(SEND.into(), 3);
        }
        // The other empire's strip.
        let level = game.state.diplomacy.relation(me, them);
        let level = level.map_or(3, relation_level);
        for (rect, key, english, name, value) in [
            (
                "AmbRaceR",
                "FODAMRCE",
                "RACE: %race%",
                "%race%",
                game.race(them),
            ),
            (
                "AmbEmprR",
                "FODAMEMP",
                "EMPIRE: %empire%",
                "%empire%",
                game.empire(them),
            ),
            (
                "CurAllnR",
                "FODCURRL",
                "CURRENT RELATIONSHIP WITH YOU: %relationship%",
                "%relationship%",
                game.listed("MTXRL", level, &RELATIONSHIPS),
            ),
            (
                "MiltStrR",
                "FODMILST",
                "MILITARY STRENGTH: %strength%",
                "%strength%",
                game.strength(them).to_string(),
            ),
            (
                "NumWrldR",
                "FODNMWLD",
                "NO. OF WORLDS: %numWorlds%",
                "%numWorlds%",
                game.worlds(them).to_string(),
            ),
        ] {
            let words = game.word(key, english).replace(name, &value);
            v.texts.insert(rect.into(), words);
        }
        // Their ambassador.
        if let Some(still) = ambassador_of(game.state, them).and_then(still_of) {
            v.pictures.insert("MsgMoveR".into(), still);
        }
        self.message_view(game, (me, them), &mut v);
        self.trade_view(game, (me, them), &chosen, &mut v);
        v
    }

    /// The banner, its arrows, Exchange Items and the ambassador's words,
    /// which only an incoming message has.
    fn message_view(&self, game: &Game, (me, them): (EmpireId, EmpireId), v: &mut View) {
        let Some((index, m)) = self.message(game).filter(|_| self.panel == Panel::Incoming) else {
            for rect in ["MsgNaviR", "MsgTranR", VIEW_ITEMS] {
                v.hide.push(rect.into());
            }
            return;
        };
        let count = incoming(game.state, me, them).len();
        let banner = match m.against {
            Some(_) => game.word("FODMSGF2", "%messageType%: %civName% %index%/%total%"),
            None => game.word("FODMSGHF", "%messageType% %index%/%total%"),
        };
        let banner = banner
            .replace("%messageType%", &game.kind(m.kind))
            .replace(
                "%civName%",
                &m.against.map_or("".into(), |e| game.empire(e)),
            )
            .replace("%index%", &(self.page + 1).to_string())
            .replace("%total%", &count.to_string());
        v.texts.insert("MsgNaviR".into(), banner);
        // The original's own fallback, when it has no words, is the name.
        let words = game.words(them, index).unwrap_or_else(|| game.kind(m.kind));
        v.texts.insert("MsgTranR".into(), words);
        for rect in ["MsgNaviR", "MsgTranR"] {
            v.fades.insert(rect.into(), 0.5);
        }
        if count < 2 {
            v.buttons.insert(PREVIOUS.into(), 3);
            v.buttons.insert(NEXT.into(), 3);
        }
        if self.has_items(game) {
            let off = if self.draft.traded {
                "ArrwRgtR"
            } else {
                "ArrwLftR"
            };
            v.hide.push(off.into());
        } else {
            v.hide.push(VIEW_ITEMS.into());
        }
    }

    fn trade_view(
        &self,
        game: &Game,
        (me, them): (EmpireId, EmpireId),
        chosen: &[Vec<Goods>; 2],
        v: &mut View,
    ) {
        if !self.trading(game) {
            v.hide.push(TRADE.into());
            return;
        }
        let title = if self.draft.traded {
            game.word("FODTOTRD", "ITEMS BEING TRADED: ")
        } else {
            game.word("FODTRADE", "SELECT ITEMS TO TRADE: ")
        };
        v.texts.insert(TRADE.into(), title);
        v.texts.insert("MyEmprNR".into(), game.empire(me));
        v.texts.insert("ThEmprNR".into(), game.empire(them));
        for side in 0..2 {
            let (lit, remove) = self.button(game, side);
            if !lit {
                v.buttons.insert(ADD[side].into(), 3);
            }
            let words = if remove {
                game.word("FODRMSEL", "REMOVE SELECTED")
            } else {
                game.word("FODADSEL", "ADD SELECTED")
            };
            v.texts.insert(ADD[side].into(), words);
            if remove {
                v.pictures
                    .insert(format!("{}/AddDircR", ADD[side]), "pic_downarrow-f".into());
            }
            for i in 0..MAX_ITEMS {
                let rect = format!("{}/TrdeItm{i}", CHOSEN[side]);
                let item = chosen[side].get(i).filter(|_| !self.draft.traded);
                if let Some(&g) = item {
                    let place = format!("{rect}@1,{}", 1 + 20 * i);
                    v.texts.insert(place, game.goods(g));
                }
                let picked = self.draft.pick[side] == Some(Pick::Chosen(i));
                if !(picked && item.is_some()) {
                    v.fades.insert(rect, 0.0);
                }
            }
        }
        for i in 0..MAX_ITEMS {
            v.clip.push(format!("TrdeItm{i}"));
        }
    }

    /// Draws the panel over the DIPLOMACY tab at `at`, with its trade pane
    /// unless that is on its way ([`Exchange::pane`]).
    pub fn pieces(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        pane: bool,
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let x = self.now(game);
        if x.panel == Panel::Inbox {
            return x.inbox_pieces(game, layouts, at, paint);
        }
        let mut out = Vec::new();
        let Some(panel) = layouts.get(&EXCHANGE.to_ascii_lowercase()) else {
            return out;
        };
        let mut view = x.view(game);
        let trading = pane && x.trading(game);
        if !trading {
            view.hide.push(TRADE.into());
        }
        let areas = screen::areas(panel, at, &view);
        // Each list's thumb, then its rows over the panel.
        let types = x.type_lines(game, layouts);
        let items = [0, 1].map(|s| {
            if trading {
                x.item_lines(game, layouts, s)
            } else {
                Vec::new()
            }
        });
        let mut rows = vec![(TYPE_LIST, measure(TYPE_LIST, &types, layouts, paint))];
        for s in 0..2 {
            let list = TRADE_LIST[s];
            rows.push((list, measure(list, &items[s], layouts, paint)));
        }
        for ((list, rows), bar) in rows.iter().zip(x.draft.scroll) {
            if let Some(area) = named(&areas, list) {
                bar.show(panel, list, scroll_bar::fit(area, rows), &mut view);
            }
        }
        out.extend(screen::lay_out(panel, at, &view, paint));
        if let Some(area) = named(&areas, TYPE_LIST) {
            draw_list(&types, x.draft.scroll[0], area, layouts, paint, &mut out);
            // Exchange Items lies over the list.
            if x.has_items(game) {
                out.extend(screen::lay_out_rect(panel, VIEW_ITEMS, at, &view, paint));
            }
        }
        for s in 0..2 {
            if let Some(area) = named(&areas, TRADE_LIST[s]) {
                let bar = x.draft.scroll[s + 1];
                draw_list(&items[s], bar, area, layouts, paint, &mut out);
            }
        }
        // Both flags beside the emphasis are the other empire's
        // (`PlrFlag0` and `PlrFlag1`); the trade pane has one of each
        // (`PlyFlag1` and `PlyFlag3`).
        if let Some((me, them)) = x.pair(game) {
            let mut owners = vec![them, them];
            if trading {
                owners.extend([me, them]);
            }
            let boxes = areas
                .iter()
                .filter(|a| a.name == "EUINRect" && a.size == [34.0, 34.0]);
            for (b, who) in boxes.zip(owners) {
                out.extend(flag(game.state, who, b.at, b.size, paint));
            }
        }
        if x.draft.menu {
            if let Some(list) = x.menu_list(game, &areas) {
                out.extend(list.pictures(paint));
            }
        }
        out
    }

    /// The trade pane alone, of the panel at `at`, and where it is.
    pub fn pane(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        paint: &mut dyn Painter,
    ) -> Option<(crate::slide::Place, Vec<Placed>)> {
        let x = self.now(game);
        let panel = layouts.get(&EXCHANGE.to_ascii_lowercase())?;
        let mut view = x.view(game);
        let areas = screen::areas(panel, at, &view);
        let place = named(&areas, TRADE)?;
        let mut lists = Vec::new();
        for s in 0..2 {
            let Some(area) = named(&areas, TRADE_LIST[s]) else {
                continue;
            };
            let lines = x.item_lines(game, layouts, s);
            let rows = measure(TRADE_LIST[s], &lines, layouts, paint);
            let bar = x.draft.scroll[s + 1];
            bar.show(
                panel,
                TRADE_LIST[s],
                scroll_bar::fit(area, &rows),
                &mut view,
            );
            draw_list(&lines, bar, area, layouts, paint, &mut lists);
        }
        let mut out = screen::lay_out_rect(panel, TRADE, at, &view, paint);
        out.append(&mut lists);
        // Its flags come after the two beside the emphasis.
        let (me, them) = x.pair(game)?;
        let boxes = areas
            .iter()
            .filter(|a| a.name == "EUINRect" && a.size == [34.0, 34.0]);
        for (b, who) in boxes.skip(2).zip([me, them]) {
            out.extend(flag(game.state, who, b.at, b.size, paint));
        }
        Some(((place.at, place.size), out))
    }

    /// Whether the emphasis list is down.
    pub fn menu_open(&self) -> bool {
        self.draft.menu
    }

    /// Closes the emphasis list; whether it was down.
    pub fn close_list(&mut self) -> bool {
        std::mem::take(&mut self.draft.menu)
    }

    /// The open emphasis list, under its box.
    fn menu_list(&self, game: &Game, areas: &[Area]) -> Option<Dropdown> {
        let b = named(areas, EMPHASIS)?;
        let (list, english) = if self.panel == Panel::Incoming {
            ("RPEMP", &REPLY_EMPHASIS)
        } else {
            ("PREMP", &NEW_EMPHASIS)
        };
        let line = |i| dropdown::Item::from(game.listed(list, i, english));
        let items = (0..NEW_EMPHASIS.len()).map(line).collect();
        let picked = usize::from(self.draft.emphasis);
        Some(Dropdown::open(b.at, b.size, items, picked))
    }

    /// Takes a click at `q` (in the layout's pixels), `None` when it is
    /// not on the panel at `at`.
    pub fn click(
        &mut self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        q: [f32; 2],
        double: bool,
        right: bool,
    ) -> Option<Click> {
        *self = self.now(game);
        if self.panel == Panel::Inbox {
            return self.inbox_click(game, layouts, at, q, double);
        }
        let panel = layouts.get(&EXCHANGE.to_ascii_lowercase())?;
        let view = self.view(game);
        let areas = screen::areas(panel, at, &view);
        let mut click = Click::default();
        // The open drop-down takes the click: a row picks, anything else
        // closes it.
        if std::mem::take(&mut self.draft.menu) {
            screen::set_pressed(dropdown::CLOSE);
            let list = self.menu_list(game, &areas);
            if let Some(i) = list.and_then(|l| l.line_at(q)) {
                self.draft.emphasis = u8::try_from(i).unwrap_or(MIDDLE);
            }
            return Some(click);
        }
        if !areas.first().is_some_and(|a| a.contains(q)) {
            return None;
        }
        let greyed = |name: &str| view.buttons.get(name) == Some(&3);
        let pressed = screen::hit(&areas, q).map(|a| a.name.clone());
        match pressed.as_deref() {
            Some(RETURN) => {
                self.back(&mut click);
                return Some(click);
            }
            Some(SEND) => {
                self.send(game, &mut click);
                return Some(click);
            }
            Some(EMPHASIS) => {
                self.draft.menu = !right && !greyed(EMPHASIS);
                return Some(click);
            }
            Some(b @ (PREVIOUS | NEXT)) => {
                if !greyed(b) {
                    self.turn_page(game, b == NEXT);
                }
                return Some(click);
            }
            Some(VIEW_ITEMS) => {
                let open = !self.draft.traded;
                // Opening it drops the answer picked.
                if open {
                    self.draft = Draft {
                        emphasis: self.draft.emphasis,
                        ..Draft::default()
                    };
                }
                self.draft.traded = open;
                return Some(click);
            }
            Some(b) if ADD.contains(&b) => {
                let side = usize::from(b == ADD[1]);
                if self.button(game, side).0 {
                    self.move_item(side);
                }
                return Some(click);
            }
            _ => {}
        }
        if let Some(area) = named(&areas, TYPE_LIST).filter(|a| a.contains(q)) {
            let lines = self.type_lines(game, layouts);
            self.type_click(
                game,
                list_hit(&lines, self.draft.scroll[0], area, q),
                double,
            )
            .into_iter()
            .for_each(|()| self.send(game, &mut click));
            return Some(click);
        }
        for side in 0..2 {
            if let Some(area) = named(&areas, TRADE_LIST[side]).filter(|a| a.contains(q)) {
                let lines = self.item_lines(game, layouts, side);
                let hit = list_hit(&lines, self.draft.scroll[side + 1], area, q);
                self.item_click(game, side, hit, double);
                return Some(click);
            }
            if let Some(area) = named(&areas, CHOSEN[side]).filter(|a| a.contains(q)) {
                let i = ((q[1] - area.at[1]) / 20.0).floor() as usize;
                let there = i < self.draft.chosen[side].len();
                if there && !self.locked(game) {
                    screen::set_pressed(screen::LIST_PICK);
                    self.draft.pick[side] = Some(Pick::Chosen(i));
                    self.draft.stale[side] = false;
                    if double {
                        self.move_item(side);
                    }
                }
                return Some(click);
            }
        }
        Some(click)
    }

    fn turn_page(&mut self, game: &Game, on: bool) {
        let Some((me, them)) = self.pair(game) else {
            return;
        };
        let last = incoming(game.state, me, them).len().saturating_sub(1);
        let page = if on {
            (self.page + 1).min(last)
        } else {
            self.page.saturating_sub(1)
        };
        if page != self.page {
            self.show_message(game, page);
        }
    }

    /// A click on the list on the left; `Some` when it also sends.
    fn type_click(&mut self, game: &Game, hit: Hit<Row>, double: bool) -> Option<()> {
        match hit {
            Hit::Scroll(to) => self.draft.scroll[0] = to,
            Hit::Fold(Row::Category(c)) => fold(&mut self.draft.folded, c),
            // What has been sent stays picked.
            Hit::Row(_) if self.locked(game) => {}
            Hit::Row(row) => {
                self.pick_row(row);
                match row {
                    Row::Category(c) if double => fold(&mut self.draft.folded, c),
                    _ if double && self.sides(game).is_none() => return Some(()),
                    _ => {}
                }
            }
            _ => {}
        }
        None
    }

    fn item_click(&mut self, game: &Game, side: usize, hit: Hit<Pick>, double: bool) {
        match hit {
            Hit::Scroll(to) => self.draft.scroll[side + 1] = to,
            Hit::Fold(Pick::Category(c)) => fold(&mut self.draft.folded_items[side], c),
            Hit::Row(_) if self.locked(game) || self.draft.traded => {}
            Hit::Row(row) => {
                screen::set_pressed(screen::LIST_PICK);
                self.draft.pick[side] = Some(row);
                self.draft.stale[side] = false;
                match row {
                    Pick::Category(c) if double => fold(&mut self.draft.folded_items[side], c),
                    Pick::Goods(_) if double => self.move_item(side),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Turns the wheel over a list at `q`: whether it was over one.
    pub fn wheel(
        &mut self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        q: [f32; 2],
        by: isize,
    ) -> bool {
        *self = self.now(game);
        let panel = layouts.get(&EXCHANGE.to_ascii_lowercase());
        let Some(panel) = panel.filter(|_| self.panel != Panel::Inbox) else {
            return false;
        };
        let areas = screen::areas(panel, at, &self.view(game));
        let lists = [TYPE_LIST, TRADE_LIST[0], TRADE_LIST[1]];
        let over = |name: &str| named(&areas, name).filter(|a| a.contains(q));
        let Some((i, area)) = (0..3).find_map(|i| Some((i, over(lists[i])?))) else {
            return false;
        };
        let heights = if i == 0 {
            heights(lists[i], &self.type_lines(game, layouts))
        } else {
            heights(lists[i], &self.item_lines(game, layouts, i - 1))
        };
        let fit = scroll_bar::fit(area, &heights);
        self.draft.scroll[i] = self.draft.scroll[i].step(by, fit);
        true
    }
}

fn fold<T: Ord>(folded: &mut BTreeSet<T>, what: T) {
    if !folded.remove(&what) {
        folded.insert(what);
    }
}

/// How the `n`-th text of a rect is drawn.
fn style_of(layout: &Layout, rect: &str, n: usize) -> Option<TextStyle> {
    let node = layout
        .nodes
        .iter()
        .find(|x| x.kind == Kind::Rect && x.name.text() == rect)?;
    let hooks = layout.hooks(node);
    let mut texts = hooks.iter().filter(|h| h.class.text() == "SRTEXT");
    TextStyle::of(texts.nth(n)?)
}

/// An empire's flag (`pflagNN_g`) in its colour, in the middle of a box.
pub(crate) fn flag(
    state: &GameState,
    id: EmpireId,
    at: [f32; 2],
    size: [f32; 2],
    paint: &mut dyn Painter,
) -> Option<Placed> {
    flag_of(state, id, "g", (at, size), paint)
}

/// The same from the larger pictures (`pflagNN_cr`, 32 by 32).
pub(crate) fn large_flag(
    state: &GameState,
    id: EmpireId,
    at: [f32; 2],
    paint: &mut dyn Painter,
) -> Option<Placed> {
    flag_of(state, id, "cr", (at, [32.0, 32.0]), paint)
}

fn flag_of(
    state: &GameState,
    id: EmpireId,
    kind: &str,
    (at, size): ([f32; 2], [f32; 2]),
    paint: &mut dyn Painter,
) -> Option<Placed> {
    let e = state.empire(id)?;
    let image = paint.picture(&format!("pflag{:02}_{kind}", e.flag))?;
    let image = crate::system_screen::in_colour(image, crate::scene::empire_color(state, id));
    let own = [image.width as f32, image.height as f32];
    let at = [
        at[0] + (size[0] - own[0]) / 2.0,
        at[1] + (size[1] - own[1]) / 2.0,
    ];
    Some(Placed::at(image, at))
}

/// Draws the rows of a list that show in `area`.
fn draw_list<T>(
    lines: &[Line<T>],
    bar: Bar,
    area: &Area,
    layouts: &Layouts,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let heights = heights(&area.name, lines);
    let above = bar.above(scroll_bar::fit(area, &heights));
    let goods = lines.first().is_some_and(|l| l.template == ITEM_HEADER);
    let arrow = paint.picture(ARROWS[usize::from(goods)]);
    let arrow = arrow.filter(|a| a.width > 1);
    let helps = screen::helps_laid();
    let mut rows = Vec::new();
    for (i, y) in scroll_bar::showing(&heights, above, area.size[1]) {
        let line = &lines[i];
        let at = [area.at[0] + line.x, area.at[1] + y];
        // A line is picked, and a branch folded, as the button is let go.
        let row = [area.at[0], at[1]];
        screen::row_shown(&area.name, row, [area.size[0], heights[i]], area);
        let Some((layout, node)) = root(layouts, line.template.0) else {
            continue;
        };
        let name = line.template.1;
        let mut v = View::default();
        v.hide.push(format!("@-{INDENT},0"));
        v.texts.insert(name.into(), String::new());
        if line.picked {
            // Its light ground is as tall as the row.
            let taller = heights[i] - line.pitch;
            if taller > 0.0 {
                let size = [line.size[0], line.size[1] + taller];
                v.sizes.insert(name.into(), size);
            }
            rows.extend(screen::lay_out_node_at(layout, node, at, &v, paint));
            v.sizes.clear();
        }
        v.texts.insert(name.into(), line.words.clone());
        v.fades.insert(name.into(), 0.0);
        if !line.help.is_empty() {
            v.help_words.insert(name.into(), line.help.clone());
        }
        // A header's words sit a little higher and to the left of where
        // the port's font puts them (cthis's screenshots).
        let words = match line.open {
            Some(_) => [at[0] - 1.0, at[1] - 2.0],
            None => at,
        };
        rows.extend(screen::lay_out_node_at(layout, node, words, &v, paint));
        // The arrow's strip is a guide line and four frames: shut, open,
        // and both lit.
        if let (Some(open), Some(strip)) = (line.open, &arrow) {
            let h = strip.height / 4;
            let frame = strip.crop(1, u32::from(open) * h, strip.width - 1, h);
            let drop = ((line.size[1] - h as f32) / 2.0).floor();
            rows.push(Placed::at(frame, [at[0] - INDENT, at[1] + drop]));
        }
    }
    let end = [0, 1].map(|i| area.at[i] + area.size[i]);
    screen::clip_helps(helps, area.at, end);
    out.extend(scroll_bar::within(rows, area));
}

/// One empire's box in the in-box (`0x4355a0` clones `DipEmprR` for each
/// empire in contact): its race picture, lit (`pic_hum_on`) while it has
/// messages, the colour of the relation round it, and how many messages
/// there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxBox {
    pub empire: EmpireId,
    pub picture: Option<String>,
    pub colour: [u8; 3],
    pub messages: usize,
    /// It glows until all of its messages have been looked at.
    pub unread: bool,
    /// The corner's mark: a new exchange was sent this turn, or every
    /// message that wants an answer has one.
    pub mark: Option<&'static str>,
}

/// The in-box's boxes are 85 by 70, stacked in rows across `DipEmpsR`
/// five apart.
const BOX: &str = "DipEmprR";
const STEP: [f32; 2] = [90.0, 75.0];
const SIZE: [f32; 2] = [85.0, 70.0];
const COLUMNS: usize = 8;

/// The in-box box under `q`, by its place.
fn box_at(list_at: [f32; 2], q: [f32; 2]) -> Option<usize> {
    let p = [q[0] - list_at[0], q[1] - list_at[1]];
    if p[0] < 0.0 || p[1] < 0.0 {
        return None;
    }
    let (col, row) = ((p[0] / STEP[0]) as usize, (p[1] / STEP[1]) as usize);
    let inside = p[0] - col as f32 * STEP[0] < SIZE[0] && p[1] - row as f32 * STEP[1] < SIZE[1];
    (col < COLUMNS && inside).then_some(row * COLUMNS + col)
}

impl Exchange {
    /// The in-box's boxes, in empire order.
    pub fn boxes(&self, game: &Game) -> Vec<InboxBox> {
        let Some(me) = game.viewer() else {
            return Vec::new();
        };
        let one = |t: EmpireId| {
            let all = incoming(game.state, me, t);
            let lit = if all.is_empty() { "off" } else { "on" };
            let level = game.state.diplomacy.relation(me, t);
            let level = level.map_or(3, relation_level);
            let seen = |i: u32| self.turn == game.state.turn && self.seen.contains(&(t, i));
            let asked: Vec<u32> = all
                .iter()
                .filter(|(_, m)| wants_answer(m, me))
                .map(|(i, _)| *i)
                .collect();
            let answered = |i: &u32| answer(game.queued, t, *i).is_some();
            let mark = if !asked.is_empty() && asked.iter().all(answered) {
                Some("ico_dip_replied")
            } else {
                sent(game.queued, t).map(|_| "ico_dip_initiated")
            };
            InboxBox {
                empire: t,
                picture: race_code(game.state, t).map(|c| format!("pic_{c}_{lit}")),
                colour: relation_colour(level),
                messages: all.len(),
                unread: all.iter().any(|(i, _)| !seen(*i)),
                mark,
            }
        };
        boxed(game.state, me).into_iter().map(one).collect()
    }

    /// The in-box's words and buttons: both greyed until an empire is
    /// picked, and View Incoming Messages while it has sent none.
    fn inbox_view(&self, game: &Game) -> View {
        let mut v = View {
            hide: [BOX, "FlagBox"].map(String::from).to_vec(),
            ..View::default()
        };
        let Some((me, them)) = self.pair(game) else {
            v.buttons.insert(NEW_EXCHANGE.into(), 3);
            v.buttons.insert(VIEW_INCOMING.into(), 3);
            return v;
        };
        let header = game
            .word("FODSELCF", "SELECTED: %race% Empire %empireName%")
            .replace("%race%", &game.race(them))
            .replace("%empireName%", &game.empire(them));
        v.texts.insert("Header#2".into(), header);
        if sent(game.queued, them).is_some() {
            let words = game.word("FODVWEXG", "View Diplomatic Exchange");
            v.texts.insert(NEW_EXCHANGE.into(), words);
        }
        if incoming(game.state, me, them).is_empty() {
            v.buttons.insert(VIEW_INCOMING.into(), 3);
        }
        v
    }

    fn inbox_pieces(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let Some(panel) = layouts.get(&INBOX.to_ascii_lowercase()) else {
            return Vec::new();
        };
        let view = self.inbox_view(game);
        let mut out = screen::lay_out(panel, at, &view, paint);
        let areas = screen::areas(panel, at, &View::default());
        // The picked empire's flag, 40 left of its name.
        if let (Some(them), Some(head)) = (self.them, named(&areas, "Header")) {
            let words = view.texts.get("Header#2").cloned().unwrap_or_default();
            let wide = style_of(panel, "Header", 1)
                .and_then(|s| paint.text(&words, &s))
                .map_or(0.0, |i| i.width as f32 / paint.scale());
            let size = [30.0, 30.0];
            let spot = [head.at[0] + head.size[0] - wide - 40.0, head.at[1] - 7.0];
            if let Some(back) = paint.picture("c4black_wb_2pb") {
                out.extend(Placed::nine_slice(&back, spot, size));
            }
            out.extend(flag(game.state, them, spot, size, paint));
        }
        let list = named(&areas, INBOX_LIST);
        let node = screen::child_named(panel, INBOX_LIST, BOX);
        let (Some(list), Some(node)) = (list, node) else {
            return out;
        };
        let counter = screen::child_named(panel, BOX, "MsgsCntR");
        let corner = screen::child_named(panel, BOX, "StatIcnR").and_then(|n| n.position());
        for (i, b) in self.boxes(game).into_iter().enumerate() {
            let to = [
                list.at[0] + (i % COLUMNS) as f32 * STEP[0],
                list.at[1] + (i / COLUMNS) as f32 * STEP[1],
            ];
            if to[1] + SIZE[1] > list.at[1] + list.size[1] + 1.0 {
                break;
            }
            // The box, the race picture as large as it (`DipRaceG`), and over
            // the white edge that is painted with the frame in the
            // relation's colour (`RelBordG`), the picked box's light
            // (`highlite`), the glow of messages not looked at (`PndGlowG`),
            // then the count (`MsgsCntR`) and the mark (`StatIcnR`).
            let mut v = View::default();
            v.fades.insert(BOX.into(), 0.0);
            v.hide = ["MsgsCntR", "StatIcnR"].map(String::from).to_vec();
            out.extend(screen::lay_out_node_at(panel, node, to, &v, paint));
            screen::row_shown(INBOX_LIST, to, SIZE, list);
            let mut over = |name: &str, by: f32| {
                let image = paint.picture(name)?;
                Some(Placed {
                    image,
                    at: [to[0] - by, to[1] - by],
                    size: [SIZE[0] + 2.0 * by, SIZE[1] + 2.0 * by],
                })
            };
            out.extend(b.picture.as_deref().and_then(|p| over(p, 0.0)));
            if let Some(frame) = over("c4white2_1pb", 0.0) {
                let frame = crate::system_screen::coloured(frame.image, b.colour);
                out.extend(Placed::nine_slice(&frame, to, SIZE));
            }
            if self.them == Some(b.empire) {
                out.extend(over("c4white_semi", 0.0));
            }
            if b.unread {
                out.extend(over("pic_dipbox_glow", 1.0));
            }
            if let (true, Some(c)) = (b.messages > 0, counter) {
                let words = game.word("FODMSGCF", "%numMsgs% message(s)");
                let mut v = View::default();
                v.texts.insert(
                    "MsgsCntR".into(),
                    words.replace("%numMsgs%", &b.messages.to_string()),
                );
                let pos = c.position().unwrap_or_default();
                let spot = [to[0] + pos[0], to[1] + pos[1]];
                out.extend(screen::lay_out_node_at(panel, c, spot, &v, paint));
            }
            if let (Some(p), Some(image)) = (corner, b.mark.and_then(|m| paint.picture(m))) {
                out.push(Placed::at(image, [to[0] + p[0], to[1] + p[1]]));
            }
        }
        out
    }

    fn inbox_click(
        &mut self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        q: [f32; 2],
        double: bool,
    ) -> Option<Click> {
        let panel = layouts.get(&INBOX.to_ascii_lowercase())?;
        let view = self.inbox_view(game);
        let areas = screen::areas(panel, at, &view);
        if !areas.first().is_some_and(|a| a.contains(q)) {
            return None;
        }
        let mut click = Click::default();
        let pressed = screen::hit(&areas, q).map(|a| a.name.clone());
        match pressed.as_deref() {
            Some(b) if view.buttons.get(b) == Some(&3) => return Some(click),
            Some(NEW_EXCHANGE) => {
                self.open_new();
                return Some(click);
            }
            Some(VIEW_INCOMING) => {
                self.open_incoming(game, &mut click);
                return Some(click);
            }
            _ => {}
        }
        let list = named(&areas, INBOX_LIST).filter(|a| a.contains(q));
        let me = game.viewer();
        if let (Some(list), Some(me)) = (list, me) {
            let all = boxed(game.state, me);
            if let Some(&them) = box_at(list.at, q).and_then(|i| all.get(i)) {
                screen::set_pressed(screen::LIST_PICK);
                self.them = Some(them);
                // A second click presses View Incoming Messages while one
                // waits, else Initiate New Diplomatic Exchange.
                if double {
                    let waits = incoming(game.state, me, them)
                        .iter()
                        .any(|(i, _)| answer(game.queued, them, *i).is_none());
                    if waits {
                        self.open_incoming(game, &mut click);
                    } else {
                        self.open_new();
                    }
                }
            }
        }
        Some(click)
    }
}

/// Whether the trade pane lists an item for `me`: a planet not found only
/// if it was taken out of the offer (`back`) and may go back.
fn listed(state: &GameState, me: EmpireId, back: &[Goods], g: Goods) -> bool {
    match g {
        Goods::Planet { star, orbit } => {
            back.contains(&g) || crate::found::planet_at(state, me, star, orbit)
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::StarId;
    use moo3_sim::diplomacy::Party;

    const ME: EmpireId = EmpireId(1);
    const THEM: EmpireId = EmpireId(2);

    /// A flag's picture gives only how bright it is (`0x747280`), so its
    /// white is the empire's colour one step of 32 down: 30 for 31 in
    /// cthis's pictures of the original.
    #[test]
    fn a_flag_is_a_step_darker_than_its_empires_colour() {
        struct White;
        impl Painter for White {
            fn picture(&mut self, _: &str) -> Option<crate::image::Image> {
                let mut p = crate::image::Image::new(20, 20);
                p.rgba.fill(255);
                Some(p)
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<crate::image::Image> {
                None
            }
        }
        let s = crate::system_screen::tests::three_planets(true);
        let c = crate::scene::empire_color(&s, THEM);
        let drawn = flag(&s, THEM, [0.0; 2], [20.0; 2], &mut White).unwrap();
        for k in 0..3 {
            let five = (c[k] * 255.0).round() as u32 >> 3;
            let got = u32::from(drawn.image.rgba[k]);
            assert_eq!(got, five * 31 / 32 * 255 / 31, "{k}");
        }
    }

    /// MILITARY STRENGTH counts the ships in task forces, but not those
    /// away on an Antaran expedition, nor the reserve.
    #[test]
    fn military_strength_leaves_out_expeditions() {
        use moo3_core::{ShipId, TaskForceId};
        let mut s = GameState::new(1, &Default::default());
        s.fleets = Default::default();
        for i in 0..2 {
            let mut t = crate::orders::tests::force(THEM, StarId(0));
            t.id = TaskForceId(i);
            t.expedition = i == 1;
            s.fleets.task_forces.push(t);
        }
        for task_force in [Some(0), Some(0), Some(1), None] {
            let id = ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(moo3_sim::fleet::Ship {
                id,
                owner: THEM,
                design: 0,
                star: StarId(0),
                task_force: task_force.map(TaskForceId),
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
        assert_eq!(ships_in_service(&s, THEM), 2);
        assert_eq!(ships_in_service(&s, ME), 0);
    }

    /// A game with the install's rules, empires 1 and 2 in contact, and
    /// the install's layouts.
    fn game() -> Option<(GameState, Layouts)> {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return None;
        };
        let party = |id| Party {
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
        let rules = state.races.as_ref().unwrap().diplomacy.clone();
        state.diplomacy.relations = vec![d::new_relation(&rules, &party(ME), &party(THEM), 1)];
        let install =
            moo3_data::install::Install::open(std::env::var_os("MOO3_INSTALL_DIR")?).ok()?;
        let files = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
        let mut all = Layouts::new();
        for l in files.into_iter().flat_map(|(_, f)| f.layouts) {
            all.entry(l.name.to_ascii_lowercase()).or_insert(l);
        }
        Some((state, all))
    }

    /// Each side knows every other technology, so both have some to trade.
    fn teach(state: &mut GameState) {
        let rules = state.races.clone().unwrap();
        let mut rng = moo3_core::rng::GameRng::new(3);
        for i in 0..rules.research.applications.len() {
            for who in [ME, THEM] {
                if i & 1 == who.0 as usize & 1 {
                    let e = state.empires.iter_mut().find(|e| e.id == who).unwrap();
                    moo3_sim::projects::know(&rules.research, &mut e.tech, i, 0, &mut rng);
                }
            }
        }
    }

    fn reads(state: &mut GameState, read: Vec<Message>) {
        let pair = state.diplomacy.relation_mut(ME, THEM).unwrap();
        pair.side_mut(ME).unwrap().read = read;
    }

    /// Plays the turn with the player's orders: none is turned down.
    fn play(state: &mut GameState, commands: Vec<Command>) {
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(ME),
            turn: state.turn,
            commands,
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }

    /// The screen under test, with the orders it has given.
    struct Desk<'a> {
        x: Exchange,
        state: &'a GameState,
        layouts: &'a Layouts,
        names: Names,
        queued: Vec<Command>,
        theme: Option<EmpireId>,
    }

    impl<'a> Desk<'a> {
        fn new(state: &'a GameState, layouts: &'a Layouts) -> Desk<'a> {
            Desk {
                x: Exchange::default(),
                state,
                layouts,
                names: Names::default(),
                queued: Vec::new(),
                theme: None,
            }
        }

        fn game(&self) -> Game<'_> {
            Game {
                state: self.state,
                names: &self.names,
                player: Some(ME),
                queued: &self.queued,
            }
        }

        fn view(&self) -> View {
            let x = self.x.now(&self.game());
            if x.panel == Panel::Inbox {
                x.inbox_view(&self.game())
            } else {
                x.view(&self.game())
            }
        }

        fn areas(&self) -> Vec<Area> {
            let name = if self.x.now(&self.game()).panel == Panel::Inbox {
                INBOX
            } else {
                EXCHANGE
            };
            let layout = &self.layouts[&name.to_ascii_lowercase()];
            screen::areas(layout, [0.0; 2], &self.view())
        }

        fn press(&mut self, q: [f32; 2], double: bool) {
            self.press_with(q, double, false);
        }

        fn press_with(&mut self, q: [f32; 2], double: bool, right: bool) {
            let mut x = self.x.clone();
            let c = x
                .click(&self.game(), self.layouts, [0.0; 2], q, double, right)
                .expect("a click on the panel");
            self.x = x;
            self.queued.extend(c.order);
            if let Some(t) = c.theme {
                self.theme = t;
            }
        }

        fn button(&mut self, name: &str) {
            let a = named(&self.areas(), name).expect(name).clone();
            self.press([a.at[0] + 2.0, a.at[1] + 2.0], false);
        }

        fn greyed(&self, name: &str) -> bool {
            self.view().buttons.get(name) == Some(&3)
        }

        /// Clicks a row of the left list, scrolling to it.
        fn row(&mut self, row: Row, double: bool) {
            let lines = self.x.type_lines(&self.game(), self.layouts);
            let i = lines.iter().position(|l| l.row == row).expect("the row");
            let heights = heights(TYPE_LIST, &lines);
            let area = named(&self.areas(), TYPE_LIST).unwrap().clone();
            let fit = scroll_bar::fit(&area, &heights);
            let mut bar = Bar::default();
            let top: f32 = heights[..i].iter().sum();
            while top + 10.0 - bar.above(fit) > area.size[1] {
                bar = bar.step(1, fit);
            }
            self.x.draft.scroll[0] = bar;
            let y = top - bar.above(fit);
            let q = [area.at[0] + lines[i].x + 5.0, area.at[1] + y + 3.0];
            self.press(q, double);
        }

        /// The help's words over the left list's row `row`, in the
        /// player's own strings.
        fn help(&mut self, row: Row) -> Option<String> {
            struct Blank;
            impl Painter for Blank {
                fn picture(&mut self, _: &str) -> Option<crate::image::Image> {
                    None
                }
                fn text(&mut self, _: &str, _: &TextStyle) -> Option<crate::image::Image> {
                    None
                }
            }
            self.row(row, false);
            screen::begin_shown();
            let (game, layouts) = (self.game(), self.layouts);
            let mut out = self.x.pieces(&game, layouts, [0.0; 2], false, &mut Blank);
            screen::transform(&mut out, 1.0, [0.0; 2]);
            let lines = self.x.type_lines(&game, layouts);
            let i = lines.iter().position(|l| l.row == row).unwrap();
            let heights = heights(TYPE_LIST, &lines);
            let area = named(&self.areas(), TYPE_LIST).unwrap().clone();
            let fit = scroll_bar::fit(&area, &heights);
            let above = self.x.draft.scroll[0].above(fit);
            let y = area.at[1] + heights[..i].iter().sum::<f32>() - above;
            let help = screen::help_under([area.at[0] + lines[i].x + 20.0, y + 6.0]);
            let out = screen::helps_under([area.at[0] + 30.0, area.at[1] + area.size[1] + 2.0]);
            assert!(
                out.iter().all(|h| h.within == screen::UNCUT),
                "cut by the list"
            );
            help.map(|h| h.words)
        }

        fn offer(&mut self, kind: u8, double: bool) {
            let all = offers(self.state, ME, THEM);
            let o = all.iter().flat_map(|(_, l)| l).find(|o| o.kind == kind);
            let row = Row::Offer(*o.expect("the kind is offered"));
            self.row(row, double);
        }

        /// Clicks the first item listed on a side.
        fn item(&mut self, side: usize, double: bool) -> Goods {
            let lines = self.x.item_lines(&self.game(), self.layouts, side);
            let (i, g) = lines
                .iter()
                .enumerate()
                .find_map(|(i, l)| match l.row {
                    Pick::Goods(g) => Some((i, g)),
                    _ => None,
                })
                .expect("an item");
            let y: f32 = lines[..i].iter().map(|l| l.pitch).sum();
            let area = named(&self.areas(), TRADE_LIST[side]).unwrap().clone();
            self.press([area.at[0] + 20.0, area.at[1] + y + 3.0], double);
            g
        }

        /// Clicks the first of a side's chosen items.
        fn press_chosen(&mut self, side: usize, double: bool) {
            let slots = named(&self.areas(), CHOSEN[side]).unwrap().at;
            self.press([slots[0] + 5.0, slots[1] + 5.0], double);
        }

        /// Clicks the empire's box in the in-box.
        fn pick(&mut self, double: bool) {
            let list = named(&self.areas(), INBOX_LIST).unwrap().clone();
            self.press([list.at[0] + 9.0, list.at[1] + 9.0], double);
        }
    }

    #[test]
    fn boxes_are_found() {
        assert_eq!(box_at([10.0, 10.0], [100.0, 20.0]), Some(1));
        assert_eq!(box_at([10.0, 10.0], [97.0, 20.0]), None);
        assert_eq!(box_at([10.0, 10.0], [20.0, 90.0]), Some(8));
    }

    /// An empire's picture fills its box and the frame in the relation's
    /// colour goes over it, hiding the white edge it is painted with.
    #[test]
    fn a_boxs_coloured_frame_is_over_the_picture() {
        /// The race pictures come out a pixel wide, all others three.
        struct Named;
        impl Painter for Named {
            fn picture(&mut self, name: &str) -> Option<crate::image::Image> {
                let wide = if name.ends_with("_off") { 1 } else { 3 };
                let mut p = crate::image::Image::new(wide, wide);
                p.rgba.fill(255);
                Some(p)
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<crate::image::Image> {
                None
            }
        }
        let Some((state, layouts)) = game() else {
            return;
        };
        let desk = Desk::new(&state, &layouts);
        let colour = desk.x.boxes(&desk.game())[0].colour;
        let drawn = desk
            .x
            .inbox_pieces(&desk.game(), &layouts, [0.0; 2], &mut Named);
        let race = drawn
            .iter()
            .position(|p| p.image.width == 1 && p.size == SIZE)
            .expect("the race's picture");
        let mut white = crate::image::Image::new(1, 1);
        white.rgba.fill(255);
        let frame = crate::system_screen::coloured(white, colour);
        let corner = &drawn[race + 1];
        assert_eq!(corner.at, drawn[race].at);
        assert_eq!(corner.image.rgba[..3], frame.rgba[..3]);
    }

    /// The game gives each kind of a message its help from the list `HTFDX`
    /// (`0x432b30`) and each answer its from `HTFDR` (`0x434370`); the
    /// headers have none.
    #[test]
    fn each_message_and_answer_has_its_own_help() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let install = moo3_data::Install::from_env().unwrap().unwrap();
        let strings = install.strings("English").unwrap();
        let list = |name: &str, i: u8| strings.list(name).unwrap()[usize::from(i)].clone();
        let mut desk = Desk::new(&state, &layouts);
        desk.names.strings = install.strings("English").unwrap();
        desk.button(NEW_EXCHANGE);
        desk.pick(false);
        desk.button(NEW_EXCHANGE);
        let header = Row::Category(Category::Pronouncements);
        assert_eq!(desk.help(header), None);
        let all = offers(&state, ME, THEM);
        let all: Vec<Offer> = all.into_iter().flat_map(|(_, l)| l).collect();
        assert!(all.len() > 5);
        for o in all {
            let words = list("HTFDX", o.kind);
            assert!(words.len() > 20, "{}", o.kind);
            assert_eq!(desk.help(Row::Offer(o)), Some(words), "{}", o.kind);
        }
        teach(&mut state);
        let pact = Message::new(d::NON_AGGRESSION_PACT, THEM, ME, 3, false);
        reads(&mut state, vec![pact]);
        let mut desk = Desk::new(&state, &layouts);
        desk.names.strings = install.strings("English").unwrap();
        desk.button(VIEW_INCOMING);
        desk.pick(true);
        assert_eq!(desk.x.panel, Panel::Incoming);
        let lines = desk.x.type_lines(&desk.game(), &layouts);
        assert_eq!(lines.len(), 4);
        for l in lines {
            let Row::Reply(s) = l.row else { panic!() };
            assert_eq!(desk.help(l.row), Some(list("HTFDR", s)));
        }
    }

    #[test]
    fn a_message_is_picked_and_sent_once_a_turn() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let mut desk = Desk::new(&state, &layouts);
        // Nothing can be pressed before an empire is picked.
        assert!(desk.greyed(NEW_EXCHANGE) && desk.greyed(VIEW_INCOMING));
        desk.button(NEW_EXCHANGE);
        assert_eq!(desk.x.panel, Panel::Inbox);
        desk.pick(false);
        assert_eq!(desk.x.them, Some(THEM));
        assert!(!desk.greyed(NEW_EXCHANGE) && desk.greyed(VIEW_INCOMING));
        desk.button(NEW_EXCHANGE);
        assert_eq!(desk.x.panel, Panel::New);
        assert!(desk.greyed(SEND));
        // A header can be picked but not sent; its arrow folds it.
        desk.row(Row::Category(Category::Pronouncements), false);
        assert!(desk.greyed(SEND));
        let open = desk.x.type_lines(&desk.game(), &layouts).len();
        desk.row(Row::Category(Category::Pronouncements), true);
        assert!(desk.x.type_lines(&desk.game(), &layouts).len() < open);
        desk.row(Row::Category(Category::Pronouncements), true);
        assert_eq!(desk.x.type_lines(&desk.game(), &layouts).len(), open);
        // A kind, said another way, and sent.
        desk.offer(d::THREAT, false);
        assert!(!desk.greyed(SEND));
        // The right button opens no list.
        let on = named(&desk.areas(), EMPHASIS).unwrap().at;
        desk.press_with([on[0] + 2.0, on[1] + 2.0], false, true);
        assert!(!desk.x.menu_open());
        desk.button(EMPHASIS);
        assert!(desk.x.close_list() && !desk.x.close_list());
        assert_eq!(desk.x.panel, Panel::New);
        desk.button(EMPHASIS);
        let list = desk.x.menu_list(&desk.game(), &desk.areas()).unwrap();
        assert_eq!(list.items.len(), 7);
        let at = [list.at[0] + 3.0, list.at[1] + list.size[1] * 6.0 + 3.0];
        desk.press(at, false);
        desk.button(SEND);
        let sent = Command::SendMessage {
            to: THEM,
            kind: d::THREAT,
            emphasis: 6,
            justified: true,
        };
        assert_eq!(desk.queued, [sent]);
        assert_eq!(desk.x.panel, Panel::Inbox);
        assert_eq!(
            desk.x.boxes(&desk.game())[0].mark,
            Some("ico_dip_initiated")
        );
        // It opens again to look at only.
        desk.button(NEW_EXCHANGE);
        let (row, emphasis, _) = desk.x.picked(&desk.game());
        assert!(matches!(row, Some(Row::Offer(o)) if o.kind == d::THREAT));
        assert_eq!(emphasis, 6);
        assert!(desk.greyed(SEND) && desk.greyed(EMPHASIS));
        desk.offer(d::NON_AGGRESSION_PACT, true);
        assert_eq!(desk.queued.len(), 1);
        desk.button(RETURN);
        assert_eq!((desk.x.panel, desk.queued.len()), (Panel::Inbox, 1));
        let queued = desk.queued;
        play(&mut state.clone(), queued);
        state.turn += 1;
        // The next turn another can go, by a double click.
        let mut desk = Desk::new(&state, &layouts);
        desk.pick(false);
        desk.button(NEW_EXCHANGE);
        desk.offer(d::NON_AGGRESSION_PACT, true);
        assert!(matches!(
            desk.queued[..],
            [Command::SendMessage {
                kind: d::NON_AGGRESSION_PACT,
                emphasis: MIDDLE,
                ..
            }]
        ));
    }

    #[test]
    fn items_are_added_removed_and_traded() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        teach(&mut state);
        let mut desk = Desk::new(&state, &layouts);
        desk.pick(false);
        desk.button(NEW_EXCHANGE);
        desk.offer(d::GIFT, false);
        // Only what the player has shows for a gift.
        assert!(!desk.x.item_lines(&desk.game(), &layouts, 0).is_empty());
        assert!(desk.x.item_lines(&desk.game(), &layouts, 1).is_empty());
        assert!(desk.greyed(SEND) && desk.greyed(ADD[0]));
        let first = desk.item(0, false);
        assert!(!desk.greyed(ADD[0]));
        desk.button(ADD[0]);
        assert_eq!(desk.x.draft.chosen[0], [first]);
        assert!(!desk.greyed(SEND) && desk.greyed(ADD[0]));
        // Another kind starts afresh.
        desk.offer(d::EXCHANGE, false);
        assert!(desk.x.draft.chosen[0].is_empty());
        for _ in 0..MAX_ITEMS {
            desk.item(0, true);
        }
        assert!(desk.greyed(SEND), "nothing asked for yet");
        desk.item(0, false);
        assert!(desk.greyed(ADD[0]), "three at most");
        let asked = desk.item(1, true);
        assert!(!desk.greyed(SEND));
        // Adding on one side greys the other's button till a click there.
        desk.item(1, false);
        assert!(!desk.greyed(ADD[1]));
        desk.press_chosen(0, true);
        assert!(desk.greyed(ADD[1]) && desk.x.draft.pick[1].is_some());
        desk.button(ADD[1]);
        assert_eq!(desk.x.draft.chosen[1], [asked]);
        desk.item(1, false);
        assert!(!desk.greyed(ADD[1]));
        desk.item(0, true);
        // A chosen item is taken off, and goes last in its category.
        let gone = desk.x.draft.chosen[0][0];
        desk.press_chosen(0, false);
        assert_eq!(desk.view().texts[ADD[0]], "REMOVE SELECTED");
        desk.button(ADD[0]);
        assert_eq!(desk.x.draft.chosen[0].len(), 2);
        let stock = desk.x.stock(&desk.game(), 0);
        let list = stock.iter().find(|(c, _)| *c == category(gone)).unwrap();
        assert_eq!(list.1.last(), Some(&gone));
        desk.button(SEND);
        let Command::SendOffer {
            kind, gives, asks, ..
        } = &desk.queued[0]
        else {
            panic!("not an offer");
        };
        assert_eq!(
            (*kind, gives.len(), &asks[..]),
            (d::EXCHANGE, 2, &[asked][..])
        );
        // What was sent shows as it went.
        desk.button(NEW_EXCHANGE);
        let shown = desk.x.picked(&desk.game()).2;
        assert_eq!((shown[0].len(), shown[1].len()), (2, 1));
        assert!(desk.greyed(ADD[0]) && desk.greyed(SEND));
        let queued = desk.queued;
        play(&mut state, queued);
    }

    /// What they have is listed whether the player has seen it or not, in
    /// the order the empire keeps its planets.
    #[test]
    fn planets_never_seen_are_listed() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let theirs = |s: &GameState| -> Vec<(StarId, u8)> {
            s.planet_order(THEM)
                .into_iter()
                .flat_map(|(star, orbits)| orbits.into_iter().map(move |o| (star, o)))
                .collect()
        };
        let held = theirs(&state).len();
        for p in state.galaxy.systems.iter_mut().flatten().rev() {
            for p in p.planets.iter_mut().filter(|p| p.owner.is_none()).take(1) {
                p.owner = Some(THEM);
            }
        }
        let e = state.empires.iter().find(|e| e.id == THEM).unwrap();
        let seat = (e.home.unwrap(), e.capital.unwrap());
        let mut want = theirs(&state);
        assert!(want.len() > held);
        want.retain(|p| *p != seat);
        let unseen = |&(star, orbit): &(StarId, u8)| {
            let system = state.galaxy.systems[star.0 as usize].as_ref().unwrap();
            let p = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
            moo3_sim::fog::scan(p, ME) < moo3_sim::fog::Scan::Surface
        };
        assert!(want.iter().any(unseen));
        let mut desk = Desk::new(&state, &layouts);
        desk.pick(false);
        desk.button(NEW_EXCHANGE);
        desk.offer(d::DEMAND, false);
        let stock = desk.x.stock(&desk.game(), 1);
        let shown: Vec<_> = stock[0]
            .1
            .iter()
            .map(|g| match *g {
                Goods::Planet { star, orbit } => (star, orbit),
                g => panic!("{g:?}"),
            })
            .collect();
        assert_eq!(shown, want);
        // In 1.3 only those found, in the same order.
        let mut newer = state.clone();
        newer.edition = moo3_sim::Edition::V1_3;
        let mut desk = Desk::new(&newer, &layouts);
        desk.pick(false);
        desk.button(NEW_EXCHANGE);
        desk.offer(d::DEMAND, false);
        let stock = desk.x.stock(&desk.game(), 1);
        let planets = stock.iter().flat_map(|(_, l)| l).filter_map(|g| match *g {
            Goods::Planet { star, orbit } => Some((star, orbit)),
            _ => None,
        });
        want.retain(|p| !unseen(p));
        assert_eq!(planets.collect::<Vec<_>>(), want);
    }

    /// In 1.3 their planets are listed once the player has found them, or to
    /// put one back that was in the offer.
    #[test]
    fn only_planets_found_are_listed_in_1_3() {
        let mut s = crate::system_screen::tests::three_planets(true);
        let at = |orbit| Goods::Planet {
            star: StarId(0),
            orbit,
        };
        let on = |s: &GameState, back: &[Goods]| [1, 3].map(|orbit| listed(s, ME, back, at(orbit)));
        assert_eq!(on(&s, &[]), [true; 2], "the original lists all");
        s.edition = moo3_sim::Edition::V1_3;
        assert_eq!(on(&s, &[]), [true, false]);
        assert_eq!(on(&s, &[at(3)]), [true; 2], "taken out of the offer");
        let GameState { fog, galaxy, .. } = &mut s;
        assert!(fog.explore(galaxy, ME, StarId(0)));
        assert_eq!(on(&s, &[]), [true; 2], "explored");
    }

    #[test]
    fn messages_are_read_and_answered() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        teach(&mut state);
        let from = |kind| Message::new(kind, THEM, ME, 3, false);
        reads(
            &mut state,
            vec![
                from(d::WARNING),
                from(d::NON_AGGRESSION_PACT),
                from(d::ECONOMIC_TRADE),
            ],
        );
        let mut desk = Desk::new(&state, &layouts);
        let b = desk.x.boxes(&desk.game()).remove(0);
        assert_eq!((b.messages, b.unread, b.mark), (3, true, None));
        // A double click on the box opens the messages, with their theme.
        desk.pick(true);
        assert_eq!((desk.x.panel, desk.x.page), (Panel::Incoming, 0));
        assert_eq!(desk.theme, Some(THEM));
        // A warning takes no answer.
        assert!(desk.x.type_lines(&desk.game(), &layouts).is_empty());
        assert!(desk.greyed(SEND) && desk.greyed(EMPHASIS));
        desk.button(PREVIOUS);
        assert_eq!(desk.x.page, 0);
        desk.button(NEXT);
        assert_eq!(desk.x.page, 1);
        let lines = desk.x.type_lines(&desk.game(), &layouts);
        let rows: Vec<Row> = lines.iter().map(|l| l.row).collect();
        assert_eq!(rows, [0, 2, 3, 4].map(Row::Reply));
        // A counter-offer wants something of theirs.
        desk.row(Row::Reply(status::COUNTER), true);
        assert!(desk.queued.is_empty() && desk.greyed(SEND));
        assert!(desk.x.item_lines(&desk.game(), &layouts, 0).is_empty());
        let asked = desk.item(1, true);
        desk.button(SEND);
        // On to the next one, whose answer a double click sends.
        assert_eq!((desk.x.panel, desk.x.page), (Panel::Incoming, 2));
        assert!(!desk.x.boxes(&desk.game())[0].unread);
        desk.row(Row::Reply(status::ACCEPTED), true);
        assert_eq!((desk.x.panel, desk.theme), (Panel::Inbox, None));
        assert_eq!(
            desk.queued,
            [
                Command::CounterMessage {
                    to: THEM,
                    index: 1,
                    emphasis: MIDDLE,
                    asks: vec![asked],
                },
                Command::ReplyMessage {
                    to: THEM,
                    index: 2,
                    status: status::ACCEPTED,
                    emphasis: MIDDLE,
                },
            ]
        );
        assert_eq!(desk.x.boxes(&desk.game())[0].mark, Some("ico_dip_replied"));
        // An answer given stays as it is.
        desk.button(VIEW_INCOMING);
        assert_eq!(desk.x.page, 0);
        desk.button(NEXT);
        desk.row(Row::Reply(status::REFUSED), true);
        assert_eq!(desk.queued.len(), 2);
        assert!(desk.greyed(EMPHASIS));
        let queued = desk.queued;
        play(&mut state, queued);
    }

    /// The original lists the answers for a gift too, and all of them can
    /// be sent.
    #[test]
    fn a_gift_can_be_answered() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        teach(&mut state);
        for answer in [0, 2, 3, 4] {
            let mut state = state.clone();
            let mut gift = Message::new(d::GIFT, THEM, ME, 3, false);
            gift.items[0] = vec![Item {
                goods: Goods::Tech(0),
                worth: [1, 1],
            }];
            reads(&mut state, vec![gift]);
            let mut desk = Desk::new(&state, &layouts);
            desk.pick(true);
            let lines = desk.x.type_lines(&desk.game(), &layouts);
            let rows: Vec<Row> = lines.iter().map(|l| l.row).collect();
            assert_eq!(rows, [0, 2, 3, 4].map(Row::Reply));
            assert!(!desk.greyed(EMPHASIS));
            desk.row(Row::Reply(answer), false);
            if answer == status::COUNTER {
                desk.item(1, true);
            }
            desk.button(SEND);
            assert_eq!(desk.queued.len(), 1, "{answer}");
            assert_eq!(desk.x.boxes(&desk.game())[0].mark, Some("ico_dip_replied"));
            let queued = desk.queued;
            play(&mut state, queued);
        }
    }

    #[test]
    fn a_counter_offer_shows_what_is_traded() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        // The player's own proposal waits once it is countered; one of
        // theirs the player countered comes back with their last word.
        let mut own = Message::new(d::NON_AGGRESSION_PACT, ME, THEM, 3, false);
        let tribute = Goods::Promise {
            kind: d::PAY_TRIBUTE,
            against: None,
        };
        own.counter = vec![Item {
            goods: tribute,
            worth: [1, 1],
        }];
        let mut theirs = own.clone();
        (theirs.from, theirs.to) = (THEM, ME);
        theirs.status = status::ACCEPTED;
        own.status = status::COUNTER;
        reads(&mut state, vec![theirs, own]);
        let mut desk = Desk::new(&state, &layouts);
        desk.pick(true);
        assert!(desk.x.type_lines(&desk.game(), &layouts).is_empty());
        desk.button(NEXT);
        let lines = desk.x.type_lines(&desk.game(), &layouts);
        let rows: Vec<Row> = lines.iter().map(|l| l.row).collect();
        // A counter-offer takes no counter-offer.
        assert_eq!(rows, [0, 2, 4].map(Row::Reply));
        desk.row(Row::Reply(status::ACCEPTED), false);
        desk.button(VIEW_ITEMS);
        assert!(desk.greyed(SEND), "the answer picked is dropped");
        let mine = desk.x.item_lines(&desk.game(), &layouts, 0);
        assert_eq!(mine.len(), 1);
        assert!(desk.x.item_lines(&desk.game(), &layouts, 1).is_empty());
        desk.button(VIEW_ITEMS);
        assert!(!desk.x.trading(&desk.game()));
        desk.row(Row::Reply(status::ACCEPTED), true);
        assert!(matches!(
            desk.queued[..],
            [Command::ReplyMessage { index: 1, .. }]
        ));
    }

    #[test]
    fn another_turn_starts_afresh() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let mut desk = Desk::new(&state, &layouts);
        desk.pick(false);
        desk.button(NEW_EXCHANGE);
        desk.offer(d::THREAT, false);
        let x = desk.x;
        state.turn += 1;
        let desk = Desk::new(&state, &layouts);
        let now = x.now(&desk.game());
        // The original builds the tab again each turn, with nobody picked
        // (`0x435b10`).
        assert_eq!((now.panel, now.them), (Panel::Inbox, None));
        assert_eq!(now.draft, Draft::default());
        // Someone only watching can send nothing.
        let mut watching = desk.game();
        watching.player = None;
        assert_eq!(x.order(&watching), None);
    }

    #[test]
    fn the_diplomacy_tab_opens_with_nobody_picked() {
        let Some((state, layouts)) = game() else {
            return;
        };
        let mut desk = Desk::new(&state, &layouts);
        assert!(desk.greyed(NEW_EXCHANGE) && desk.greyed(VIEW_INCOMING));
        desk.pick(false);
        assert_eq!(desk.x.them, Some(THEM));
        // Back from an exchange, the empire stays picked (`0x42fb30`).
        desk.button(NEW_EXCHANGE);
        desk.button(RETURN);
        assert_eq!((desk.x.panel, desk.x.them), (Panel::Inbox, Some(THEM)));
        desk.x.open();
        assert_eq!(desk.x.them, None);
        assert!(!desk.view().texts.contains_key("Header#2"));
        assert!(desk.greyed(NEW_EXCHANGE) && desk.greyed(VIEW_INCOMING));
    }

    #[test]
    fn an_answer_to_ones_own_proposal_is_only_read() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let mut own = Message::new(d::NON_AGGRESSION_PACT, ME, THEM, 3, false);
        (own.status, own.reply_emphasis) = (status::REFUSED, 4);
        reads(&mut state, vec![own]);
        let mut desk = Desk::new(&state, &layouts);
        let b = desk.x.boxes(&desk.game()).remove(0);
        assert_eq!((b.messages, b.unread, b.mark), (1, true, None));
        desk.pick(true);
        assert_eq!(desk.x.panel, Panel::Incoming);
        assert!(desk.x.type_lines(&desk.game(), &layouts).is_empty());
        assert!(desk.greyed(SEND) && desk.greyed(EMPHASIS));
    }

    /// The boxes are in empire order (`0x4355a0` walks the ids), whoever is
    /// picked or has written, and war colours the one it is declared on.
    #[test]
    fn boxes_keep_their_order_and_colour() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        for id in 3..6 {
            let mut e = state.empire(THEM).unwrap().clone();
            e.id = EmpireId(id);
            state.empires.push(e);
        }
        let alive: Vec<EmpireId> = state.empires.iter().map(|e| e.id).collect();
        let others: Vec<EmpireId> = alive.into_iter().filter(|e| *e != ME).collect();
        assert!(others.len() > 2, "{others:?}");
        let first = state.diplomacy.relations[0].clone();
        state.diplomacy.relations = others
            .iter()
            .map(|&e| {
                let mut r = first.clone();
                r.empires = (ME.min(e), ME.max(e));
                r
            })
            .collect();
        let row = |desk: &Desk| -> Vec<(EmpireId, usize, [u8; 3])> {
            let boxes = desk.x.boxes(&desk.game());
            boxes
                .iter()
                .map(|b| (b.empire, b.messages, b.colour))
                .collect()
        };
        let mut desk = Desk::new(&state, &layouts);
        let before = row(&desk);
        let order: Vec<EmpireId> = before.iter().map(|b| b.0).collect();
        assert_eq!(order, others);
        desk.pick(false);
        assert_eq!(row(&desk), before);
        // War on the third; the second writes.
        let mut later = state.clone();
        let war = later.diplomacy.relation_mut(ME, others[2]).unwrap();
        war.stance = d::Stance::War;
        let kind = d::ECONOMIC_TRADE;
        later
            .diplomacy
            .relation_mut(ME, others[1])
            .unwrap()
            .side_mut(ME)
            .unwrap()
            .read = vec![Message::new(kind, others[1], ME, 0, false)];
        let after = row(&Desk::new(&later, &layouts));
        let mut want = before;
        want[1].1 = 1;
        want[2].2 = relation_colour(5);
        assert_ne!(relation_colour(5), relation_colour(3));
        assert_eq!(after, want);
    }

    /// Every kind of message has words in the install's sheets, the same
    /// each time it is opened.
    #[test]
    fn ambassadors_have_words_for_every_kind() {
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let dir = std::env::var_os("MOO3_INSTALL_DIR").unwrap();
        let install = moo3_data::install::Install::open(dir).unwrap();
        let mut names = Names {
            diplo: moo3_data::rules::diplo_words::load(&install.rules().unwrap()),
            strings: install.strings("English").unwrap(),
            ..Names::default()
        };
        let mut read: Vec<Message> = (1..34)
            .map(|k| Message::new(k, THEM, ME, k % 7, false))
            .collect();
        for answer in 0..5 {
            let mut own = Message::new(d::NON_AGGRESSION_PACT, ME, THEM, 3, false);
            (own.status, own.reply_emphasis) = (answer, answer + 1);
            read.push(own);
        }
        reads(&mut state, read.clone());
        let mut desk = Desk::new(&state, &layouts);
        std::mem::swap(&mut desk.names, &mut names);
        let game = desk.game();
        for (i, m) in read.iter().enumerate() {
            let said = game.words(THEM, i as u32);
            println!("{} {}: {said:?}", m.kind, m.status);
            let said = said.expect("words");
            assert!(
                said.contains(&game.empire(THEM)) || said.len() > 10,
                "{said}"
            );
            assert!(!said.contains('%'), "{said}");
            assert_eq!(game.words(THEM, i as u32), Some(said));
        }
        // Without the sheets, the message's name.
        desk.names.diplo = Default::default();
        assert_eq!(desk.game().words(THEM, 0), None);
    }

    /// The heading and the words of a gift, by the game's own version: the
    /// original's stay as they were, faults and all.
    #[test]
    fn only_a_game_of_1_3_speaks_properly() {
        use moo3_sim::edition::Edition;
        let Some((mut state, layouts)) = game() else {
            return;
        };
        let dir = std::env::var_os("MOO3_INSTALL_DIR").unwrap();
        let install = moo3_data::install::Install::open(dir).unwrap();
        let mut gift = Message::new(d::GIFT, THEM, ME, 3, false);
        gift.items[0] = vec![Item {
            goods: Goods::Tech(0),
            worth: [1, 1],
        }];
        let read = vec![gift, Message::new(d::END_EMBARGO, THEM, ME, 3, false)];
        reads(&mut state, read.clone());
        for edition in Edition::ALL {
            state.edition = edition;
            let mut desk = Desk::new(&state, &layouts);
            desk.names.diplo = moo3_data::rules::diplo_words::load(&install.rules().unwrap());
            desk.names.strings = install.strings("English").unwrap();
            let game = desk.game();
            let said: Vec<String> = (0..2).map(|i| game.words(THEM, i).unwrap()).collect();
            let name = game.goods(Goods::Tech(0));
            let heading = |x: &Exchange| x.view(&desk.game()).texts.get(LIST_HEADING).cloned();
            let mut x = desk.x.clone();
            let mut headings = Vec::new();
            for panel in [Panel::New, Panel::Incoming] {
                x.panel = panel;
                headings.push(heading(&x));
            }
            if edition.is_original() {
                let mut row = 0;
                for (n, m) in read.iter().enumerate() {
                    let mut dice = Dice::new(ambassador::seed(state.turn, n as u32, m));
                    let ruler = state.empire(ME).unwrap().ruler.as_ref();
                    let (name, title) = ruler
                        .map(|r| (r.name.full(), r.name.title.trim().to_owned()))
                        .unwrap_or_default();
                    let people = People {
                        them: &game.empire(THEM),
                        me: &game.empire(ME),
                        ruler: &name,
                        title: &title,
                        species: game.species(ME).unwrap(),
                    };
                    let (words, strings) = (&game.names.diplo, &game.names.strings);
                    let old = ambassador::speak(words, strings, people, m, ME, &mut dice, &mut row);
                    assert_eq!(old.as_ref(), Some(&said[n]));
                }
                assert!(!said[0].contains(name.trim()), "{}", said[0]);
                assert_eq!(headings, [None, None]);
            } else {
                assert!(said[0].contains(name.trim()), "{}", said[0]);
                assert!(said[1].contains("embargo"), "{}", said[1]);
                let (new, answer) = (headings[0].as_ref(), headings[1].as_ref());
                assert!(new.unwrap().starts_with("OFFER"), "{new:?}");
                assert!(answer.unwrap().starts_with("RESPOND WITH"), "{answer:?}");
            }
        }
    }
}
