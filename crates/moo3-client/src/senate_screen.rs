//! The foreign office's ORION SENATE tab: the LAWS and BILLS lists, the
//! CAST YOUR VOTE panel a click on a bill opens over the chamber, and the
//! panel a click on a law does.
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

use std::cell::RefCell;
use std::collections::HashMap;

use moo3_core::EmpireId;
use moo3_data::layout::{Kind, Layout, Node};
use moo3_data::rules::senate::LawRules;
use moo3_data::Strings;
use moo3_sim::senate::{kind, punish, seat, vote, Bill, BillId, Senate, VOTE_TURNS};
use moo3_sim::{Command, GameState};

use crate::diplomacy_screen::{cut, furthest, named, shown};
use crate::image::Placed;
use crate::main_screen::{bill_title, shown_empire, ELECTION_AT, PROPOSE_OPEN, SENATE_TAB};
use crate::screen::{self, colour_15, Area, Painter, TextStyle, View};
use crate::system_screen::GREYED;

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
/// How far a click on its scroll bar moves it: a row.
const LAW_STEP: f32 = 20.0;
/// The panel's parent, which parks it at its own right edge.
const PANELS: &str = "LawPnlsR";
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

/// A scroll bar's width.
const BAR: f32 = 15.0;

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

thread_local! {
    /// How tall the laws' and the bills' rows were last drawn: only the
    /// painter knows how a name wraps, and a click has none.
    static HEIGHTS: RefCell<[Vec<f32>; 2]> = const { RefCell::new([Vec::new(), Vec::new()]) };
    /// How tall a law's details were last drawn, likewise.
    static LAW_TALL: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// What the tab reads.
pub struct Game<'a> {
    pub state: &'a GameState,
    pub strings: &'a Strings,
    pub player: Option<EmpireId>,
    pub queued: &'a [Command],
}

/// What the player has open on the tab.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tab {
    /// The bill picked, by its place in [`shown_senate`]'s bills.
    pub bill: Option<usize>,
    /// The law picked, likewise by its place in the laws in force. Only
    /// one of the two panels is open at a time.
    pub law: Option<usize>,
    /// The vote chosen but not cast yet.
    choice: u8,
    /// The first row shown of the laws, the bills and the vote table, and
    /// the first line of each of the panel's texts.
    first: [usize; 3],
    lines: [usize; 2],
    /// How many steps a law's details are scrolled.
    down: usize,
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

/// A bill's words with the empire it is about in for `%empire%`.
fn about(state: &GameState, words: &str, target: Option<EmpireId>) -> String {
    let name = target
        .and_then(|e| state.empire(e))
        .map_or("UNKNOWN", |e| &e.name);
    words.trim().replace("%empire%", name)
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

/// A string as the original's text boxes show it by its key: a key with
/// no string shows between two `#` (`0x72bba0`).
fn shown_string(game: &Game, key: &str) -> String {
    match game.strings.get(key) {
        Some(s) => s.trim().to_owned(),
        None if key.is_empty() => String::new(),
        None => format!("#{key}#"),
    }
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
        ("LawDescR", of_rule(|r| &r.description)),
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

    /// Whether either panel is open.
    pub fn panel_open(&self) -> bool {
        self.bill.is_some() || self.law.is_some()
    }

    /// Shuts the panel.
    pub fn close(&mut self) {
        self.pick(None);
    }

    /// Opens a bill by its id and the empire it is about, as the SitRep's
    /// link to it does (`0x456e00` leaves it in `0x97f1e8`); nothing for one
    /// no longer before the senate.
    pub fn open_bill(&mut self, senate: &Senate, id: BillId, target: Option<EmpireId>) {
        let mut bills = senate.bills.iter();
        self.pick(bills.position(|b| b.id == id && b.target == target));
    }

    fn pick(&mut self, bill: Option<usize>) {
        self.bill = bill;
        self.law = None;
        self.down = 0;
        self.choice = vote::NONE;
        self.first[2] = 0;
        self.lines = [0; 2];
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
    /// orders do nothing, as the original's (`original-bugs.md`, 120).
    fn button(&self, bill: &Bill, me: EmpireId, queued: &[Command]) -> (bool, bool) {
        if bill.stage < 2 {
            let done = seconding(bill, queued) || bill.seconder == Some(me);
            (true, bill.proposer != Some(me) && !done)
        } else {
            let open = my_vote(bill, me) == vote::NONE;
            (false, open && self.choice != vote::NONE)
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
        if senate.election {
            // No new bill meanwhile (`0x43b610`).
            v.buttons.insert(PROPOSE_OPEN.into(), 3);
            v.colours.insert(PROPOSE_OPEN.into(), GREYED);
        }
        if let Some(law) = self.open_law(senate) {
            // Parked off its parent's left edge, it slides in to it.
            let parked = rect(LAW_PANEL).and_then(Node::position);
            v.shift
                .insert(LAW_PANEL.into(), [-parked.unwrap_or_default()[0], 0.0]);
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
        // The layout parks the panel off its parent's right edge; the
        // original slides it in until the right edges meet (`0x438f20`).
        if let (Some([w, _]), Some(panel)) = (rect(PANELS).and_then(Node::size), rect(PANEL)) {
            let parked = panel.position().unwrap_or_default()[0];
            let own = panel.size().unwrap_or_default()[0];
            v.shift.insert(PANEL.into(), [w - own - parked, 0.0]);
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
        } else {
            // A vote once cast stays.
            let cast = my_vote(bill, me);
            let chosen = if cast == vote::NONE {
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
        for ((words, (_, list)), first) in bill_words(game, bill)
            .into_iter()
            .zip(TEXTS)
            .zip(self.lines)
        {
            v.texts.insert(list.into(), words);
            v.scroll.insert(list.into(), first);
        }
        let (second, live) = self.button(bill, me, game.queued);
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

    /// The tab at `at`, over the chamber's picture. `proposing` leaves out
    /// the PROPOSE NEW BILL button, whose panel is open in its place.
    pub fn pieces(
        &self,
        game: &Game,
        layouts: &Layouts,
        at: [f32; 2],
        (chamber, proposing): (String, bool),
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
        if proposing {
            view.hide.push("NwBilRct".into());
        }
        let areas = screen::areas(layout, at, &view);
        let room = |name: &str| named(&areas, name).map_or(0.0, |a| a.size[1]);

        let lists = [
            (LAWS, LAW_ROW, self.laws(game, &senate, me)),
            (BILLS, BILL_ROW, self.bills(game, &senate, me)),
        ];
        let heights = lists.each_ref().map(|(_, row, rows)| {
            let own = template(layouts, row.0, row.1);
            let least = own.and_then(|(_, n)| n.size()).unwrap_or([151.0, 24.0])[1];
            rows.iter()
                .map(|r| {
                    let words = own.map_or(0.0, |(l, n)| {
                        let hooks = l.hooks(n);
                        let style = hooks.iter().find(|h| h.class.text() == "SRTEXT");
                        let style = style.and_then(|h| TextStyle::of(h));
                        let down = style.map_or(0.0, |s| paint.sink(&s).0.max(0.0));
                        screen::text_height(l, row.1, &r.words, paint) + down
                    });
                    words.ceil().max(least)
                })
                .collect::<Vec<_>>()
        });
        let votes = self
            .open(&senate)
            .map(|b| self.votes(game, &senate, b))
            .unwrap_or_default();
        let vote_row = template(layouts, VOTE_ROW.0, VOTE_ROW.1);
        let vote_heights = vec![vote_height(layouts); votes.len()];

        // The scroll bars.
        let bars = [
            (LAWS, &heights[0], self.first[0]),
            (BILLS, &heights[1], self.first[1]),
            (VOTES, &vote_heights, self.first[2]),
        ];
        for (rect, heights, first) in bars {
            let Some(bar) = screen::bar_name(layout, rect) else {
                continue;
            };
            let (room, all) = (room(rect), heights.iter().sum::<f32>());
            if all <= room {
                view.still.push(bar);
                continue;
            }
            let first = first.min(furthest(heights, room));
            let above: f32 = heights[..first].iter().sum();
            view.thumbs.insert(bar, [above / all, room / all]);
        }
        for (rect, list) in TEXTS {
            let words = view.texts.get(list).cloned().unwrap_or_default();
            if screen::text_height(layout, list, &words, paint) <= room(rect) {
                view.still.extend(screen::bar_name(layout, rect));
            }
        }

        let law = self.open_law(&senate).and_then(|_| {
            let (rows, tall) = law_rows(layout, &view, paint)?;
            LAW_TALL.with(|t| t.set(tall));
            let room = room(LAW_BOX);
            let first = self.law_first(room) as f32 * LAW_STEP;
            let above = first.min((tall - room).max(0.0));
            if let Some(bar) = screen::bar_name(layout, LAW_BOX) {
                if tall <= room {
                    view.still.push(bar);
                } else {
                    view.thumbs.insert(bar, [above / tall, room / tall]);
                }
            }
            Some((rows, above))
        });

        out.extend(screen::lay_out(layout, at, &view, paint));
        if let (Some((rows, above)), Some(area)) = (law, named(&areas, LAW_BOX)) {
            let list = [area.at[0], area.at[1] - above];
            let node = |n: &&Node| n.kind == Kind::Rect && n.name.text() == LAW_LIST;
            if let Some(node) = layout.nodes.iter().find(node) {
                let drawn = screen::lay_out_node_at(layout, node, list, &rows, paint);
                let (top, bottom) = (area.at[1], area.at[1] + area.size[1]);
                out.extend(
                    drawn
                        .into_iter()
                        .filter_map(|p| cut(p, bottom))
                        .filter_map(|p| cut_top(p, top)),
                );
            }
        }
        for (((rect, row, rows), heights), first) in lists.iter().zip(&heights).zip(self.first) {
            if let (Some(area), Some(own)) = (named(&areas, rect), template(layouts, row.0, row.1))
            {
                draw_rows(rows, heights, first, area, own, row.2, paint, &mut out);
            }
        }
        if let (Some(area), Some((l, node))) = (named(&areas, VOTES), vote_row) {
            let first = self.first[2].min(furthest(&vote_heights, area.size[1]));
            let mut rows = Vec::new();
            for (i, y) in shown(&vote_heights, first, area.size[1]) {
                let mut v = View::default();
                for (rect, words) in ["EmpireR", "NumVoteR", "VteStatR"].iter().zip(&votes[i]) {
                    v.texts.insert((*rect).into(), words.clone());
                }
                let at = [area.at[0], area.at[1] + y];
                rows.extend(screen::lay_out_node_at(l, node, at, &v, paint));
            }
            let bottom = area.at[1] + area.size[1];
            out.extend(rows.into_iter().filter_map(|p| cut(p, bottom)));
        }
        HEIGHTS.with(|h| *h.borrow_mut() = heights);
        out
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
        let areas = screen::areas(layout, at, &self.view(game, layout, &senate, me));
        let inside = |name: &str| named(&areas, name).filter(|a| a.contains(q));
        for (i, name) in [LAWS, BILLS].into_iter().enumerate() {
            let Some(area) = inside(name) else {
                continue;
            };
            let heights = HEIGHTS.with(|h| h.borrow()[i].clone());
            let first = self.first[i].min(furthest(&heights, area.size[1]));
            if on_bar(area, q) {
                self.first[i] = bar_click(&heights, first, area, q);
                return Some(None);
            }
            let y = q[1] - area.at[1];
            let row = shown(&heights, first, area.size[1])
                .into_iter()
                .find(|(n, top)| y >= *top && y < top + heights[*n]);
            // The punishments after the laws take no click, nor does
            // anything while an election runs.
            if let Some((n, _)) = row.filter(|_| !senate.election) {
                if name == BILLS && n < senate.bills.len() {
                    screen::set_pressed(screen::LIST_PICK);
                    self.pick(Some(n));
                } else if name == LAWS && n < senate.laws.len() {
                    screen::set_pressed(screen::LIST_PICK);
                    self.pick(None);
                    self.law = Some(n);
                }
            }
            return Some(None);
        }
        if let Some(law) = self.open_law(&senate) {
            inside(LAW_PANEL)?;
            let name = screen::hit(&areas, q).map(|a| a.name.as_str());
            if name == Some(LAW_CLOSE) {
                self.close();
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
            if let Some(a) = inside(LAW_BOX).filter(|a| on_bar(a, q)) {
                self.down = bar_click(&law_steps(), self.law_first(a.size[1]), a, q);
            }
            return Some(None);
        }
        let bill = self.open(&senate)?;
        inside(PANEL)?;
        match screen::hit(&areas, q).map(|a| a.name.as_str()) {
            Some(CLOSE) => {
                self.close();
                return Some(None);
            }
            Some(CAST) => {
                let (second, live) = self.button(bill, me, game.queued);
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
                self.close();
                return Some(Some(order));
            }
            Some(b) => {
                let button = VOTE_BUTTONS.iter().position(|v| *v == b);
                if let Some(v) = button.and_then(|v| u8::try_from(v).ok()) {
                    if my_vote(bill, me) == vote::NONE {
                        self.choice = v;
                    }
                    return Some(None);
                }
            }
            None => {}
        }
        if let Some(area) = inside(VOTES).filter(|a| on_bar(a, q)) {
            let n = self.votes(game, &senate, bill).len();
            let heights = vec![vote_height(layouts); n];
            self.first[2] = bar_click(&heights, self.first[2], area, q);
        }
        for (i, (rect, list)) in TEXTS.into_iter().enumerate() {
            if let Some(a) = inside(rect).filter(|a| on_bar(a, q)) {
                let by = screen::scroll_by(q[1] - a.at[1], a.size[1], list, self.lines[i]);
                self.lines[i] = screen::scroll_step(list, self.lines[i], by);
            }
        }
        Some(None)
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
        let senate = shown_senate(game.state, me, game.queued);
        let areas = screen::areas(layout, at, &self.view(game, layout, &senate, me));
        let over = |name: &str| named(&areas, name).filter(|a| a.contains(q));
        if let Some(area) = over(LAW_BOX).filter(|_| self.open_law(&senate).is_some()) {
            let last = furthest(&law_steps(), area.size[1]);
            let first = self.law_first(area.size[1]);
            self.down = first.saturating_add_signed(by).min(last);
            return true;
        }
        for (i, (rect, list)) in TEXTS.into_iter().enumerate() {
            if over(rect).is_some() {
                self.lines[i] = screen::scroll_step(list, self.lines[i], by);
                return true;
            }
        }
        for (i, name) in [LAWS, BILLS, VOTES].into_iter().enumerate() {
            let Some(area) = over(name) else {
                continue;
            };
            let heights = match self.open(&senate).filter(|_| name == VOTES) {
                Some(b) => vec![vote_height(layouts); self.votes(game, &senate, b).len()],
                None => HEIGHTS.with(|h| h.borrow().get(i).cloned().unwrap_or_default()),
            };
            let last = furthest(&heights, area.size[1]);
            self.first[i] = self.first[i].min(last).saturating_add_signed(by).min(last);
            return true;
        }
        false
    }
}

impl Tab {
    /// The step a law's details start at in a box `room` high.
    fn law_first(&self, room: f32) -> usize {
        self.down.min(furthest(&law_steps(), room))
    }
}

/// A law's details as the steps they scroll by.
fn law_steps() -> Vec<f32> {
    let tall = LAW_TALL.with(std::cell::Cell::get);
    vec![LAW_STEP; (tall / LAW_STEP).ceil() as usize]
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
            let own = if words.is_empty() {
                0.0
            } else {
                screen::text_height(layout, &name, words, paint).ceil()
            };
            high = own.max(*least);
            v.sizes.insert(name.clone(), [wide, high]);
        }
        v.shift.insert(name, [0.0, down - y]);
        down += high;
    }
    Some((v, down))
}

/// Cuts what of a picture is above `top`; `None` when nothing is left.
fn cut_top(mut p: Placed, top: f32) -> Option<Placed> {
    let over = top - p.at[1];
    if over <= 0.0 {
        return Some(p);
    }
    let gone = (p.image.height as f32 * over / p.size[1]).ceil() as u32;
    if over >= p.size[1] || gone >= p.image.height {
        return None;
    }
    let rows = p.image.height - gone;
    p.size[1] *= rows as f32 / p.image.height as f32;
    p.at[1] = top;
    p.image = p.image.crop(0, gone, p.image.width, rows);
    Some(p)
}

/// How tall a row of the vote table is.
fn vote_height(layouts: &Layouts) -> f32 {
    template(layouts, VOTE_ROW.0, VOTE_ROW.1)
        .and_then(|(_, n)| n.size())
        .map_or(21.0, |s| s[1])
}

fn on_bar(area: &Area, q: [f32; 2]) -> bool {
    q[0] >= area.at[0] + area.size[0] - BAR
}

/// The first row shown after a click on a list's scroll bar.
fn bar_click(heights: &[f32], first: usize, area: &Area, q: [f32; 2]) -> usize {
    let last = furthest(heights, area.size[1]);
    let first = first.min(last);
    let whole = heights.len() - last;
    let y = q[1] - area.at[1];
    let by = screen::bar_step(y, area.size[1], first, heights.len(), whole);
    first.saturating_add_signed(by).min(last)
}

/// Draws the rows of a list that show in `area`: the picked one's white
/// bar, the icon halfway down, and the name, which may take two lines.
#[allow(clippy::too_many_arguments)]
fn draw_rows(
    rows: &[Row],
    heights: &[f32],
    first: usize,
    area: &Area,
    (layout, node): (&Layout, &Node),
    icon: &str,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let name = node.name.text();
    let wide = node.size().unwrap_or([151.0, 24.0])[0];
    let icon_rect = screen::child_named(layout, &name, icon);
    let mut drawn = Vec::new();
    let first = first.min(furthest(heights, area.size[1]));
    for (i, y) in shown(heights, first, area.size[1]) {
        let (row, high) = (&rows[i], heights[i]);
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
        let at = [area.at[0], area.at[1] + y];
        drawn.extend(screen::lay_out_node_at(layout, node, at, &v, paint));
    }
    let bottom = area.at[1] + area.size[1];
    out.extend(drawn.into_iter().filter_map(|p| cut(p, bottom)));
}

#[cfg(test)]
mod tests;
