//! The foreign office's ORION SENATE tab: the LAWS and BILLS lists, the
//! CAST YOUR VOTE panel a click on a bill opens over the chamber, the
//! panel a click on a law does, and PROPOSE NEW BILL ([`propose`]). One of
//! the three is open at a time, and each slides in and out ([`Tab::step`]).
//!
//! The original fills the lists at `0x43b610` (a law's row `0x43b370`, the
//! bills `0x437a30`, a row's icon `0x4377c0`), a bill's panel at
//! `0x438f20` and a law's at `0x438220`.
//! See `docs/reverse-engineering/ui-layouts.md`, "Foreign office: Orion
//! Senate".
//!
//! Nothing here changes the game: a click gives back a [`Command`]. The
//! original's senate orders act on its own copy of the senate at once, so
//! the tab shows the senate with the orders queued this turn carried out
//! ([`shown_senate`]).

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use moo3_core::EmpireId;
use moo3_data::layout::{Kind, Layout, Node};
use moo3_data::rules::senate::LawRules;
use moo3_data::Strings;
use moo3_sim::senate::{kind, punish, seat, vote, Bill, BillId, Senate, VOTE_TURNS};
use moo3_sim::{Command, GameState};

use crate::diplomacy_screen::named;
use crate::image::Placed;
use crate::main_screen::{bill_title, shown_empire, ELECTION_AT, SENATE_TAB};
use crate::screen::{self, colour_15, Area, Painter, View};
use crate::system_screen::GREYED;

use crate::scroll_bar::{self as bar, Bar};
use propose::Propose;

pub mod propose;

type Layouts = HashMap<String, Layout>;

/// The lists' boxes.
pub const LAWS: &str = "LawsLstR";
pub const BILLS: &str = "BllsLstR";
/// The panel, its vote buttons' box, and its two buttons.
pub const PANEL: &str = "BillDtlR";
pub const VOTE: &str = "CastVteR";
pub const CAST: &str = "CstVoteR";
pub const CLOSE: &str = "BillClsR";
/// A law's panel, IGNORE THIS LAW's buttons (Yes, No) and CLOSE.
pub const LAW_PANEL: &str = "LawDtlsR";
pub const IGNORE: &str = "IgnrLawR";
pub const LAW_CLOSE: &str = "LawClseR";
/// Its scrolling box, the list in it, and the rows as tall as their words
/// with the least they stand (`0x438220`).
const LAW_BOX: &str = "LawDtRct";
const LAW_LIST: &str = "LawDtLst";
const LAW_GROWS: [(&str, f32); 3] = [("LwSumPnl", 15.0), ("OthVoteR", 0.0), ("LawDescR", 0.0)];
/// The panel's parent, which parks it at its own right edge.
const PANELS: &str = "LawPnlsR";
/// The frames of the two lists, which hide what slides under them.
const FRAMES: [&str; 2] = ["LawsRect", "BllsRect"];
/// PROPOSE NEW BILL's ground, a tile that stays while what is in it
/// changes: the heading button alone (`FO_ProposeNewBill_P1`'s), 20 high
/// at the tab's foot, or the panel ([`propose::PANEL`]).
const GROUND: &str = "NwBilRct";
const HEADING: &str = "NewBllR1";
pub const PROPOSE_OPEN: &str = "ToNwBll2";
/// How many times over PROPOSE NEW BILL slides its way in a second when the
/// UI ANIMATION SPEED sets none (`0x728c60`, the button's own `+0x84`). A
/// law's or bill's panel has its own speed ([`crate::slide::edge`], called
/// from `0x438220`, `0x438f20` and `0x437fe0`).
const UNROLL: f32 = 7.0;
/// The panel's words: its title, the line in the blue box, and its two
/// scrolling texts (box, list).
const TITLE: &str = "BillNmeR";
const STATUS: &str = "VteStusR";
const TEXTS: [(&str, &str); 2] = [("BlClsRct", "BlClsLst"), ("BlTxtRct", "BlTxtLst")];
/// The box the vote table's rows go in.
const VOTES: &str = "BlVteRct";

/// The rows' templates: layout and rect; and the icon in a list's row.
const LAW_ROW: (&str, &str, &str) = (SENATE_TAB, "LawTempR", "LawIconR");
const BILL_ROW: (&str, &str, &str) = ("FO_SenateBill", "BillTmpR", "BllIconR");
const VOTE_ROW: (&str, &str) = ("FO_BillStatus_Template", "BlStaTmp");

/// The names' colours, 15-bit RGB (set up at `0x43bb50`).
const ELECTION: u16 = 0x3def; // (15, 15, 15)
const WAITING: u16 = 0x01e0; // (0, 15, 0)
const VOTING: u16 = 0x3de0; // (15, 15, 0)
const CLOSING: u16 = 0x3c00; // (15, 0, 0)
const PUNISHED: u16 = 0x001f; // (0, 0, 31)
/// An ignored law's (`0x769680(0)`).
const IGNORED: u16 = 0x7c00; // (31, 0, 0)

/// The vote buttons in [`VOTE`], by name order (`RBtnR001` Postpone,
/// `RBtnR002` Abstain, `RBtnR003` Nay, `RBtnR004` Yea). Each stands for
/// the vote of its place; [`vote::NONE`] postpones.
const VOTE_BUTTONS: [&str; 4] = ["RBtnR001", "RBtnR002", "RBtnR003", "RBtnR004"];

/// Each punishment's proposal, by bit (`0x5c1be0`).
const PUNISHMENTS: [(u8, u8); 7] = [
    (punish::SANCTIONS, kind::SANCTIONS),
    (punish::EMBARGO, kind::EMBARGO),
    (punish::REDUCTION, kind::REDUCTION),
    (punish::ISOLATION, kind::ISOLATION),
    (punish::EXPULSION, kind::EXPULSION),
    (punish::LIMITED_WAR, kind::LIMITED_WAR),
    (punish::TOTAL_WAR, kind::TOTAL_WAR),
];

/// What the tab reads.
pub struct Game<'a> {
    pub state: &'a GameState,
    pub strings: &'a Strings,
    pub player: Option<EmpireId>,
    pub queued: &'a [Command],
}

/// A row or button of the tab that opens a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Law(usize),
    Bill(usize),
    Propose,
}

/// What the player has open on the tab.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tab {
    /// The bill picked, by its place in [`shown_senate`]'s bills.
    pub bill: Option<usize>,
    /// The law picked, likewise by its place in the laws in force. Only
    /// one of the panels is open at a time.
    pub law: Option<usize>,
    /// PROPOSE NEW BILL is open, and what is picked on it.
    pub proposing: bool,
    propose: Propose,
    /// The vote chosen but not cast yet.
    choice: u8,
    /// The boxes' scroll bars.
    bars: BTreeMap<&'static str, Bar>,
    /// How much of its way in the open panel has gone, whether it is on
    /// its way out, and what opens when it is out.
    way: f32,
    shut: bool,
    next: Option<Press>,
    /// PROPOSE NEW BILL has just come all the way up: it shows empty for a
    /// picture before its contents come (states 1 to 2 of `0x728c60`).
    bare: bool,
    /// When it last moved.
    last: Option<Instant>,
}

/// A row of a list.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    words: String,
    colour: [u8; 3],
    icon: &'static str,
    picked: bool,
}

/// How the orders name a bill: whether it is a law, its id, its target.
fn key(bill: &Bill) -> (bool, u16, Option<EmpireId>) {
    match bill.id {
        BillId::Proposal(k) => (false, u16::from(k), bill.target),
        BillId::Law(row) => (true, row, bill.target),
    }
}

fn bill_id(law: bool, id: u16) -> Option<BillId> {
    if law {
        return Some(BillId::Law(id));
    }
    u8::try_from(id).ok().map(BillId::Proposal)
}

/// The senate with the player's orders of this turn carried out. One the
/// senate refuses (an observer's) changes nothing.
pub fn shown_senate(state: &GameState, me: EmpireId, queued: &[Command]) -> Senate {
    let mut senate = state.senate.clone();
    for c in queued {
        // What the senate refuses here it refuses in the turn too.
        let _refused = match c {
            Command::SenatePropose { kind, target } => senate.propose(me, *kind, *target).err(),
            Command::SenateSecond { law, id, target } => {
                bill_id(*law, *id).and_then(|b| senate.second(me, b, *target).err())
            }
            Command::SenateVote {
                law,
                id,
                target,
                vote,
            } => bill_id(*law, *id).and_then(|b| senate.cast(me, b, *target, *vote).err()),
            Command::SenateBallot { candidate } => senate.ballot(me, *candidate).err(),
            Command::IgnoreLaw { law, on } => {
                senate.ignore(me, *law, *on);
                None
            }
            _ => None,
        };
    }
    senate
}

/// `me`'s vote on a bill.
fn my_vote(bill: &Bill, me: EmpireId) -> u8 {
    let slot = usize::try_from(me.0).unwrap_or(usize::MAX);
    bill.votes.get(slot).copied().unwrap_or(vote::NONE)
}

/// Whether the player seconds the bill this turn (the original keeps the
/// ones it did in a list of its own).
fn seconding(bill: &Bill, queued: &[Command]) -> bool {
    queued.iter().any(|c| {
        matches!(c, Command::SenateSecond { law, id, target }
            if (*law, *id, *target) == key(bill))
    })
}

/// A bill's icon (`0x4377c0`); the later rules win.
fn bill_icon(bill: &Bill, me: EmpireId) -> &'static str {
    if bill.stage == VOTE_TURNS + 1 {
        return "Icon_SenateClosing";
    }
    match my_vote(bill, me) {
        vote::ABSTAIN => return "Icon_SenateAbstain",
        vote::AGAINST => return "Icon_SenateNea",
        vote::FOR => return "Icon_SenateYea",
        _ => {}
    }
    if bill.seconder == Some(me) {
        "Icon_SenateSecond"
    } else if bill.stage == 0 || (bill.stage == 1 && bill.proposer == Some(me)) {
        "Icon_SenateProposed"
    } else if bill.stage == 1 {
        "Icon_SenateNew"
    } else {
        ""
    }
}

/// A bill's words with the empire it is about in for `%empire%`. The strings
/// write a percent sign twice (`by 5%%.`), as the original's statement
/// generator makes one of two.
fn about(state: &GameState, words: &str, target: Option<EmpireId>) -> String {
    let name = target
        .and_then(|e| state.empire(e))
        .map_or("UNKNOWN", |e| &e.name);
    words.trim().replace("%%", "%").replace("%empire%", name)
}

/// A bill's closing words and what it proposes (its class' slots `+0x10`
/// and `+0x14`, `0x5c43e0` and `0x5c4510`).
fn bill_words(game: &Game, bill: &Bill) -> [String; 2] {
    let rules = game.state.races.as_ref().map(|r| &r.senate);
    let keys = match bill.id {
        BillId::Proposal(k) => rules
            .and_then(|r| r.proposals.get(usize::from(k)))
            .map(|p| [&p.closing, &p.proposal]),
        BillId::Law(row) => rules
            .and_then(|r| r.laws.get(usize::from(row)))
            .map(|l| [&l.closing, &l.proposal]),
    };
    keys.map_or_else(Default::default, |keys| {
        keys.map(|k| about(game.state, game.strings.get(k).unwrap_or(""), bill.target))
    })
}

fn string<'a>(game: &Game<'a>, key: &str, english: &'a str) -> &'a str {
    game.strings.get(key).unwrap_or(english)
}

/// A string as the original's text boxes take it by its key: a key with
/// no string leaves the text as it was, here empty (`0x72b6c0`).
fn shown_string(game: &Game, key: &str) -> String {
    game.strings.get(key).unwrap_or("").trim().to_owned()
}

/// The words of a law's panel (`0x438220`), by the rects they go in.
fn law_words(game: &Game, law: &Bill, me: EmpireId) -> Vec<(&'static str, String)> {
    let row = match law.id {
        BillId::Law(row) => Some(row),
        BillId::Proposal(_) => None,
    };
    let rules = game.state.races.as_ref().map(|r| &r.senate);
    let rule = row.and_then(|r| rules?.laws.get(usize::from(r)));
    let (yea, nay) = (
        string(game, "FOVTEYAY", "Yea").trim(),
        string(game, "FOVTENAY", "Nay").trim(),
    );
    let turns = match law.turns {
        0 => string(game, "FOLAWPRM", "This law doesn't expire").to_owned(),
        n => string(game, "FOTRNLFT", "Effective for %turns% more turns")
            .replace("%turns%", &n.to_string()),
    };
    let proposer = match law.proposer.and_then(|e| game.state.empire(e)) {
        Some(e) => e.name.clone(),
        None => string(game, "FOCTZGAL", "Citizens of the Galaxy").to_owned(),
    };
    let tally = string(game, "FOABYDAT", "%yays% to %nays% votes")
        .replace("%yays%", &law.yes.to_string())
        .replace("%nays%", &law.no.to_string());
    let mine = match my_vote(law, me) {
        vote::ABSTAIN => string(game, "FOVTEABS", "Abstain"),
        vote::AGAINST => nay,
        vote::FOR => yea,
        _ => string(game, "FOVTENON", "No Vote"),
    };
    let others = game.state.empires.iter().filter(|e| e.id != me);
    let others: Vec<String> = others
        .filter_map(|e| {
            let words = match my_vote(law, e.id) {
                vote::ABSTAIN => string(game, "FOOTHABS", "%empire%: abstained").to_owned(),
                vote::AGAINST => {
                    string(game, "FOOTHVTF", "%empire%: %vote%").replace("%vote%", nay)
                }
                vote::FOR => string(game, "FOOTHVTF", "%empire%: %vote%").replace("%vote%", yea),
                _ => return None,
            };
            Some(words.trim().replace("%empire%", &e.name))
        })
        .collect();
    let of_rule = |key: fn(&LawRules) -> &String| {
        rule.map(|r| shown_string(game, key(r))).unwrap_or_default()
    };
    // The game has no text for what a law does (original bug 127).
    let mut does = of_rule(|r| &r.description);
    if does.is_empty() && !game.state.edition.is_original() {
        let ours = rule.and_then(crate::missing_words::law);
        does = ours.unwrap_or_default().to_owned();
    }
    vec![
        (
            "LawTitlR",
            bill_title(game.state, game.strings, law.id, law.target),
        ),
        ("TurnsLbl", turns.trim().to_owned()),
        ("LwSumPnl", of_rule(|r| &r.summary)),
        ("PrpByDat", proposer.trim().to_owned()),
        ("PrpGCDat", law.years[0].to_string()),
        ("AppByDat", tally.trim().to_owned()),
        ("AppGCDat", law.years[1].to_string()),
        ("YurVtDat", mine.trim().to_owned()),
        ("OthVoteR", others.join("/p")),
        ("LawDescR", does),
    ]
}

/// A row's template.
fn template<'a>(layouts: &'a Layouts, layout: &str, rect: &str) -> Option<(&'a Layout, &'a Node)> {
    let layout = layouts.get(&layout.to_ascii_lowercase())?;
    let node = layout
        .nodes
        .iter()
        .find(|n| n.kind == Kind::Rect && n.name.text() == rect)?;
    Some((layout, node))
}

/// In 1.3 whoever has no vote in the senate finds the buttons that want one
/// grey (`docs/original-bugs.md`, 120).
fn barred(state: &GameState, me: EmpireId) -> bool {
    !state.edition.is_original() && !state.senate.can_vote(me)
}

impl Tab {
    fn open<'a>(&self, senate: &'a Senate) -> Option<&'a Bill> {
        // No bill opens while an election runs.
        self.bill
            .filter(|_| !senate.election)
            .and_then(|i| senate.bills.get(i))
    }

    /// The law whose panel is open.
    fn open_law<'a>(&self, senate: &'a Senate) -> Option<&'a Bill> {
        self.law
            .filter(|_| !senate.election)
            .and_then(|i| senate.laws.get(i))
    }

    /// Whether a panel is open, or on its way.
    fn panel_open(&self) -> bool {
        self.bill.is_some() || self.law.is_some() || self.proposing
    }

    /// Whether a panel is on its way in or out.
    pub fn moving(&self) -> bool {
        self.panel_open() && (self.shut || self.way < 1.0 || self.bare)
    }

    /// Shuts whatever is open at once, as when the turn changes.
    pub fn close(&mut self) {
        self.fill(None);
        (self.way, self.shut, self.next, self.last) = (0.0, false, None, None);
        self.bare = false;
    }

    /// Whether REGARDING EMPIRE's list is open.
    pub fn menu_open(&self) -> bool {
        self.proposing && self.propose.menu_open()
    }

    /// Closes that list; whether it was open.
    pub fn close_menu(&mut self) -> bool {
        self.menu_open() && self.propose.close_menu()
    }

    /// The panel starts on its way out.
    fn leave(&mut self) {
        self.shut = self.panel_open();
    }

    /// Opens a bill by its id and the empire it is about, as the SitRep's
    /// link to it does (`0x456e00` leaves it in `0x97f1e8`); nothing for one
    /// no longer before the senate.
    pub fn open_bill(&mut self, senate: &Senate, id: BillId, target: Option<EmpireId>) {
        self.close();
        let mut bills = senate.bills.iter();
        if let Some(n) = bills.position(|b| b.id == id && b.target == target) {
            self.press(Press::Bill(n));
        }
    }

    /// A row or the heading is pressed (`0x43a4c0`, `0x43a6a0`): another
    /// row of the open panel's list fills it where it is; with another
    /// panel open, that one slides out first and the press counts when it
    /// is gone (`0x437eb0`, `0x43a8f0`).
    fn press(&mut self, what: Press) {
        let same = match what {
            Press::Law(_) => self.law.is_some(),
            Press::Bill(_) => self.bill.is_some(),
            Press::Propose => self.proposing,
        };
        if !self.panel_open() {
            self.fill(Some(what));
            (self.way, self.shut, self.last) = (0.0, false, None);
        } else if same && !self.shut {
            self.fill(Some(what));
        } else {
            self.shut = true;
            self.next = Some(what);
        }
    }

    /// What the open panel shows, from its top.
    fn fill(&mut self, what: Option<Press>) {
        self.bill = None;
        self.law = None;
        self.proposing = false;
        match what {
            Some(Press::Law(n)) => self.law = Some(n),
            Some(Press::Bill(n)) => self.bill = Some(n),
            Some(Press::Propose) => {
                self.proposing = true;
                self.propose = Propose::default();
            }
            None => {}
        }
        self.choice = vote::NONE;
        self.bars.retain(|b, _| [LAWS, BILLS].contains(b));
    }

    /// Moves whatever is on its way to its end.
    pub fn settle(&mut self) {
        while self.moving() {
            let now = Instant::now();
            self.step(now, 0.0);
            self.step(now + std::time::Duration::from_secs(1), 0.0);
        }
    }

    /// Moves the panel on to `at`. `speed` is the UI ANIMATION SPEED,
    /// which only PROPOSE NEW BILL heeds.
    pub fn step(&mut self, at: Instant, speed: f32) {
        let off = speed >= crate::slide::OFF;
        if self.moving() {
            let passed = match self.last {
                _ if off => 1.0,
                last => last.map_or(0.0, |l| at.duration_since(l).as_secs_f32()),
            };
            let speed = match (self.proposing, speed > 0.0) {
                (false, _) => crate::slide::edge(speed),
                (true, true) => speed,
                (true, false) => UNROLL,
            };
            self.last = Some(at);
            if !self.shut {
                let full = self.way >= 1.0;
                self.way = (self.way + passed * speed).min(1.0);
                self.bare = self.proposing && self.way >= 1.0 && !full && !off;
            } else {
                self.way -= passed * speed;
                if self.way <= 0.0 {
                    let next = self.next.take();
                    self.close();
                    if let Some(next) = next {
                        self.press(next);
                        if off {
                            self.step(at, speed);
                        }
                    }
                }
            }
        }
        if !self.moving() {
            self.last = None;
        }
    }

    /// The LAWS list: the laws in force, then the punishments in force
    /// (`0x5c1430`), each by the title of the proposal that began it.
    /// A law `me` ignores is in red, with its own icon.
    fn laws(&self, game: &Game, senate: &Senate, me: EmpireId) -> Vec<Row> {
        let row = |words, colour| Row {
            words,
            colour: if senate.election {
                colour_15(ELECTION)
            } else {
                colour
            },
            icon: "Icon_SenateYea",
            picked: false,
        };
        let title = |id, target| bill_title(game.state, game.strings, id, target);
        let laws = senate.laws.iter().enumerate().map(|(i, l)| {
            let ignored = matches!(l.id, BillId::Law(n) if senate.ignores(me, n));
            let colour = if ignored { colour_15(IGNORED) } else { [0; 3] };
            Row {
                icon: if ignored {
                    "Icon_SenateIgnore"
                } else {
                    "Icon_SenateYea"
                },
                picked: self.law == Some(i) && !senate.election,
                ..row(title(l.id, l.target), colour)
            }
        });
        let empires = game.state.empires.iter();
        let punished = empires.flat_map(|e| {
            PUNISHMENTS
                .iter()
                .filter(|(bit, _)| senate.is_punished(e.id, *bit))
                .map(|(_, k)| title(BillId::Proposal(*k), Some(e.id)))
        });
        laws.chain(punished.map(|t| row(t, colour_15(PUNISHED))))
            .collect()
    }

    fn bills(&self, game: &Game, senate: &Senate, me: EmpireId) -> Vec<Row> {
        let row = |(i, b): (usize, &Bill)| Row {
            words: bill_title(game.state, game.strings, b.id, b.target),
            colour: colour_15(if senate.election {
                ELECTION
            } else if b.stage == VOTE_TURNS + 1 {
                CLOSING
            } else if b.stage > 1 || seconding(b, game.queued) {
                VOTING
            } else {
                WAITING
            }),
            icon: bill_icon(b, me),
            picked: self.bill == Some(i) && !senate.election,
        };
        senate.bills.iter().enumerate().map(row).collect()
    }

    /// The members' votes: name, number of votes, and how each voted.
    fn votes(&self, game: &Game, senate: &Senate, bill: &Bill) -> Vec<[String; 3]> {
        const ENGLISH: [&str; 5] = ["Not allowed", "Not specified", "Abstaining", "Nay", "Yea"];
        let says = game.strings.list("VTSTS");
        let empires = game.state.empires.iter().filter(|e| e.alive);
        empires
            .filter(|e| senate.seat(e.id) >= seat::MEMBER)
            .map(|e| {
                let i = usize::from(my_vote(bill, e.id)) + 1;
                let status = says
                    .and_then(|l| l.get(i))
                    .map(|s| s.trim())
                    .or_else(|| ENGLISH.get(i).copied())
                    .unwrap_or_default();
                let slot = usize::try_from(e.id.0).unwrap_or(usize::MAX);
                let votes = senate.votes.get(slot).copied().unwrap_or(0);
                [e.name.clone(), votes.to_string(), status.to_owned()]
            })
            .collect()
    }

    /// The panel's one button: whether it seconds (or casts the vote
    /// chosen), and whether it is live. An observer's is too, though its
    /// orders do nothing, as the original's (`original-bugs.md`, 120), but not
    /// in 1.3 ([`barred`]).
    fn button(&self, bill: &Bill, me: EmpireId, queued: &[Command], barred: bool) -> (bool, bool) {
        if bill.stage < 2 {
            let done = seconding(bill, queued) || bill.seconder == Some(me);
            (true, bill.proposer != Some(me) && !done && !barred)
        } else {
            let open = my_vote(bill, me) == vote::NONE;
            (false, open && self.choice != vote::NONE && !barred)
        }
    }

    /// The tab's texts, buttons and the panel's place, but for the lists.
    fn view(&self, game: &Game, layout: &Layout, senate: &Senate, me: EmpireId) -> View {
        let mut v = View {
            hide: vec![LAW_ROW.1.into()],
            ..View::default()
        };
        let rect = |name: &str| {
            let is = |n: &&Node| n.kind == Kind::Rect && n.name.text() == name;
            layout.nodes.iter().find(is)
        };
        if self.proposing {
            // Drawn over the chamber, by [`Tab::unrolled`].
            v.hide.push(GROUND.into());
        }
        if senate.election {
            // No new bill meanwhile (`0x43b610`).
            v.buttons.insert(PROPOSE_OPEN.into(), 3);
        }
        if let Some(law) = self.open_law(senate) {
            // From off its parent's left edge it slides in to it.
            if let Some(panel) = rect(LAW_PANEL) {
                let parked = panel.position().unwrap_or_default()[0];
                let own = panel.size().unwrap_or_default()[0];
                let x = (own * (self.way - 1.0)).round();
                v.shift.insert(LAW_PANEL.into(), [x - parked, 0.0]);
            }
            let words = law_words(game, law, me).into_iter();
            v.texts.extend(words.map(|(r, w)| (r.to_owned(), w)));
            let ignored = matches!(law.id, BillId::Law(n) if senate.ignores(me, n));
            v.radio.insert(IGNORE.into(), usize::from(!ignored));
            v.hide.extend([PANEL, LAW_LIST].map(String::from));
            return v;
        }
        v.hide.push(LAW_PANEL.into());
        let Some(bill) = self.open(senate) else {
            v.hide.push(PANEL.into());
            return v;
        };
        // From off its parent's right edge it slides in until the right
        // edges meet (`0x438f20`).
        if let (Some([w, _]), Some(panel)) = (rect(PANELS).and_then(Node::size), rect(PANEL)) {
            let parked = panel.position().unwrap_or_default()[0];
            let own = panel.size().unwrap_or_default()[0];
            let x = (w - own * self.way).round();
            v.shift.insert(PANEL.into(), [x - parked, 0.0]);
        }
        let title = bill_title(game.state, game.strings, bill.id, bill.target);
        v.texts.insert(TITLE.into(), title);
        let mut status = String::new();
        if bill.stage < 2 {
            status = match bill.proposer {
                Some(_) => about(
                    game.state,
                    string(
                        game,
                        "FOBLPRP1",
                        "The %empire% proposed this bill and are awaiting members of the \
                         senate to second the motion.",
                    ),
                    bill.proposer,
                ),
                None => string(
                    game,
                    "FOBLPRP2",
                    "This bill has been proposed and is awaiting members of the senate to \
                     second the motion.",
                )
                .trim()
                .to_owned(),
            };
            v.hide.extend(VOTE_BUTTONS.map(String::from));
            // The help is of the button alone, greyed or not (`0x438f20`).
            v.helps.insert(STATUS.into(), String::new());
            v.helps.insert(CAST.into(), "HTFOOSEC".into());
        } else {
            v.helps.insert(STATUS.into(), "HTFOVOTE".into());
            v.helps.insert(CAST.into(), "HTFOOCAV".into());
            // A vote once cast stays.
            let cast = my_vote(bill, me);
            let chosen = if cast == vote::NONE && !barred(game.state, me) {
                self.choice
            } else {
                v.buttons.insert(VOTE.into(), 3);
                for b in VOTE_BUTTONS {
                    v.colours.insert(b.into(), GREYED);
                }
                cast
            };
            v.radio.insert(VOTE.into(), usize::from(chosen));
        }
        v.texts.insert(STATUS.into(), status);
        for (words, (_, list)) in bill_words(game, bill).into_iter().zip(TEXTS) {
            v.texts.insert(list.into(), words);
            v.hide.push(list.into());
        }
        let (second, live) = self.button(bill, me, game.queued, barred(game.state, me));
        let label = if second {
            string(game, "FOVTE2ND", "SECOND THIS BILL")
        } else {
            string(game, "FOVTECST", "CAST VOTE")
        };
        v.texts.insert(CAST.into(), label.trim().to_owned());
        if !live {
            v.buttons.insert(CAST.into(), 3);
            v.colours.insert(CAST.into(), GREYED);
        }
        v
    }

    /// The tab at `at`, over the picture `chamber`.
    pub fn pieces(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        chamber: String,
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let (Some(layout), Some(me)) = (
            layouts.get(&SENATE_TAB.to_ascii_lowercase()),
            shown_empire(game.state, game.player),
        ) else {
            return out;
        };
        let senate = shown_senate(game.state, me, game.queued);
        let mut view = self.view(game, layout, &senate, me);
        view.pictures.insert(ELECTION_AT.into(), chamber);
        let areas = screen::areas(layout, at, &view);

        let lists = [
            (LAWS, LAW_ROW, self.laws(game, &senate, me)),
            (BILLS, BILL_ROW, self.bills(game, &senate, me)),
        ];
        for (name, row, rows) in &lists {
            let own = template(layouts, row.0, row.1);
            let least = own.and_then(|(_, n)| n.size()).unwrap_or([151.0, 24.0])[1];
            let mut high = |r: &Row| {
                let asked = own.map(|(l, _)| screen::asked_height(l, row.1, &r.words, paint));
                asked.unwrap_or(0.0).max(least)
            };
            bar::keep(name, rows.iter().map(&mut high).collect());
        }
        let votes = self
            .open(&senate)
            .map(|b| self.votes(game, &senate, b))
            .unwrap_or_default();
        bar::keep(VOTES, vec![vote_height(layouts); votes.len()]);
        for (rect, list) in TEXTS {
            let words = view.texts.get(list).map_or("", String::as_str);
            let tall = screen::asked_height(layout, list, words, paint);
            bar::keep(rect, vec![tall]);
        }
        let law = self
            .open_law(&senate)
            .and_then(|_| law_rows(layout, &view, paint));
        bar::keep(LAW_BOX, vec![law.as_ref().map_or(0.0, |(_, tall)| *tall)]);
        for name in self.boxes(&senate) {
            set_bar(layout, &areas, name, self.bar(name), &mut view);
        }

        // The panels, and what they hold, show between the two lists'
        // frames alone: on their way they reach past them.
        let mut held = Vec::new();
        let panels = |n: &&Node| n.kind == Kind::Rect && n.name.text() == PANELS;
        if let (Some(area), Some(node)) = (named(&areas, PANELS), layout.nodes.iter().find(panels))
        {
            held = screen::lay_out_node_at(layout, node, area.at, &view, paint);
            screen::shown(screen::node_areas(layout, node, area.at, &view));
        }
        view.hide.push(PANELS.into());
        out.extend(screen::lay_out(layout, at, &view, paint));
        if let (Some((rows, tall)), Some(area)) = (law, named(&areas, LAW_BOX)) {
            let node = |n: &&Node| n.kind == Kind::Rect && n.name.text() == LAW_LIST;
            if let Some(node) = layout.nodes.iter().find(node) {
                let fit = bar::fit(area, &[tall]);
                let list = [area.at[0], area.at[1] - self.bar(LAW_BOX).above(fit)];
                let drawn = screen::lay_out_node_at(layout, node, list, &rows, paint);
                held.extend(inside(drawn, area));
            }
        }
        if self.open(&senate).is_some() {
            for (rect, list) in TEXTS {
                let Some(area) = named(&areas, rect) else {
                    continue;
                };
                let words = view.texts.get(list).cloned().unwrap_or_default();
                let tall = bar::kept(rect).iter().sum();
                let list = (list, words.as_str(), tall);
                held.extend(lay_out_list(layout, area, list, self.bar(rect), paint));
            }
        }
        if let (Some(area), Some((l, node))) = (
            named(&areas, VOTES),
            template(layouts, VOTE_ROW.0, VOTE_ROW.1),
        ) {
            let heights = bar::kept(VOTES);
            let mut y = area.at[1] - self.bar(VOTES).above(bar::fit(area, &heights));
            for (vote, high) in votes.iter().zip(heights) {
                let mut v = View::default();
                for (rect, words) in ["EmpireR", "NumVoteR", "VteStatR"].iter().zip(vote) {
                    v.texts.insert((*rect).into(), words.clone());
                }
                let drawn = screen::lay_out_node_at(l, node, [area.at[0], y], &v, paint);
                held.extend(inside(drawn, area));
                y += high;
            }
        }
        let [from, to] = FRAMES.map(|f| named(&areas, f));
        let from = from.map_or(f32::MIN, |a| a.at[0] + a.size[0]);
        let to = to.map_or(f32::MAX, |a| a.at[0]);
        let between = [[from, f32::MIN], [to, f32::MAX]];
        out.extend(held.into_iter().filter_map(|p| bar::clip(p, between)));

        for (name, row, rows) in &lists {
            if let (Some(area), Some(own)) = (named(&areas, name), template(layouts, row.0, row.1))
            {
                draw_rows(
                    rows,
                    self.bar(name),
                    (name, area),
                    own,
                    row.2,
                    paint,
                    &mut out,
                );
            }
        }
        out.extend(self.unrolled(game, layouts, at, paint));
        out
    }

    /// PROPOSE NEW BILL, as far up from the tab's foot as it has come. The
    /// ground grows with the heading button riding on it; the panel's own
    /// parts come when it is there, and go down with it as it shuts.
    fn unrolled(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let (Some((tab, ground)), Some(panel)) = (
            template(layouts, SENATE_TAB, GROUND).filter(|_| self.proposing),
            layouts.get(&propose::PANEL.to_ascii_lowercase()),
        ) else {
            return out;
        };
        let place = unrolled_at(tab, ground, panel, self.way);
        let Some(([x, y], [wide, high], origin)) = place else {
            return out;
        };
        let corner = [at[0] + x, at[1] + y];
        let growing = !self.shut && (self.way < 1.0 || self.bare);
        let mut v = View::default();
        v.sizes.insert(GROUND.into(), [wide, high]);
        if !growing {
            v.hide.push(HEADING.into());
        }
        out.extend(screen::lay_out_node_at(tab, ground, corner, &v, paint));
        if !growing {
            let origin = [at[0] + origin[0], at[1] + origin[1]];
            let drawn = self.propose.pieces(game, layouts, origin, paint);
            if self.shut {
                let foot = corner[1] + high;
                let above = [[f32::MIN; 2], [f32::MAX, foot]];
                out.extend(drawn.into_iter().filter_map(|p| bar::clip(p, above)));
            } else {
                out.extend(drawn);
            }
        }
        out
    }

    /// The boxes that scroll on what is open.
    fn boxes(&self, senate: &Senate) -> Vec<&'static str> {
        let mut out = vec![LAWS, BILLS];
        if self.open_law(senate).is_some() {
            out.push(LAW_BOX);
        } else if self.open(senate).is_some() {
            out.extend([VOTES, TEXTS[0].0, TEXTS[1].0]);
        }
        out
    }

    fn bar(&self, name: &str) -> Bar {
        self.bars.get(name).copied().unwrap_or_default()
    }

    /// Takes a click at `q`: `None` when it hit nothing of the tab's own,
    /// else the order it gives, if any.
    pub fn click(
        &mut self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        q: [f32; 2],
    ) -> Option<Option<Command>> {
        let layout = layouts.get(&SENATE_TAB.to_ascii_lowercase())?;
        let me = shown_empire(game.state, game.player)?;
        let senate = shown_senate(game.state, me, game.queued);
        if self.proposing {
            if let Some(done) = self.propose_click(game, layouts, at, q) {
                return Some(done);
            }
        }
        let areas = screen::areas(layout, at, &self.view(game, layout, &senate, me));
        let inside = |name: &str| named(&areas, name).filter(|a| a.contains(q));
        for name in self.boxes(&senate) {
            if let Some(a) = inside(name).filter(|a| on_bar(a, q)) {
                let fit = bar::fit(a, &bar::kept(name));
                let bar = self.bar(name).press(q[1] - a.at[1], fit);
                self.bars.insert(name, bar);
                return Some(None);
            }
        }
        if inside(PROPOSE_OPEN).is_some() {
            // Greyed while an election runs (`0x43b610`).
            if !senate.election {
                screen::hit(&areas, q);
                self.press(Press::Propose);
            }
            return Some(None);
        }
        for name in [LAWS, BILLS] {
            let Some(area) = inside(name) else {
                continue;
            };
            let heights = bar::kept(name);
            let above = self.bar(name).above(bar::fit(area, &heights));
            let row = bar::row_at(&heights, q[1] - area.at[1] + above);
            // The punishments after the laws take no click, nor does
            // anything while an election runs. The picked row stays so.
            let row = row.filter(|_| !senate.election);
            let press = match row {
                Some(n) if name == BILLS && n < senate.bills.len() => Some(Press::Bill(n)),
                Some(n) if name == LAWS && n < senate.laws.len() => Some(Press::Law(n)),
                _ => None,
            };
            let there = match press {
                Some(Press::Law(n)) => self.law == Some(n),
                Some(Press::Bill(n)) => self.bill == Some(n),
                _ => true,
            };
            if let Some(press) = press.filter(|_| !there || self.shut) {
                screen::set_pressed(screen::LIST_PICK);
                self.press(press);
            }
            return Some(None);
        }
        if let Some(law) = self.open_law(&senate) {
            inside(LAW_PANEL)?;
            let name = screen::hit(&areas, q).map(|a| a.name.as_str());
            if name == Some(LAW_CLOSE) {
                self.leave();
                return Some(None);
            }
            // Yes, then No; the order goes at once (`0x4380c0`).
            let on = match name {
                Some("RBtnR001") => Some(true),
                Some("RBtnR002") => Some(false),
                _ => None,
            };
            if let (Some(on), BillId::Law(law)) = (on, law.id) {
                let new = senate.ignores(me, law) != on;
                return Some(new.then_some(Command::IgnoreLaw { law, on }));
            }
            return Some(None);
        }
        let bill = self.open(&senate)?;
        inside(PANEL)?;
        match screen::hit(&areas, q).map(|a| a.name.as_str()) {
            Some(CLOSE) => self.leave(),
            Some(CAST) => {
                let (second, live) = self.button(bill, me, game.queued, barred(game.state, me));
                if !live {
                    return Some(None);
                }
                let (law, id, target) = key(bill);
                let order = if second {
                    Command::SenateSecond { law, id, target }
                } else {
                    Command::SenateVote {
                        law,
                        id,
                        target,
                        vote: self.choice,
                    }
                };
                // Either way the original presses CLOSE next (`0x438cf0`).
                self.leave();
                return Some(Some(order));
            }
            Some(b) => {
                let button = VOTE_BUTTONS.iter().position(|v| *v == b);
                if let Some(v) = button.and_then(|v| u8::try_from(v).ok()) {
                    if my_vote(bill, me) == vote::NONE && !barred(game.state, me) {
                        self.choice = v;
                    }
                }
            }
            None => {}
        }
        Some(None)
    }

    /// Where PROPOSE NEW BILL's own layout is laid out from when it is up.
    fn propose_at<'a>(&self, layouts: &'a Layouts, at: [f32; 2]) -> Option<(&'a Layout, [f32; 2])> {
        let panel = layouts.get(&propose::PANEL.to_ascii_lowercase())?;
        let (tab, ground) = template(layouts, SENATE_TAB, GROUND)?;
        let (_, _, origin) = unrolled_at(tab, ground, panel, 1.0)?;
        Some((panel, [at[0] + origin[0], at[1] + origin[1]]))
    }

    /// A click on PROPOSE NEW BILL: `None` off it. On its way it takes
    /// none (`0x729190`).
    fn propose_click(
        &mut self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        q: [f32; 2],
    ) -> Option<Option<Command>> {
        let (panel, at) = self.propose_at(layouts, at)?;
        if self.moving() {
            let areas = screen::areas(panel, at, &View::default());
            let on = [propose::ROOT, propose::SHUT];
            let on = on.iter().filter_map(|n| named(&areas, n));
            return on.into_iter().any(|a| a.contains(q)).then_some(None);
        }
        match self.propose.click(game, panel, at, q) {
            propose::Press::Off => None,
            propose::Press::Done => Some(None),
            propose::Press::Shut => {
                self.leave();
                Some(None)
            }
            propose::Press::Send(order) => {
                self.leave();
                Some(Some(order))
            }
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
        let (Some(layout), Some(me)) = (
            layouts.get(&SENATE_TAB.to_ascii_lowercase()),
            shown_empire(game.state, game.player),
        ) else {
            return false;
        };
        if self.proposing && !self.moving() {
            if let Some((panel, at)) = self.propose_at(layouts, at) {
                if self.propose.wheel(game, panel, (at, q), by) {
                    return true;
                }
            }
        }
        let senate = shown_senate(game.state, me, game.queued);
        let areas = screen::areas(layout, at, &self.view(game, layout, &senate, me));
        // The panels' boxes are over the lists'.
        for name in self.boxes(&senate).into_iter().rev() {
            if let Some(a) = named(&areas, name).filter(|a| a.contains(q)) {
                let fit = bar::fit(a, &bar::kept(name));
                self.bars.insert(name, self.bar(name).step(by, fit));
                return true;
            }
        }
        false
    }
}

/// Where PROPOSE NEW BILL is, `way` of its way up, in the tab: its
/// ground's corner and size, and where its own layout is laid out from.
/// Its foot stays where the ground's is (`0x728c60`).
#[allow(clippy::type_complexity)]
fn unrolled_at(
    tab: &Layout,
    ground: &Node,
    panel: &Layout,
    way: f32,
) -> Option<([f32; 2], [f32; 2], [f32; 2])> {
    let parent = tab.roots().next()?.position().unwrap_or_default();
    let at = ground.position()?;
    let at = [parent[0] + at[0], parent[1] + at[1]];
    let [wide, low] = ground.size()?;
    let root = panel.roots().next()?;
    let (own, full) = (root.position()?, root.size()?);
    let high = (low + (full[1] - low) * way.clamp(0.0, 1.0)).round();
    let corner = [at[0], at[1] + low - high];
    let origin = [corner[0] - own[0], corner[1] - own[1]];
    Some((corner, [wide, high], origin))
}

/// What of `drawn` shows in the box `area`.
fn inside(drawn: Vec<Placed>, area: &Area) -> impl Iterator<Item = Placed> {
    let end = [area.at[0] + area.size[0], area.at[1] + area.size[1]];
    let within = [area.at, end];
    drawn.into_iter().filter_map(move |p| bar::clip(p, within))
}

/// The text of a scrolling box (its rect, words and height), where its
/// bar has it.
fn lay_out_list(
    layout: &Layout,
    area: &Area,
    (list, words, tall): (&str, &str, f32),
    bar: Bar,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let is = |n: &&Node| n.kind == Kind::Rect && n.name.text() == list;
    let Some(node) = layout.nodes.iter().find(is) else {
        return Vec::new();
    };
    let mut v = View::default();
    v.texts.insert(list.to_owned(), words.to_owned());
    let wide = node.size().unwrap_or_default()[0];
    v.sizes.insert(list.to_owned(), [wide, tall]);
    let at = [area.at[0], area.at[1] - bar.above(bar::fit(area, &[tall]))];
    let drawn = screen::lay_out_node_at(layout, node, at, &v, paint);
    inside(drawn, area).collect()
}

/// Sets the scroll bar of the box `name`, whose rows are kept. With
/// nothing to scroll a bar greys its arrows, or goes altogether where its
/// thumb's flag `0x40` says so (`0x706c10`): then the box, which holds only
/// the bar and the list drawn apart from it, is hidden.
fn set_bar(layout: &Layout, areas: &[Area], name: &str, bar: Bar, view: &mut View) {
    let (Some(area), Some(thumb)) = (named(areas, name), screen::bar_name(layout, name)) else {
        return;
    };
    let fit = bar::fit(area, &bar::kept(name));
    if !fit.fits() {
        view.thumbs.insert(thumb, bar.thumb(fit));
    } else if screen::bar_goes(layout, &thumb) {
        view.hide.push(name.to_owned());
    } else {
        view.still.push(thumb);
    }
}

/// A law's details as a stack: the view that puts each row under the one
/// before, as tall as its words where the original makes it so, and how
/// tall they all are.
fn law_rows(layout: &Layout, view: &View, paint: &mut dyn Painter) -> Option<(View, f32)> {
    let is = |n: &&Node| n.kind == Kind::Rect && n.name.text() == LAW_LIST;
    let list = layout.nodes.iter().find(is)?;
    let mut v = View {
        texts: view.texts.clone(),
        ..View::default()
    };
    let mut down = 0.0;
    for row in layout.children(list) {
        let name = row.name.text();
        let y = row.position().unwrap_or_default()[1];
        let [wide, mut high] = row.size().unwrap_or_default();
        if let Some((_, least)) = LAW_GROWS.iter().find(|(n, _)| *n == name) {
            let words = view.texts.get(&name).map_or("", String::as_str);
            high = screen::asked_height(layout, &name, words, paint).max(*least);
            v.sizes.insert(name.clone(), [wide, high]);
        }
        v.shift.insert(name, [0.0, down - y]);
        down += high;
    }
    Some((v, down))
}

/// How tall a row of the vote table is.
fn vote_height(layouts: &Layouts) -> f32 {
    template(layouts, VOTE_ROW.0, VOTE_ROW.1)
        .and_then(|(_, n)| n.size())
        .map_or(21.0, |s| s[1])
}

fn on_bar(area: &Area, q: [f32; 2]) -> bool {
    q[0] >= area.at[0] + area.size[0] - bar::WIDE
}

/// Draws the rows of the list `name` that show in `area`: the picked one's
/// white bar, the icon halfway down, and the name, which may take more than
/// one line.
fn draw_rows(
    rows: &[Row],
    bar: Bar,
    (box_name, area): (&str, &Area),
    (layout, node): (&Layout, &Node),
    icon: &str,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let name = node.name.text();
    let wide = node.size().unwrap_or([151.0, 24.0])[0];
    let icon_rect = screen::child_named(layout, &name, icon);
    let heights = bar::kept(box_name);
    let mut y = -bar.above(bar::fit(area, &heights));
    for (row, high) in rows.iter().zip(heights) {
        let top = y;
        y += high;
        if y <= 0.0 || top >= area.size[1] {
            continue;
        }
        let mut v = View::default();
        v.texts.insert(name.clone(), row.words.clone());
        v.colours.insert(name.clone(), row.colour);
        v.sizes.insert(name.clone(), [wide, high]);
        v.fades
            .insert(name.clone(), f32::from(u8::from(row.picked)));
        if row.icon.is_empty() {
            v.hide.push(icon.into());
        } else {
            v.pictures.insert(icon.into(), row.icon.into());
        }
        if let Some(n) = icon_rect {
            let (pos, size) = (
                n.position().unwrap_or_default(),
                n.size().unwrap_or_default(),
            );
            let down = ((high - size[1]) / 2.0).floor() - pos[1];
            v.shift.insert(icon.into(), [0.0, down]);
        }
        let at = [area.at[0], area.at[1] + top];
        screen::row_shown(box_name, at, [wide, high], area);
        out.extend(inside(
            screen::lay_out_node_at(layout, node, at, &v, paint),
            area,
        ));
    }
}

#[cfg(test)]
mod tests;
