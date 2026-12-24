use super::*;
use crate::image::Image;

const ME: EmpireId = EmpireId(1);
const THEM: EmpireId = EmpireId(2);

/// Draws no picture, and every letter five pixels wide and twelve high.
struct Plain;

impl Painter for Plain {
    fn picture(&mut self, _: &str) -> Option<Image> {
        None
    }
    fn text(&mut self, line: &str, _: &TextStyle) -> Option<Image> {
        Some(Image::new(5 * line.chars().count() as u32, 12))
    }
}

/// A game with both empires in the senate, the install's layouts and its
/// strings.
fn game() -> Option<(GameState, Layouts, Strings)> {
    let Some(mut state) = crate::orders::tests::real_game() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return None;
    };
    state.senate.seats[1] = seat::MEMBER;
    state.senate.seats[2] = seat::MEMBER;
    state.senate.votes[1] = 1205;
    state.senate.votes[2] = 1283;
    state.senate.bills.clear();
    let install = moo3_data::Install::from_env()?.ok()?;
    let files = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
    let mut all = Layouts::new();
    for l in files.into_iter().flat_map(|(_, f)| f.layouts) {
        all.entry(l.name.to_ascii_lowercase()).or_insert(l);
    }
    Some((state, all, install.strings("English").unwrap()))
}

fn isolation(stage: u8, proposer: Option<EmpireId>) -> Bill {
    let mut b = Bill::new(BillId::Proposal(kind::ISOLATION), proposer, Some(THEM));
    b.stage = stage;
    b
}

struct Desk<'a> {
    state: &'a GameState,
    layouts: &'a Layouts,
    strings: &'a Strings,
    tab: Tab,
    queued: Vec<Command>,
}

impl Desk<'_> {
    fn new<'a>((state, layouts, strings): &'a (GameState, Layouts, Strings)) -> Desk<'a> {
        Desk {
            state,
            layouts,
            strings,
            tab: Tab::default(),
            queued: Vec::new(),
        }
    }
    fn game(&self) -> Game<'_> {
        Game {
            state: self.state,
            strings: self.strings,
            player: Some(ME),
            queued: &self.queued,
        }
    }
    fn senate(&self) -> Senate {
        shown_senate(self.state, ME, &self.queued)
    }
    fn view(&self) -> View {
        let layout = &self.layouts[&SENATE_TAB.to_ascii_lowercase()];
        self.tab.view(&self.game(), layout, &self.senate(), ME)
    }
    fn draw(&self) {
        let how = ("pic_senate01".to_owned(), false);
        self.tab
            .pieces(&self.game(), self.layouts, [0.0; 2], how, &mut Plain);
    }
    fn area(&self, name: &str) -> Area {
        let layout = &self.layouts[&SENATE_TAB.to_ascii_lowercase()];
        let areas = screen::areas(layout, [0.0; 2], &self.view());
        named(&areas, name).expect(name).clone()
    }
    /// Clicks `by` inside `name`, once drawn, and queues what it orders.
    fn press(&mut self, name: &str, by: [f32; 2]) {
        self.draw();
        let at = self.area(name).at;
        let mut tab = self.tab.clone();
        let q = [at[0] + by[0], at[1] + by[1]];
        let done = tab.click(&self.game(), self.layouts, [0.0; 2], q);
        self.tab = tab;
        self.queued.extend(done.expect("a click on the tab"));
    }
    fn live(&self) -> bool {
        self.view().buttons.get(CAST) != Some(&3)
    }
    fn bill(&self) -> Row {
        self.tab.bills(&self.game(), &self.senate(), ME).remove(0)
    }
}

#[test]
fn a_click_on_a_bill_opens_its_panel_over_the_chamber() {
    let Some(mut g) = game() else { return };
    g.0.senate.bills = vec![isolation(1, Some(THEM))];
    let them = g.0.empire(THEM).unwrap().name.clone();
    let mut d = Desk::new(&g);
    assert!(d.view().hide.contains(&PANEL.to_owned()));
    d.press(BILLS, [40.0, 5.0]);
    assert_eq!(d.tab.bill, Some(0));
    // Where the original's slide ends (`0x438f20`): x 38 in `LawPnlsR`,
    // clear of the BILLS box but for its frame.
    let (panel, parent) = (d.area(PANEL), d.area(PANELS));
    assert_eq!(panel.at[0] - parent.at[0], 38.0);
    assert_eq!(panel.at[1] - parent.at[1], 11.0);
    let bills = d.area("BllsRect");
    for button in [CLOSE, CAST] {
        let b = d.area(button);
        assert!(b.at[0] + b.size[0] <= bills.at[0], "{button} is covered");
    }
    let v = d.view();
    assert_eq!(v.texts[TITLE], format!("Diplomatic Isolation for {them}"));
    assert_eq!(
        v.texts[STATUS],
        format!(
            "The {them} proposed this bill and are awaiting members of the senate \
             to second the motion."
        )
    );
    assert_eq!(
        v.texts["BlClsLst"],
        format!(
            "CLOSING: The purpose of this enactment is to punish {them} with \
             diplomatic isolation."
        )
    );
    assert_eq!(
        v.texts["BlTxtLst"],
        format!("If passed this act will punish {them} with diplomatic isolation.")
    );
    assert_eq!(v.texts[CAST], "SECOND THIS BILL");
    // The members and their votes, none cast yet.
    let senate = d.senate();
    let votes = d.tab.votes(&d.game(), &senate, &senate.bills[0]);
    let row = |n: &str| votes.iter().find(|r| r[1] == n).unwrap().clone();
    assert_eq!(row("1205")[2], "Not specified");
    assert_eq!(row("1283")[0], them);
    d.press(CLOSE, [5.0, 5.0]);
    assert_eq!((d.tab.bill, d.queued.len()), (None, 0));
}

#[test]
fn seconding_queues_the_order_and_shuts_the_panel() {
    let Some(mut g) = game() else { return };
    g.0.senate.bills = vec![isolation(1, Some(THEM))];
    let mut d = Desk::new(&g);
    assert_eq!(d.bill().icon, "Icon_SenateNew");
    assert_eq!(d.bill().colour, colour_15(WAITING));
    d.press(BILLS, [40.0, 5.0]);
    assert!(d.live() && d.bill().picked);
    d.press(CAST, [5.0, 5.0]);
    assert_eq!(
        d.queued,
        [Command::SenateSecond {
            law: false,
            id: u16::from(kind::ISOLATION),
            target: Some(THEM),
        }]
    );
    assert_eq!(d.tab.bill, None);
    assert_eq!(d.bill().icon, "Icon_SenateSecond");
    assert_eq!(d.bill().colour, colour_15(VOTING));
    // It cannot be seconded twice.
    d.press(BILLS, [40.0, 5.0]);
    assert!(!d.live());
    d.press(CAST, [5.0, 5.0]);
    assert_eq!((d.queued.len(), d.tab.bill), (1, Some(0)));
    // The turn takes the second: the bill is open to votes.
    let mut next = d.state.clone();
    let mut orders = moo3_sim::CommandBuffer::new(moo3_sim::Issuer::Empire(ME), next.turn);
    orders.push(d.queued[0].clone());
    next.advance(&[orders]);
    let b = next
        .senate
        .bills
        .iter()
        .find(|b| b.id == BillId::Proposal(kind::ISOLATION) && b.target == Some(THEM))
        .expect("the bill is still before the senate");
    assert_eq!((b.stage, b.seconder), (2, Some(ME)));
}

#[test]
fn a_vote_is_chosen_then_cast_and_stays() {
    let Some(mut g) = game() else { return };
    g.0.senate.bills = vec![isolation(2, Some(THEM))];
    g.0.senate.bills[0].seconder = Some(ME);
    let mut d = Desk::new(&g);
    d.press(BILLS, [40.0, 5.0]);
    let v = d.view();
    assert_eq!((&*v.texts[CAST], &*v.texts[STATUS]), ("CAST VOTE", ""));
    assert_eq!(v.radio[VOTE], 0, "Postpone Vote to begin with");
    assert!(!d.live());
    // Yea sends nothing before CAST VOTE, and Postpone takes it back.
    d.press("RBtnR004", [5.0, 5.0]);
    assert!(d.live() && d.queued.is_empty());
    d.press("RBtnR001", [5.0, 5.0]);
    assert!(!d.live());
    d.press("RBtnR003", [5.0, 5.0]);
    d.press(CAST, [5.0, 5.0]);
    let cast = Command::SenateVote {
        law: false,
        id: u16::from(kind::ISOLATION),
        target: Some(THEM),
        vote: vote::AGAINST,
    };
    assert_eq!(d.queued, [cast]);
    assert_eq!((d.tab.bill, d.bill().icon), (None, "Icon_SenateNea"));
    // Once cast it cannot be changed.
    d.press(BILLS, [40.0, 5.0]);
    d.press("RBtnR004", [5.0, 5.0]);
    let v = d.view();
    assert_eq!((v.radio[VOTE], v.colours["RBtnR004"]), (2, GREYED));
    assert!(!d.live());
    let senate = d.senate();
    let votes = d.tab.votes(&d.game(), &senate, &senate.bills[0]);
    assert!(votes.iter().any(|r| r[1] == "1205" && r[2] == "Nay"));
}

#[test]
fn a_bill_shows_its_stage() {
    let Some(mut g) = game() else { return };
    // One the senate itself put forward, and one the player did.
    let law = |stage| {
        let mut b = Bill::new(BillId::Law(4), None, None);
        b.stage = stage;
        b
    };
    g.0.senate.bills = vec![law(1), isolation(1, Some(ME)), law(VOTE_TURNS + 1)];
    let mut d = Desk::new(&g);
    let rows = d.tab.bills(&d.game(), &d.senate(), ME);
    assert_eq!(rows[0].words, "Senate Research Program");
    let icons: Vec<_> = rows.iter().map(|r| r.icon).collect();
    assert_eq!(
        icons,
        [
            "Icon_SenateNew",
            "Icon_SenateProposed",
            "Icon_SenateClosing"
        ]
    );
    assert_eq!(rows[2].colour, colour_15(CLOSING));
    d.tab.pick(Some(0));
    assert_eq!(
        d.view().texts[STATUS],
        "This bill has been proposed and is awaiting members of the senate to \
         second the motion."
    );
    assert!(d.live());
    // Nobody seconds their own bill.
    d.tab.pick(Some(1));
    assert!(!d.live());
}

#[test]
fn an_observer_may_press_but_nothing_comes_of_it() {
    let Some(mut g) = game() else { return };
    g.0.senate.seats[1] = seat::OBSERVER;
    g.0.senate.bills = vec![isolation(1, Some(THEM))];
    let mut d = Desk::new(&g);
    d.press(BILLS, [40.0, 5.0]);
    assert!(d.live());
    d.press(CAST, [5.0, 5.0]);
    assert_eq!(d.queued.len(), 1);
    assert_eq!(d.senate().bills[0].seconder, None);
}

#[test]
fn rows_are_as_tall_as_their_names_and_scroll() {
    let Some(mut g) = game() else { return };
    // 26 of 151 pixels go to the icon: at five a letter, 25 letters a line.
    g.0.senate.bills = (0..20)
        .map(|i| {
            let k = if i == 0 { kind::ISOLATION } else { i % 13 };
            Bill::new(BillId::Proposal(k), Some(THEM), Some(THEM))
        })
        .collect();
    for (i, e) in g.0.empires.iter_mut().enumerate() {
        e.name = format!("Empire of Quite Uncommonly Great Length {i}");
    }
    let mut d = Desk::new(&g);
    d.draw();
    let heights = HEIGHTS.with(|h| h.borrow()[1].clone());
    assert_eq!(heights.len(), 20);
    assert!(heights[0] > 24.0, "three lines need more than a row's 24");
    // The second row starts where the first one's name ends.
    d.press(BILLS, [40.0, heights[0] - 1.0]);
    assert_eq!(d.tab.bill, Some(0));
    d.press(BILLS, [40.0, heights[0] + 1.0]);
    assert_eq!(d.tab.bill, Some(1));
    // The bar's lower arrow moves a row on, and clicks follow.
    let down = d.area(BILLS).size;
    d.press(BILLS, [down[0] - 5.0, down[1] - 5.0]);
    assert_eq!(d.tab.first[1], 1);
    d.press(BILLS, [40.0, 1.0]);
    assert_eq!(d.tab.bill, Some(1));
}

#[test]
fn punishments_follow_the_laws_in_blue() {
    let Some(mut g) = game() else { return };
    g.0.senate.laws = vec![Bill::new(BillId::Law(4), None, None)];
    g.0.senate.punished[2] = 1 << punish::ISOLATION;
    let them = g.0.empire(THEM).unwrap().name.clone();
    let d = Desk::new(&g);
    let rows = d.tab.laws(&d.game(), &d.senate(), ME);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].colour, [0; 3]);
    assert_eq!(rows[1].words, format!("Diplomatic Isolation for {them}"));
    assert_eq!(rows[1].colour, [0, 0, 255]);
}

fn a_law(proposer: Option<EmpireId>, turns: i64) -> Bill {
    let mut l = Bill::new(BillId::Law(4), proposer, None);
    l.turns = turns;
    l.years = [55, 58];
    (l.yes, l.no) = (900, 120);
    l.votes[1] = vote::FOR;
    l.votes[2] = vote::AGAINST;
    l
}

#[test]
fn a_click_on_a_law_opens_its_panel() {
    let Some(mut g) = game() else { return };
    g.0.senate.laws = vec![a_law(None, 12)];
    g.0.senate.bills = vec![isolation(1, Some(THEM))];
    let them = g.0.empire(THEM).unwrap().name.clone();
    let mut d = Desk::new(&g);
    assert!(d.view().hide.contains(&LAW_PANEL.to_owned()));
    d.press(LAWS, [40.0, 5.0]);
    assert_eq!((d.tab.law, d.tab.bill), (Some(0), None));
    // It slides to its parent's left edge.
    let (panel, parent) = (d.area(LAW_PANEL), d.area(PANELS));
    assert_eq!(panel.at[0], parent.at[0]);
    let v = d.view();
    let says = |r: &str| v.texts[r].as_str();
    assert_eq!(says("TurnsLbl"), "Effective for 12 more turns");
    assert!(says("LwSumPnl").starts_with("Increases the sale value"));
    assert_eq!(says("PrpByDat"), "Citizens of the Galaxy");
    assert_eq!((says("PrpGCDat"), says("AppGCDat")), ("55", "58"));
    assert_eq!(says("AppByDat"), "900 to 120 votes");
    assert_eq!(says("YurVtDat"), "Yea");
    assert_eq!(says("OthVoteR"), format!("{them}: Nay"));
    // The game has no strings for the laws' descriptions.
    assert_eq!(says("LawDescR"), "#LQ05LAW#");
    // A bill's panel takes its place, and CLOSE shuts it.
    d.press(BILLS, [40.0, 5.0]);
    assert_eq!((d.tab.law, d.tab.bill), (None, Some(0)));
    d.press(LAWS, [40.0, 5.0]);
    d.press(LAW_CLOSE, [10.0, 10.0]);
    assert!(!d.tab.panel_open() && d.queued.is_empty());
}

#[test]
fn a_law_can_be_ignored_from_its_panel() {
    let Some(mut g) = game() else { return };
    g.0.senate.laws = vec![a_law(Some(THEM), 0)];
    let them = g.0.empire(THEM).unwrap().name.clone();
    let mut d = Desk::new(&g);
    d.press(LAWS, [40.0, 5.0]);
    let v = d.view();
    assert_eq!(v.texts["TurnsLbl"], "This law doesn't expire");
    assert_eq!(v.texts["PrpByDat"], them);
    assert_eq!(v.radio[IGNORE], 1);
    // No changes nothing; Yes sends the order and marks the row.
    d.press("RBtnR002", [5.0, 5.0]);
    assert!(d.queued.is_empty());
    d.press("RBtnR001", [5.0, 5.0]);
    assert_eq!(d.queued, [Command::IgnoreLaw { law: 4, on: true }]);
    assert_eq!(d.view().radio[IGNORE], 0);
    let row = d.tab.laws(&d.game(), &d.senate(), ME).remove(0);
    assert_eq!(
        (row.icon, row.colour),
        ("Icon_SenateIgnore", colour_15(IGNORED))
    );
    d.press("RBtnR002", [5.0, 5.0]);
    assert_eq!(d.queued[1], Command::IgnoreLaw { law: 4, on: false });
    assert_eq!(d.view().radio[IGNORE], 1);
}

#[test]
fn a_laws_details_scroll_when_they_do_not_fit() {
    let Some(mut g) = game() else { return };
    g.0.senate.laws = vec![a_law(None, 3)];
    let mut d = Desk::new(&g);
    d.press(LAWS, [40.0, 5.0]);
    // Under the box's 189: nothing to scroll.
    let at = d.area(LAW_BOX).at;
    let wheel = |d: &mut Desk, by| {
        d.draw();
        let mut tab = d.tab.clone();
        let q = [at[0] + 20.0, at[1] + 20.0];
        assert!(tab.wheel(&d.game(), d.layouts, [0.0; 2], q, by));
        d.tab = tab;
    };
    LAW_TALL.with(|t| t.set(0.0));
    d.draw();
    let tall = LAW_TALL.with(std::cell::Cell::get);
    let last = furthest(&law_steps(), d.area(LAW_BOX).size[1]);
    assert!(tall > 120.0, "{tall}");
    wheel(&mut d, 50);
    assert_eq!(d.tab.down, last);
    wheel(&mut d, -50);
    assert_eq!(d.tab.down, 0);
}

/// The ballot's words and pictures go in rects told apart by their places,
/// so each place must be one the original's layout has.
#[test]
fn the_ballots_places_are_the_layouts() {
    let Some(g) = game() else { return };
    let layout = &g.1[&crate::main_screen::ELECTION_PANEL.to_ascii_lowercase()];
    let rects = layout.nodes.iter().filter(|n| n.kind == Kind::Rect);
    let places: Vec<String> = rects
        .map(|n| {
            let [x, y] = n.position().unwrap_or_default();
            format!("{}@{x},{y}", n.name.text())
        })
        .collect();
    let keys = crate::main_screen::CANDIDATES.iter().flatten();
    for key in keys.chain([&crate::main_screen::ELECTION_VOTE]) {
        let place = key.rsplit("//").next().unwrap_or(key);
        assert!(places.iter().any(|p| p == place), "{key} in {places:?}");
    }
}

#[test]
fn an_election_greys_the_lists() {
    let Some(mut g) = game() else { return };
    g.0.senate.bills = vec![isolation(1, Some(THEM))];
    g.0.senate.election = true;
    let mut d = Desk::new(&g);
    assert_eq!(d.bill().colour, colour_15(ELECTION));
    d.press(BILLS, [40.0, 5.0]);
    assert_eq!(d.tab.bill, None);
    // Nor does a law open, nor a new bill.
    g.0.senate.laws = vec![a_law(None, 3)];
    let mut d = Desk::new(&g);
    d.press(LAWS, [40.0, 5.0]);
    assert!(!d.tab.panel_open());
    assert_eq!(d.view().buttons[PROPOSE_OPEN], 3);
}
