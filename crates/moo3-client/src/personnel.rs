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
use moo3_data::layout::{Layout, Tag, Value};
use moo3_sim::spies::{order, status, Spy};
use moo3_sim::{Command, GameState};

use crate::main_screen::{shown_empire, ScreenContent, Table};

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
/// The leaders tab's list of the High Council.
pub const COUNCIL: &str = "leaInfSR";

/// What the screen has picked; it lasts while the game runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picks {
    /// The ESPIONAGE tab is open (else LEADERS).
    pub espionage: bool,
    /// LIST OF SPIES is open (else AGENTS IN THE FIELD).
    pub spy_list: bool,
    /// AGENT INSERTION is open over the spy list.
    pub inserting: bool,
    /// The circle to recruit, 1 to 6 (0 reads as 1).
    pub circle: u8,
    /// The picked row of the training line, of the leaders, of the
    /// agents in the field, of the spies and of the insertion list.
    pub training: Option<usize>,
    pub leader: usize,
    /// The first line shown of what the picked leader does.
    pub leader_scroll: usize,
    pub field: Option<EmpireId>,
    pub spy: Option<u16>,
    pub insert_to: Option<EmpireId>,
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

    pub fn circle(&self) -> u8 {
        self.circle.clamp(1, LAST_CIRCLE)
    }
}

/// The circles a person can recruit: Military to Scientific (circle 0,
/// none, is "NOT an option").
pub const LAST_CIRCLE: u8 = 6;

/// The next circle in the box, round, backwards with `back`.
pub fn next_circle(now: u8, back: bool) -> u8 {
    let now = now.clamp(1, LAST_CIRCLE);
    match (now, back) {
        (LAST_CIRCLE, false) => 1,
        (1, true) => LAST_CIRCLE,
        (c, false) => c + 1,
        (c, true) => c - 1,
    }
}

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
pub fn operative_name(state: &GameState, strings: Option<&moo3_data::Strings>, n: i64) -> String {
    let ids = state.races.as_ref().map(|r| &r.spies.name_ids);
    usize::try_from(n)
        .ok()
        .and_then(|i| ids?.get(i))
        .and_then(|id| strings?.get(id.trim()))
        .map_or_else(|| format!("Operative {}", n + 1), |s| s.trim().to_owned())
}

fn empire_name(state: &GameState, id: EmpireId) -> String {
    state
        .empire(id)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("Empire {}", id.0))
}

/// The other living empires, in empire order.
fn others(state: &GameState, me: EmpireId) -> Vec<EmpireId> {
    state
        .empires
        .iter()
        .filter(|e| e.alive && e.id != me && e.id != moo3_sim::empire::NEW_ORIONS)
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

/// Spies abroad: inserted, in the field or in prison.
fn abroad(spy: &Spy) -> bool {
    spy.status != status::BENCH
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

/// The LEADERS tab: how many the High Council holds, and what the picked
/// leader does. The council holds the leaders an empire hires; its ruler
/// and deputy are not among them. The rest of the tab is written into its
/// layout by [`leader_details`].
pub fn leaders_content(
    state: &GameState,
    player: Option<EmpireId>,
    picks: &Picks,
    strings: Option<&moo3_data::Strings>,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    if shown_empire(state, player)
        .and_then(|id| state.empire(id))
        .is_none()
    {
        return c;
    }
    let council = council(state, player);
    let v = &mut c.view;
    let header = if council.is_empty() {
        word(strings, "LDRSPHCO")
    } else {
        word(strings, "LDRSCOUN").replace("%value%", &council.len().to_string())
    };
    v.texts.insert("_leftbox//@15,13".into(), header);
    if council.is_empty() {
        // DISMISS SELECTED LEADER is greyed (`0x4470f0`).
        v.buttons.insert("EUINRect@69,2".into(), 3);
    }
    let words = council.get(picks.leader).map(|(l, r)| {
        // The description names the leader (`0x738360`).
        word(strings, r.description.trim()).replace("%Value1%", l.name.trim())
    });
    v.texts
        .insert(LEADER_WORDS.into(), words.unwrap_or_default());
    v.scroll.insert(LEADER_WORDS.into(), picks.leader_scroll);
    c
}

/// What a leader does, a scrolling text, and its box in [`LEADER_BOX`].
pub const LEADER_WORDS: &str = "SR000000";
pub const LEADER_BOX: &str = "leaRSLeI";
pub const WORDS_BOX: ([f32; 2], [f32; 2]) = ([12.0, 252.0], [317.0, 83.0]);

/// The layout of one leader in the council's list.
pub const RECORD: &str = "Leader_Record";
/// One leader's box, and how far apart the list sets them, two to a row
/// (`leaInfSR`'s `AUTOSTCK`: across first, 13 and 9 between, `0x711f30`).
const RECORD_SIZE: [f32; 2] = [165.0, 154.0];
const RECORD_STEP: [f32; 2] = [165.0 + 13.0, 154.0 + 9.0];

/// Where the council's leader `i` goes in its list.
pub fn record_at(i: usize) -> [f32; 2] {
    [
        (i % 2) as f32 * RECORD_STEP[0],
        (i / 2) as f32 * RECORD_STEP[1],
    ]
}

/// The leader of a council of `count` at `q` in its list.
pub fn record_under(q: [f32; 2], count: usize) -> Option<usize> {
    (0..count).find(|&i| {
        let at = record_at(i);
        (0..2).all(|k| (at[k]..at[k] + RECORD_SIZE[k]).contains(&q[k]))
    })
}

/// The leaders of the player's High Council (`0x443b40`: the four
/// entourage places, in order), each with its row of the leader table.
pub fn council(
    state: &GameState,
    player: Option<EmpireId>,
) -> Vec<(
    &moo3_sim::leaders::Entourage,
    &moo3_sim::leaders::EntourageRule,
)> {
    let empire = shown_empire(state, player).and_then(|id| state.empire(id));
    let (Some(e), Some(rules)) = (empire, state.races.as_deref()) else {
        return Vec::new();
    };
    let row = |l: &moo3_sim::leaders::Entourage| rules.leaders.entourage.get(usize::from(l.leader));
    let there = e.entourage.iter().flatten();
    there.filter_map(|l| Some((l, row(l)?))).collect()
}

/// A layout with what the game writes into its hooks, by the hooks' names,
/// as the original finds them: a picture's or a tile's file, or a text's
/// words. An empty file shows nothing.
fn filled(layout: &Layout, set: &[(String, String)]) -> Layout {
    let mut out = layout.clone();
    for n in &mut out.nodes {
        let name = n.name.text();
        let Some((_, to)) = set.iter().find(|(hook, _)| *hook == name) else {
            continue;
        };
        for v in &mut n.values {
            match v {
                Value::Str(s) => s.clone_from(to),
                Value::WStr(s) => s.clone_from(to),
                // The words' string id, else they would be looked up.
                Value::Tag(t) => *t = Tag::default(),
                _ => {}
            }
        }
    }
    out
}

/// One leader of the council's list (`0x444290`): the small portrait and
/// icons and the name, the picked one's box lighter (`0x444130`).
pub fn leader_record(
    layout: &Layout,
    leader: &moo3_sim::leaders::Entourage,
    rule: &moo3_sim::leaders::EntourageRule,
    picked: bool,
) -> Layout {
    let tile = if picked {
        "c4iii_wb_1pb"
    } else {
        "c4vii_wb_1pb"
    };
    let mut set = vec![
        ("leaRecIB".to_owned(), tile.to_owned()),
        ("leaRePic".to_owned(), sized(&rule.picture, "SML")),
        ("leaReNam".to_owned(), leader.name.trim().to_owned()),
    ];
    for (i, (icon, _)) in rule.icons.iter().enumerate() {
        set.push((format!("leaReIc{i}"), sized(icon, "sm")));
    }
    filled(layout, &set)
}

/// SELECTED LEADER INFO (`0x4444f0`) written into the screen: the large
/// portrait, the name, and each bonus's icon and words. A bonus the leader
/// does not have has no box, and with nobody picked all are blank.
pub fn leader_details(
    screen: &Layout,
    state: &GameState,
    player: Option<EmpireId>,
    picks: &Picks,
    strings: Option<&moo3_data::Strings>,
) -> Layout {
    let council = council(state, player);
    let picked = council.get(picks.leader);
    let of = |f: &dyn Fn(&moo3_sim::leaders::EntourageRule) -> String| {
        picked.map(|(_, r)| f(r)).unwrap_or_default()
    };
    let name = picked.map(|(l, _)| l.name.trim().to_owned());
    let mut set = vec![
        ("leaInfPi".to_owned(), of(&|r| sized(&r.picture, "LRG"))),
        ("leaInfNa".to_owned(), name.unwrap_or_default()),
    ];
    for i in 0..3 {
        // No words: "0" or nothing in the sheet.
        let key = of(&|r| r.icons[i].1.trim().to_owned());
        let has = !key.is_empty() && key != "0";
        let words = if has {
            word(strings, &key)
        } else {
            String::new()
        };
        let tile = if has { "c4black_wb_2pb" } else { "" };
        set.push((format!("leaInfD{i}"), words));
        set.push((format!("leaInfB{i}"), tile.to_owned()));
        set.push((format!("leaInfI{i}"), of(&|r| sized(&r.icons[i].0, "lg"))));
    }
    filled(screen, &set)
}

/// A picture's file: its name in the sheet and its size, or none.
fn sized(name: &str, size: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        String::new()
    } else {
        format!("{name}{size}")
    }
}

/// The training line: the office's recruits, then those queued this turn
/// (not in the line until the turn ends), less those taken out.
fn training_rows(
    state: &GameState,
    me: EmpireId,
    queued: &[Command],
    strings: Option<&moo3_data::Strings>,
) -> Vec<(Option<u8>, Vec<String>)> {
    let mut rows = Vec::new();
    let cancelled: Vec<u8> = queued
        .iter()
        .filter_map(|c| match c {
            Command::CancelRecruit { index } => Some(*index),
            _ => None,
        })
        .collect();
    let spy_cost = state.races.as_deref().map(|r| r.spies.clone());
    if let Some(o) = state.spies.office(me) {
        for (i, r) in o.queue.iter().enumerate() {
            let (Some(r), Ok(index)) = (r, u8::try_from(i)) else {
                continue;
            };
            if cancelled.contains(&index) {
                continue;
            }
            rows.push((
                Some(index),
                vec![
                    circle_name(strings, r.circle),
                    r.cost.to_string(),
                    r.left.to_string(),
                ],
            ));
        }
    }
    for c in queued {
        if let Command::RecruitSpy { circle } = c {
            let cost = state.spy_recruit_cost(me, *circle).unwrap_or(0);
            let time = spy_cost
                .as_ref()
                .map(|s| s.training(usize::from(*circle)).0)
                .unwrap_or(0);
            rows.push((
                None,
                vec![
                    format!("{} (new)", circle_name(strings, *circle)),
                    cost.to_string(),
                    time.to_string(),
                ],
            ));
        }
    }
    rows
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
pub fn espionage_content(
    state: &GameState,
    player: Option<EmpireId>,
    picks: &Picks,
    queued: &[Command],
    strings: Option<&moo3_data::Strings>,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let Some(me) = shown_empire(state, player) else {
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
    if picks.spy_list {
        v.hide.push(AGENTS_PANEL.into());
    }
    let mut line = Table::new(TRAINING, &[0, 500, 760], &[]);
    for (i, (_, row)) in training_rows(state, me, queued, strings)
        .into_iter()
        .enumerate()
    {
        let mut row = row;
        if picks.training == Some(i) {
            row[0] = format!("> {}", row[0]);
        }
        line.rows.push(row);
    }
    c.tables.push(line);
    if !picks.spy_list {
        let spies = own_spies(state, me);
        // The count sits at the list's right, under its heading's end.
        let mut agents = Table::new(AGENTS, &[0, 930], &[]);
        for (them, n) in fields(state, me) {
            let mark = if picks.field == Some(them) { "> " } else { "" };
            agents.rows.push(vec![
                format!("{mark}{}", empire_name(state, them)),
                n.to_string(),
            ]);
        }
        c.tables.push(agents);
        // RECALL AGENTS is greyed until a picked empire holds agents.
        let any = picks.field.is_some_and(|them| {
            spies
                .iter()
                .any(|(_, s)| abroad(s) && s.target == Some(them))
        });
        if !any {
            c.view.buttons.insert(RECALL.into(), 3);
        }
    }
    c
}

/// The training line's row `row`: the office index of a recruit already
/// in the line (`None` for one queued this turn).
pub fn training_index(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    row: usize,
) -> Option<Option<u8>> {
    let me = shown_empire(state, player)?;
    training_rows(state, me, queued, None)
        .get(row)
        .map(|(i, _)| *i)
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
    own_spies(state, me).get(row).map(|(slot, _)| *slot)
}

/// The slot of the player's spy called by row `name` of `OperativeNames`,
/// as a SitRep link to one gives it (`0x5876b0`).
pub fn spy_named(state: &GameState, player: Option<EmpireId>, name: i64) -> Option<u16> {
    let me = shown_empire(state, player)?;
    let mut spies = own_spies(state, me).into_iter();
    spies.find(|(_, s)| s.name == name).map(|(slot, _)| slot)
}

/// The spy LIST OF SPIES has picked: the one clicked, else the first (the
/// list opens with its first line picked, `0x445b70`).
pub fn picked_spy(state: &GameState, player: Option<EmpireId>, picks: &Picks) -> Option<u16> {
    let me = shown_empire(state, player)?;
    let spies = own_spies(state, me);
    let slot = |i: &(u16, &Spy)| i.0;
    let clicked = spies.iter().map(slot).find(|s| picks.spy == Some(*s));
    clicked.or_else(|| spies.first().map(slot))
}

/// RECALL AGENTS: every spy of the player's abroad in `them` is told to
/// come home.
pub fn recall_orders(state: &GameState, player: Option<EmpireId>, them: EmpireId) -> Vec<Command> {
    let Some(me) = shown_empire(state, player) else {
        return Vec::new();
    };
    own_spies(state, me)
        .into_iter()
        .filter(|(_, s)| abroad(s) && s.target == Some(them))
        .map(|(spy, _)| Command::ExtractSpy { spy })
        .collect()
}

/// LIST OF SPIES and the picked agent's details.
pub fn spy_list_content(
    state: &GameState,
    player: Option<EmpireId>,
    picks: &Picks,
    queued: &[Command],
    strings: Option<&moo3_data::Strings>,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let Some(me) = shown_empire(state, player) else {
        return c;
    };
    let spies = own_spies(state, me);
    let picked = picked_spy(state, player, picks);
    let mut list = Table::new(SPIES, &[0, 300, 600], &[]);
    for (slot, s) in &spies {
        let mark = if picked == Some(*slot) { "> " } else { "" };
        list.rows.push(vec![
            format!("{mark}{}", operative_name(state, strings, s.name)),
            circle_name(strings, s.circle),
            activity(state, s, strings),
        ]);
    }
    c.tables.push(list);
    let v = &mut c.view;
    let picked = picked.and_then(|p| spies.iter().find(|(slot, _)| *slot == p));
    let fields = [
        "espRRCod", "espRRCir", "espRRAct", "espRROrd", "espRRClo", "espRRLuc", "espRRDag",
        "espRRLoy",
    ];
    let Some((slot, s)) = picked else {
        for f in fields {
            v.texts.insert(f.into(), String::new());
        }
        v.checks.insert(RETIRE.into(), false);
        return c;
    };
    if let Some(picture) = agent_picture(state, me) {
        v.pictures.insert(AGENT_PICTURE.into(), picture);
    }
    let (ord, target) = spy_order(s, *slot, queued);
    let orders = match ord {
        order::INSERT => word(strings, "LDRSEOIN").replace(
            "%value%",
            &target.map(|t| empire_name(state, t)).unwrap_or_default(),
        ),
        order::EXTRACT => word(strings, "LDRSEORC"),
        order::RETIRE => word(strings, "LDRSEORT"),
        _ => word(strings, "LDRSEONC"),
    };
    for (f, text) in fields.into_iter().zip([
        operative_name(state, strings, s.name),
        circle_name(strings, s.circle),
        activity(state, s, strings),
        orders,
        s.cloak.to_string(),
        s.luck.to_string(),
        s.dagger.to_string(),
        s.loyalty.to_string(),
    ]) {
        v.texts.insert(f.into(), text);
    }
    v.checks.insert(RETIRE.into(), ord == order::RETIRE);
    c
}

/// AGENT INSERTION: the empires a spy can go into, with the player's
/// agents in each.
pub fn insertion_content(
    state: &GameState,
    player: Option<EmpireId>,
    picks: &Picks,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let Some(me) = shown_empire(state, player) else {
        return c;
    };
    let spies = own_spies(state, me);
    let mut list = Table::new(INSERT_LIST, &[0, 300], &[]);
    for them in others(state, me) {
        let n = agents_in(&spies, them);
        let mark = if picks.insert_to == Some(them) {
            "> "
        } else {
            ""
        };
        list.rows.push(vec![
            format!("{mark}{}", empire_name(state, them)),
            n.to_string(),
        ]);
    }
    c.tables.push(list);
    c
}

/// INSERT AGENT: the picked spy, at home, goes into the picked empire.
pub fn insert_order(state: &GameState, player: Option<EmpireId>, picks: &Picks) -> Option<Command> {
    Some(Command::InsertSpy {
        spy: picked_spy(state, player, picks)?,
        target: picks.insert_to?,
    })
}

/// The retire box: retires the picked spy. The sim has no order to take
/// a standing order back, so a ticked box stays ticked.
pub fn retire_order(
    state: &GameState,
    player: Option<EmpireId>,
    picks: &Picks,
    queued: &[Command],
) -> Option<Command> {
    let me = shown_empire(state, player)?;
    let slot = picked_spy(state, player, picks)?;
    let spies = own_spies(state, me);
    let (_, s) = spies.iter().find(|(i, _)| *i == slot)?;
    let (ord, _) = spy_order(s, slot, queued);
    (ord != order::RETIRE).then_some(Command::RetireSpy { spy: slot })
}

#[cfg(test)]
mod tests {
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
    fn meet(state: &mut GameState, a: EmpireId, b: EmpireId) {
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

    #[test]
    fn the_circle_box_goes_round_the_six_circles() {
        assert_eq!(next_circle(6, false), 1);
        assert_eq!(next_circle(1, true), 6);
        assert_eq!(next_circle(0, false), 2);
        assert_eq!(Picks::default().circle(), 1);
    }

    #[test]
    fn a_recruit_queued_this_turn_joins_the_line_but_cannot_be_deleted() {
        let state = game();
        let me = state.empires[1].id;
        let queued = [Command::RecruitSpy { circle: 3 }];
        let c = espionage_content(&state, Some(me), &Picks::default(), &queued, None);
        let line = c.tables.iter().find(|t| t.rect == TRAINING).unwrap();
        assert_eq!(line.rows.len(), 1);
        assert!(line.rows[0][0].ends_with("(new)"));
        assert_eq!(training_index(&state, Some(me), &queued, 0), Some(None));
        assert_eq!(training_index(&state, Some(me), &queued, 1), None);
        // The agents list names no empire without an agent in it.
        let agents = c.tables.iter().find(|t| t.rect == AGENTS).unwrap();
        assert!(agents.rows.is_empty());
        // With no agents abroad, RECALL AGENTS is greyed.
        assert_eq!(c.view.buttons.get(RECALL), Some(&3));
    }

    #[test]
    fn spies_are_listed_inserted_recalled_and_retired() {
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        with_spies(&mut state, me, them);
        // Spies go only into empires the player has met.
        meet(&mut state, me, them);
        let mut picks = Picks {
            spy_list: true,
            ..Picks::default()
        };
        let list = spy_list_content(&state, Some(me), &picks, &[], None);
        assert_eq!(list.tables[0].rows.len(), 2);
        // Rows skip the empty slot: the second row is slot 2.
        assert_eq!(spy_row(&state, Some(me), 1), Some(2));
        assert_eq!(
            recall_orders(&state, Some(me), them),
            [Command::ExtractSpy { spy: 2 }]
        );
        picks.spy = Some(0);
        picks.insert_to = empire_row(&state, Some(me), 0);
        assert_eq!(picks.insert_to, Some(them));
        assert_eq!(
            insert_order(&state, Some(me), &picks),
            Some(Command::InsertSpy {
                spy: 0,
                target: them
            })
        );
        let retire = retire_order(&state, Some(me), &picks, &[]);
        assert_eq!(retire, Some(Command::RetireSpy { spy: 0 }));
        // Once told to retire the box is ticked and says so.
        let queued = [retire.unwrap()];
        assert_eq!(retire_order(&state, Some(me), &picks, &queued), None);
        let shown = spy_list_content(&state, Some(me), &picks, &queued, None);
        assert_eq!(shown.view.checks.get(RETIRE), Some(&true));
        assert_eq!(shown.view.texts["espRROrd"], "LDRSEORT");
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
        let rows = |state: &GameState| {
            let c = espionage_content(state, Some(me), &Picks::default(), &[], None);
            c.tables
                .iter()
                .find(|t| t.rect == AGENTS)
                .unwrap()
                .rows
                .clone()
        };
        let name = state.empires[2].name.clone();
        assert_eq!(rows(&state), [[name, "1".to_owned()]]);
        assert_eq!(field_row(&state, Some(me), 0), Some(them));
        assert_eq!(field_row(&state, Some(me), 1), None);
        // AGENT INSERTION lists every empire met, with its count.
        let c = insertion_content(&state, Some(me), &Picks::default());
        let counts: Vec<_> = c.tables[0].rows.iter().map(|r| r[1].as_str()).collect();
        assert_eq!(counts, ["0", "1"]);
        // An agent in prison is not in the field.
        let office = state.spies.office_mut(me);
        office.spies[2].as_mut().unwrap().status = status::PRISON;
        assert!(rows(&state).is_empty());
    }

    #[test]
    fn the_spy_list_opens_on_its_first_spy() {
        let mut state = game();
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        let picks = Picks {
            spy_list: true,
            ..Picks::default()
        };
        assert_eq!(picked_spy(&state, Some(me), &picks), None);
        with_spies(&mut state, me, them);
        let c = spy_list_content(&state, Some(me), &picks, &[], None);
        assert!(c.tables[0].rows[0][0].starts_with("> "));
        assert!(!c.tables[0].rows[1][0].starts_with("> "));
        assert!(!c.view.texts["espRRCod"].is_empty());
        // A pick stays until its spy is gone.
        let clicked = Picks {
            spy: Some(2),
            ..picks.clone()
        };
        assert_eq!(picked_spy(&state, Some(me), &clicked), Some(2));
        state.spies.office_mut(me).spies[2] = None;
        assert_eq!(picked_spy(&state, Some(me), &clicked), Some(0));
    }

    /// The council lists who an empire hired, two to a row, and the picked
    /// one's details; with nobody hired it says so and shows no boxes.
    #[test]
    fn the_leaders_tab_shows_the_council() {
        use moo3_sim::leaders::Entourage;
        let mut state = game();
        let me = state.empires[1].id;
        state.empires[1].entourage = Default::default();
        let mut picks = Picks::default();
        let header = |state: &GameState, picks: &Picks| {
            let c = leaders_content(state, Some(me), picks, None);
            c.view.texts["_leftbox//@15,13"].clone()
        };
        assert_eq!(header(&state, &picks), "LDRSPHCO");
        assert!(council(&state, Some(me)).is_empty());
        assert_eq!(record_under([170.0, 10.0], 2), None);
        assert_eq!(record_under([180.0, 10.0], 2), Some(1));
        assert_eq!(record_under([180.0, 10.0], 1), None);
        assert_eq!(record_under([10.0, 170.0], 4), Some(2));
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let rule = moo3_sim::leaders::EntourageRule {
            name: "Evon 4".into(),
            description: "LEADDE43".into(),
            picture: "EvonLeader04_".into(),
            icons: [
                ("leader_space_".into(), "LEADIC62".into()),
                ("leader_economic_".into(), "LEADIC76".into()),
                Default::default(),
            ],
            species: 0,
            race: 1,
            modifiers: Vec::new(),
            min_luck: 50,
            max_luck: 100,
        };
        let game = install.rules().unwrap().game_rules().unwrap();
        let mut rules = moo3_sim::RaceRules::new(&game, 2);
        let table = &mut std::sync::Arc::get_mut(&mut rules).unwrap().leaders;
        table.entourage = vec![rule.clone(), rule.clone()];
        state.races = Some(rules);
        let who = |leader: u16, name: &str| Entourage {
            leader,
            luck: 60,
            name: name.into(),
        };
        let hired = [who(0, "Hxee' Tchidala"), who(1, "ZZ-655-KAIL ")];
        for (place, l) in state.empires[1].entourage.iter_mut().zip(hired) {
            *place = Some(l);
        }
        assert_eq!(council(&state, Some(me)).len(), 2);
        assert_eq!(header(&state, &picks), "LDRSCOUN");
        let files = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
        let find = |name: &str| {
            let mut all = files.iter().flat_map(|(_, f)| &f.layouts);
            all.find(|l| l.name == name).unwrap()
        };
        let value = |l: &Layout, hook: &str| {
            let n = l.nodes.iter().find(|n| n.name.text() == hook).unwrap();
            let mut words = n.values.iter().filter_map(|v| match v {
                Value::Str(s) | Value::WStr(s) => Some(s.clone()),
                _ => None,
            });
            words.next().unwrap()
        };
        let leader = who(0, "Hxee' Tchidala");
        let r = leader_record(find(RECORD), &leader, &rule, true);
        assert_eq!(value(&r, "leaRePic"), "EvonLeader04_SML");
        assert_eq!(value(&r, "leaReIc1"), "leader_economic_sm");
        assert_eq!(value(&r, "leaReIc2"), "");
        assert_eq!(value(&r, "leaReNam"), "Hxee' Tchidala");
        assert_eq!(value(&r, "leaRecIB"), "c4iii_wb_1pb");
        // Nobody picked: no name, portrait, words or boxes.
        picks.leader = 9;
        let none = leader_details(find(SCREEN), &state, Some(me), &picks, None);
        for hook in ["leaInfNa", "leaInfPi", "leaInfD0", "leaInfB2", "leaInfI1"] {
            assert_eq!(value(&none, hook), "", "{hook}");
        }
    }
}
