use super::*;
use crate::image::Image;
use crate::screen::TextStyle;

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
    fn draw(&self) -> Vec<Placed> {
        let chamber = "pic_senate01".to_owned();
        self.tab
            .pieces(&self.game(), self.layouts, [0.0; 2], chamber, &mut Plain)
    }
    fn area(&self, name: &str) -> Area {
        let layout = &self.layouts[&SENATE_TAB.to_ascii_lowercase()];
        let areas = screen::areas(layout, [0.0; 2], &self.view());
        named(&areas, name).expect(name).clone()
    }
    /// Clicks `by` inside `name`, once drawn, queues what it orders, and
    /// waits until whatever slides is there.
    fn press(&mut self, name: &str, by: [f32; 2]) {
        self.tap(name, by);
        self.tab.settle();
    }
    /// The same click, and no wait.
    fn tap(&mut self, name: &str, by: [f32; 2]) {
        self.draw();
        let at = self.area(name).at;
        self.tap_at([at[0] + by[0], at[1] + by[1]]);
    }
    fn tap_at(&mut self, q: [f32; 2]) {
        let mut tab = self.tab.clone();
        let done = tab.click(&self.game(), self.layouts, [0.0; 2], q);
        self.tab = tab;
        self.queued.extend(done.expect("a click on the tab"));
    }
    fn open(&mut self, what: Press) {
        self.tab.press(what);
        self.tab.settle();
    }
    /// A place on PROPOSE NEW BILL, once it is up.
    fn on_panel(&self, name: &str) -> Area {
        let (layout, at) = self.tab.propose_at(self.layouts, [0.0; 2]).unwrap();
        let view = self.tab.propose.view(&self.game());
        named(&screen::areas(layout, at, &view), name)
            .expect(name)
            .clone()
    }
    /// A click on it.
    fn propose(&mut self, name: &str, by: [f32; 2]) {
        self.draw();
        let at = self.on_panel(name).at;
        self.tap_at([at[0] + by[0], at[1] + by[1]]);
        self.tab.settle();
    }
    /// The words its boxes show: the empire's and the details.
    fn says(&self) -> [String; 2] {
        let v = self.tab.propose.view(&self.game());
        [propose::EMPIRE, propose::WORDS].map(|r| v.texts[r].clone())
    }
    fn listed(&self) -> Vec<String> {
        let rows = propose::rows(&self.game()).into_iter();
        rows.map(|(_, words)| words).collect()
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
    d.open(Press::Bill(0));
    assert_eq!(
        d.view().texts[STATUS],
        "This bill has been proposed and is awaiting members of the senate to \
         second the motion."
    );
    assert!(d.live());
    // Nobody seconds their own bill.
    d.open(Press::Bill(1));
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

/// In 1.3 nobody without a vote can press what wants one. It needs no install.
#[test]
fn without_a_vote_the_buttons_are_grey_in_1_3() {
    let setups = ["Ann", "Bo"].map(|name| moo3_sim::EmpireSetup {
        name: name.into(),
        controller: moo3_sim::empire::Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    });
    let mut state = GameState::with_empires(3, &Default::default(), &setups);
    let (strings, mut tab) = (Strings::default(), Tab::default());
    let layout = Layout {
        name: SENATE_TAB.into(),
        flags: 0,
        nodes: Vec::new(),
    };
    tab.press(Press::Bill(0));
    tab.settle();
    for edition in moo3_sim::Edition::ALL {
        for (seat, votes) in [
            (seat::OUT, false),
            (seat::OBSERVER, false),
            (seat::MEMBER, true),
        ] {
            (state.edition, state.senate.seats[1]) = (edition, seat);
            let live = edition.is_original() || votes;
            let game = Game {
                state: &state,
                strings: &strings,
                player: Some(ME),
                queued: &[],
            };
            let grey = |v: &View, name: &str| v.buttons.get(name) == Some(&3);
            for stage in [1, 2] {
                let mut senate = state.senate.clone();
                senate.bills = vec![isolation(stage, Some(THEM))];
                tab.choice = vote::FOR;
                let v = tab.view(&game, &layout, &senate, ME);
                assert_eq!(!grey(&v, CAST), live, "{edition:?} {seat} {stage}");
                assert_eq!(grey(&v, VOTE), stage == 2 && !live);
            }
            let v = tab.propose.view(&game);
            assert_eq!(!grey(&v, propose::SEND), live, "{edition:?} {seat}");
        }
    }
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
    let heights = bar::kept(BILLS);
    assert_eq!(heights.len(), 20);
    assert!(heights[0] > 24.0, "three lines need more than a row's 24");
    // The second row starts where the first one's name ends.
    d.press(BILLS, [40.0, heights[0] - 1.0]);
    assert_eq!(d.tab.bill, Some(0));
    d.press(BILLS, [40.0, heights[0] + 1.0]);
    assert_eq!(d.tab.bill, Some(1));
    // The bar's lower arrow moves the list on by pixels, and clicks
    // follow; at its end the last row ends where the box does.
    let down = d.area(BILLS).size;
    d.press(BILLS, [down[0] - 5.0, down[1] - 5.0]);
    let above = |d: &Desk| d.tab.bar(BILLS).above(bar::fit(&d.area(BILLS), &heights));
    let way = above(&d);
    assert!(way > 0.0 && way < heights[0] * 3.0, "{way}");
    d.press(BILLS, [40.0, heights[0] - way + 1.0]);
    assert_eq!(d.tab.bill, Some(1));
    for _ in 0..60 {
        d.press(BILLS, [down[0] - 5.0, down[1] - 5.0]);
    }
    assert_eq!(above(&d), heights.iter().sum::<f32>() - down[1]);
    d.press(BILLS, [40.0, down[1] - 1.0]);
    assert_eq!(d.tab.bill, Some(19));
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

/// The strings of the laws write a percent sign twice, for the original's
/// statement generator to make one (QA: "by 5%%.").
#[test]
fn a_bills_words_have_single_percent_signs() {
    let state = GameState::new(1, &moo3_sim::GalaxyConfig::default());
    assert_eq!(about(&state, " by 5%%. ", None), "by 5%.");
    let Some(g) = game() else { return };
    let desk = Desk::new(&g);
    let laws = g.0.races.as_ref().unwrap().senate.laws.len();
    let mut signs = 0;
    for row in 0..laws {
        let bill = Bill::new(BillId::Law(u16::try_from(row).unwrap()), None, None);
        for words in bill_words(&desk.game(), &bill) {
            assert!(!words.contains("%%"), "{words}");
            signs += words.matches('%').count();
        }
        for (_, words) in law_words(&desk.game(), &bill, ME) {
            assert!(!words.contains("%%"), "{words}");
        }
    }
    assert!(signs > 0);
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
    // The game has no strings for the laws' descriptions, so that line
    // stays empty (`0x72b6c0`), but in a game of 1.3.
    assert_eq!(says("LawDescR"), "");
    let mut newer = game().unwrap();
    newer.0.edition = moo3_sim::Edition::V1_3;
    newer.0.senate.laws = vec![a_law(None, 12)];
    let law = &newer.0.senate.laws[0];
    let words = law_words(&Desk::new(&newer).game(), law, ME);
    let does = words.iter().find(|(r, _)| *r == "LawDescR");
    assert!(does.unwrap().1.contains("worth 30% more"), "{does:?}");
    // A bill's panel takes its place, and CLOSE shuts it.
    d.press(BILLS, [40.0, 5.0]);
    assert_eq!((d.tab.law, d.tab.bill), (None, Some(0)));
    d.press(LAWS, [40.0, 5.0]);
    d.press(LAW_CLOSE, [10.0, 10.0]);
    assert!(!d.tab.panel_open() && d.queued.is_empty());
}

/// What a law does is told in a game of 1.3, where the game's files have no
/// text for it, and only there.
#[test]
fn only_a_newer_game_says_what_a_law_does() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
    let mut races = moo3_sim::RaceRules::new(&rules.game_rules().unwrap(), 2);
    std::sync::Arc::make_mut(&mut races).senate.laws = (1..=5)
        .map(|i| LawRules {
            id: format!("SenLaw{i:02}"),
            description: format!("LQ{i:02}LAW"),
            ..Default::default()
        })
        .collect();
    let mut state = GameState::new(3, &Default::default());
    state.races = Some(races);
    let strings = moo3_data::Strings::default();
    let mut says = |edition| {
        state.edition = edition;
        let game = Game {
            state: &state,
            strings: &strings,
            player: Some(ME),
            queued: &[],
        };
        let words = law_words(&game, &a_law(None, 12), ME);
        let does = words.into_iter().find(|(r, _)| *r == "LawDescR");
        does.unwrap().1
    };
    assert_eq!(says(moo3_sim::Edition::Original), "");
    assert!(says(moo3_sim::Edition::V1_3).contains("worth 30% more"));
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
    d.draw();
    let fit = bar::fit(&d.area(LAW_BOX), &bar::kept(LAW_BOX));
    assert!(fit.tall > 120.0, "{fit:?}");
    wheel(&mut d, 50);
    let last = d.tab.bar(LAW_BOX).above(fit);
    assert_eq!(last, (fit.tall - fit.room).max(0.0));
    wheel(&mut d, -50);
    assert_eq!(d.tab.bar(LAW_BOX).above(fit), 0.0);
}

/// Words of more than one line leave one line's height free under them
/// (`0x72bb00`), which is the gap above "Proposed By".
#[test]
fn long_words_leave_a_line_free() {
    let Some(g) = game() else { return };
    let layout = &g.1[&SENATE_TAB.to_ascii_lowercase()];
    let tall = |words: &str| screen::asked_height(layout, "LwSumPnl", words, &mut Plain);
    let line = tall("One line");
    assert!(line > 0.0);
    assert_eq!(tall(""), 0.0);
    assert_eq!(tall("One line/pand another"), 3.0 * line);
}

/// The boxes whose bars go when all fits (`SCRLTHMB`'s `0x40`), and those
/// that only grey their arrows.
#[test]
fn a_bar_with_nothing_to_scroll_goes_or_greys() {
    let Some(g) = game() else { return };
    let goes = |layout: &str, name: &str| {
        let layout = &g.1[&layout.to_ascii_lowercase()];
        screen::bar_goes(layout, &screen::bar_name(layout, name).expect(name))
    };
    for name in [LAW_BOX, TEXTS[0].0, TEXTS[1].0] {
        assert!(goes(SENATE_TAB, name), "{name}");
    }
    for name in [LAWS, BILLS, VOTES] {
        assert!(!goes(SENATE_TAB, name), "{name}");
    }
    assert!(goes(propose::PANEL, propose::DETAILS));
    assert!(!goes(propose::PANEL, propose::BILLS));
}

#[test]
fn the_panels_slide_and_the_next_waits_for_the_last() {
    let Some(mut g) = game() else { return };
    g.0.senate.laws = vec![a_law(None, 12), a_law(None, 3)];
    g.0.senate.bills = vec![isolation(1, Some(THEM))];
    let mut d = Desk::new(&g);
    let start = Instant::now();
    let after = |ms| start + std::time::Duration::from_millis(ms);
    let left = |d: &Desk| d.area(LAW_PANEL).at[0] - d.area(PANELS).at[0];
    d.tap(LAWS, [40.0, 5.0]);
    let wide = d.area(LAW_PANEL).size[0];
    assert_eq!((d.tab.law, left(&d)), (Some(0), -wide));
    // A fifteenth of a second in all, whatever the UI ANIMATION SPEED.
    d.tab.step(start, 1.0);
    d.tab.step(after(33), 1.0);
    let half = left(&d) / -wide;
    assert!(d.tab.moving() && (half - 0.5).abs() < 0.02, "{half}");
    d.tab.step(after(67), 1.0);
    assert!(!d.tab.moving() && left(&d) == 0.0);
    // Another law fills the panel where it is.
    d.tap(LAWS, [40.0, bar::kept(LAWS)[0] + 5.0]);
    assert!(!d.tab.moving() && d.tab.law == Some(1));
    // A bill: the law's panel goes first, then the bill's comes.
    d.tap(BILLS, [40.0, 5.0]);
    assert_eq!((d.tab.law, d.tab.bill), (Some(1), None));
    d.tab.step(after(100), 1.0);
    d.tab.step(after(200), 1.0);
    assert_eq!((d.tab.law, d.tab.bill), (None, Some(0)));
    assert!(d.tab.moving());
    d.tab.settle();
    // PROPOSE NEW BILL after it, at the option's speed.
    d.tap(PROPOSE_OPEN, [20.0, 5.0]);
    assert!(!d.tab.proposing && d.tab.bill == Some(0));
    d.tab.step(after(300), 2.0);
    d.tab.step(after(400), 2.0);
    assert!(d.tab.proposing && d.tab.bill.is_none());
    d.tab.step(after(500), 2.0);
    d.tab.step(after(750), 2.0);
    assert!((d.tab.way - 0.5).abs() < 0.01, "{}", d.tab.way);
    // On its way it takes no click.
    let shut = d.on_panel(propose::SHUT).at;
    d.tap_at([shut[0] + 20.0, shut[1] + 5.0]);
    assert!(d.tab.proposing && !d.tab.shut);
    // All the way up, it is empty for one picture.
    d.tab.step(after(1100), 2.0);
    assert!(d.tab.moving() && d.tab.way == 1.0);
    d.tab.step(after(1110), 2.0);
    assert!(!d.tab.moving());
    d.tap_at([shut[0] + 20.0, shut[1] + 5.0]);
    assert!(d.tab.shut);
    d.tab.settle();
    assert!(!d.tab.panel_open());
    // With the animations off each is there at once, one after another too.
    let off = crate::slide::speed(0);
    d.tap(PROPOSE_OPEN, [20.0, 5.0]);
    d.tab.step(after(1200), off);
    assert!(d.tab.proposing && !d.tab.moving());
    d.tap(LAWS, [40.0, 5.0]);
    d.tab.step(after(1300), off);
    assert!(d.tab.law == Some(0) && !d.tab.moving());
}

/// The ground's foot stays where the heading's is while its top goes up.
#[test]
fn propose_new_bill_grows_from_the_tabs_foot() {
    let Some(g) = game() else { return };
    let (tab, ground) = template(&g.1, SENATE_TAB, GROUND).unwrap();
    let panel = &g.1[&propose::PANEL.to_ascii_lowercase()];
    let at = |way| unrolled_at(tab, ground, panel, way).unwrap();
    let (low, high) = (at(0.0), at(1.0));
    assert_eq!((low.1, high.1), ([336.0, 20.0], [336.0, 334.0]));
    for way in [0.0, 0.3, 1.0] {
        let (corner, size, _) = at(way);
        assert_eq!(corner[1] + size[1], low.0[1] + 20.0);
    }
    assert_eq!(high.2, [65.0, -41.0]);
}

#[test]
fn the_bills_one_may_propose_are_the_sheets() {
    let Some(mut g) = game() else { return };
    let first = [
        "Senate Membership (Full)",
        "Praise",
        "Condemnation",
        "Economic Sanctions",
        "Economic Embargo",
        "Diplomatic Isolation",
        "Expulsion from the Senate",
        "Declare Limited War",
        "Declare Total War",
    ];
    for e in &g.0.empires {
        g.0.senate.seats[e.id.0 as usize] = seat::MEMBER;
    }
    let everyone = Desk::new(&g).listed();
    assert_eq!(everyone, first[1..], "all are members");
    g.0.senate.seats[2] = seat::OUT;
    assert_eq!(Desk::new(&g).listed(), first);
    // A bill that ends a punishment, only while someone bears it.
    g.0.senate.punished[2] = 1 << punish::EMBARGO;
    let mut d = Desk::new(&g);
    assert_eq!(d.listed().len(), 10);
    let ends = propose::targets(d.state, ME, kind::CEASE_EMBARGO);
    assert_eq!(ends, [THEM]);
    d.press(PROPOSE_OPEN, [20.0, 5.0]);
    assert!(d.tab.proposing);
    assert_eq!(d.tab.propose.picked(&d.game()), Some(kind::MEMBERSHIP));
}

#[test]
fn a_bill_is_proposed_once_a_turn() {
    let Some(mut g) = game() else { return };
    for e in &g.0.empires {
        g.0.senate.seats[e.id.0 as usize] = seat::MEMBER;
    }
    let names: Vec<String> = g.0.empires.iter().map(|e| e.name.clone()).collect();
    let mut d = Desk::new(&g);
    d.press(PROPOSE_OPEN, [20.0, 5.0]);
    let [empire, details] = d.says();
    assert!(
        empire.ends_with(&format!(" Empire - {}", names[0])),
        "{empire}"
    );
    // The whole sentence, not the sheet's own words.
    assert!(details.len() > 30 && details.contains(' '), "{details}");
    // The second row, then the second line of the empires' list.
    d.propose(propose::BILLS, [40.0, 25.0]);
    assert_eq!(d.tab.propose.picked(&d.game()), Some(kind::CONDEMNATION));
    assert_ne!(d.says()[1], details);
    d.propose(propose::EMPIRE, [20.0, 5.0]);
    let (panel, at) = d.tab.propose_at(d.layouts, [0.0; 2]).unwrap();
    let list = d.tab.propose.list(&d.game(), panel, at).expect("its list");
    let area = d.on_panel(propose::EMPIRE);
    let lines = (0..800).map(|y| [area.at[0] + 20.0, y as f32]);
    let q = lines.into_iter().find(|q| list.line_at(*q) == Some(1));
    d.tap_at(q.expect("a second line"));
    let all = propose::targets(d.state, ME, kind::CONDEMNATION);
    assert!(!all.contains(&ME));
    let them = &names[all[1].0 as usize];
    assert!(d.says()[0].ends_with(them), "{}", d.says()[0]);
    // It goes, the panel shuts, and shows it when opened again.
    d.propose(propose::SEND, [20.0, 5.0]);
    let order = Command::SenatePropose {
        kind: kind::CONDEMNATION,
        target: all[1],
    };
    assert_eq!(d.queued, std::slice::from_ref(&order));
    assert!(!d.tab.panel_open());
    d.press(PROPOSE_OPEN, [20.0, 5.0]);
    assert_eq!(d.tab.propose.picked(&d.game()), Some(kind::CONDEMNATION));
    assert!(d.says()[0].ends_with(them));
    let v = d.tab.propose.view(&d.game());
    assert_eq!(
        (v.buttons[propose::SEND], v.buttons[propose::EMPIRE]),
        (3, 3)
    );
    d.propose(propose::SEND, [20.0, 5.0]);
    d.propose(propose::EMPIRE, [20.0, 5.0]);
    assert_eq!(d.queued, [order]);
    assert!(d.tab.propose.list(&d.game(), panel, at).is_none());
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

/// The help's key at the middle of `name`, with the tab drawn.
fn help(d: &Desk, name: &str) -> Option<String> {
    screen::begin_shown();
    let mut out = d.draw();
    screen::transform(&mut out, 1.0, [0.0; 2]);
    let a = d.area(name);
    let middle = [0, 1].map(|i| a.at[i] + a.size[i] / 2.0);
    screen::help_under(middle).and_then(|h| h.key)
}

/// A bill not yet seconded has help on its button alone, greyed or not; one
/// to vote on has it on the button and the place of the four votes
/// (`0x438f20`).
#[test]
fn a_bills_button_and_votes_have_their_help() {
    let Some(mut g) = game() else { return };
    for proposer in [ME, THEM] {
        g.0.senate.bills = vec![isolation(1, Some(proposer))];
        let mut d = Desk::new(&g);
        d.press(BILLS, [40.0, 5.0]);
        assert_eq!(help(&d, CAST).as_deref(), Some("HTFOOSEC"));
        assert_eq!(help(&d, STATUS), None);
    }
    g.0.senate.bills = vec![isolation(2, Some(THEM))];
    g.0.senate.bills[0].seconder = Some(ME);
    let mut d = Desk::new(&g);
    d.press(BILLS, [40.0, 5.0]);
    assert_eq!(help(&d, CAST).as_deref(), Some("HTFOOCAV"));
    assert_eq!(help(&d, STATUS).as_deref(), Some("HTFOVOTE"));
    for key in ["HTFOOSEC", "HTFOOCAV", "HTFOVOTE"] {
        assert!(g.2.get(key).is_some_and(|t| t.len() > 20), "{key}");
    }
}
