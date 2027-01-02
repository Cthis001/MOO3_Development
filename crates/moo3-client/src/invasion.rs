//! The GROUND COMBAT PHASE (plan row 9.61): the combat scheduler's last
//! page (`0x486a30`, rows `grdEntry` of `CombatSchedulerScreen.dat`,
//! filled by `0x487020`) lists the turn's ground battles the player is in.
//! AI Control leaves one to the computer; Control Combat opens GROUND
//! COMBAT: PHASE 2 ([`crate::ground_window`]) for the side's plan and
//! weapons. A finished row shows what is left of both sides.
//!
//! The turn was played with the computer leading both sides, so a row on
//! AI Control is finished as it stands; what READY orders on the other
//! screen plays the turn again.
//!
//! In a network game a battle is over only once everyone in it has
//! committed (`0x59c6c0`): until then its row stays as it was, with the
//! names of those who have in green (`0x487ea0`).

use moo3_core::{EmpireId, StarId};
use moo3_data::Strings;
use moo3_sim::ground::{Army, GroundRecord, CONQUERED, REPULSED};
use moo3_sim::{Controller, GameState};

use crate::main_screen::ScreenContent;
use crate::orbital::{self, Click};
use crate::scheduler as sch;

/// A battle's row.
pub const ENTRY: &str = "grdEntry";

/// One battle on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub battle: GroundRecord,
    /// Control Combat is picked.
    pub control: bool,
    /// Control Combat is what the row shows as picked: the page forgets it
    /// when it is built anew after a battle (`0x486a30`), COMMIT does not
    /// (`0x59b990`; original bug 206).
    pub shown: bool,
    /// Who has committed to it, in a network game.
    pub committed: Vec<EmpireId>,
    /// Committed and fought.
    pub done: bool,
}

/// The phase, while the player is in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Invasion {
    pub rows: Vec<Row>,
    /// A network game's: a battle waits for the other player.
    pub shared: bool,
    /// The page is up, or the battle's own window over it.
    pub up: bool,
    /// The row whose battle the player leads in its window.
    pub open: Option<usize>,
    /// The first row the list shows.
    pub first: usize,
    /// The `CEDEALL` question is up.
    pub asking: bool,
    /// The game is 1.3's: the page goes on showing what is picked.
    pub keeps: bool,
}

impl Invasion {
    /// The turn's battles with `me` in them, keeping how far the player is
    /// with those of `before`.
    pub fn new(battles: &[GroundRecord], me: EmpireId, before: &Invasion) -> Invasion {
        let place = |r: &Row| (r.battle.star, r.battle.orbit);
        let row = |b: &GroundRecord| {
            let was = before.rows.iter().find(|r| place(r) == (b.star, b.orbit));
            Row {
                battle: b.clone(),
                control: was.is_some_and(|r| r.control),
                shown: was.is_some_and(|r| r.shown),
                committed: was.map(|r| r.committed.clone()).unwrap_or_default(),
                done: was.is_some_and(|r| r.done),
            }
        };
        let mine = battles.iter().filter(|b| b.empires.contains(&me));
        let rows: Vec<Row> = mine.map(row).collect();
        let open = before.open.and_then(|i| before.rows.get(i)).map(place);
        Invasion {
            open: rows.iter().position(|r| Some(place(r)) == open),
            up: before.up && !rows.is_empty(),
            rows,
            ..before.clone()
        }
    }

    pub fn all_done(&self) -> bool {
        self.rows.iter().all(|r| r.done)
    }

    /// What is under a point of the page.
    pub fn click(&self, p: [f32; 2]) -> Option<Click> {
        orbital::page_click(p, self.first, |i| self.rows.get(i).map(|r| r.done))
    }

    /// AI Control, or Control Combat (`control`), picked in row `i`.
    pub fn pick(&mut self, i: usize, control: bool) {
        if let Some(r) = self.rows.get_mut(i) {
            (r.control, r.shown) = (control, control);
        }
    }

    /// Row `i`'s battle is over: the page is built anew.
    fn finish(&mut self, i: usize) {
        if let Some(r) = self.rows.get_mut(i) {
            r.done = true;
            if !self.keeps {
                self.rows.iter_mut().for_each(|r| r.shown = false);
            }
        }
    }

    /// The host says the battle at a planet is over.
    pub fn over(&mut self, star: StarId, orbit: u8) {
        let at = |r: &Row| (r.battle.star, r.battle.orbit) == (star, orbit);
        if let Some(i) = self.rows.iter().position(at) {
            self.finish(i);
        }
    }

    /// The list `by` rows on.
    pub fn scroll(&mut self, by: i64) {
        self.first = orbital::scrolled_to(self.first, by, self.rows.len());
    }

    /// Row `i`'s COMMIT (`0x488010`): AI Control is done at once, for the
    /// turn was played with it. Control Combat gives the battle whose
    /// window opens. In a network game one on AI Control waits for the
    /// other player; [`Self::over`] ends it.
    pub fn commit(&mut self, i: usize) -> Option<&GroundRecord> {
        if !self.rows.get(i)?.control {
            if !self.shared {
                self.finish(i);
            }
            return None;
        }
        self.open = Some(i);
        Some(&self.rows[i].battle)
    }

    /// The battle whose window is open, as the turn now turns out.
    pub fn target(&self) -> Option<&GroundRecord> {
        Some(&self.rows.get(self.open?)?.battle)
    }

    /// Row `i`'s battle, by its planet.
    pub fn row_at(&mut self, star: StarId, orbit: u8) -> Option<&mut Row> {
        let mut rows = self.rows.iter_mut();
        rows.find(|r| (r.battle.star, r.battle.orbit) == (star, orbit))
    }

    /// Whether the battle whose window is open has been fought: at once in
    /// a game alone, else when everyone in it has committed.
    pub fn fought(&self) -> bool {
        let row = self.open.and_then(|i| self.rows.get(i));
        !self.shared || row.is_some_and(|r| r.done)
    }

    /// DONE on the battle's window: back to the page, the row finished
    /// unless it waits for another player.
    pub fn close(&mut self) {
        if let Some(i) = self.open.take().filter(|_| !self.shared) {
            self.finish(i);
        }
    }
}

/// What a finished row says and its badge, by the result from the player's
/// side. A game of version 1.3 uses the words in the battle's account too.
pub(crate) fn outcome(result: i64) -> ([&'static str; 2], &'static str) {
    match result {
        CONQUERED => (["SCHVICTR", "VICTORY"], "pic_victorycircle"),
        REPULSED => (["SCHDFEAT", "DEFEAT"], "pic_defeatcircle"),
        1.. => (["SCHGRD0", "GAINED GROUND"], "pic_drawcircle"),
        0 => (["SCHGRD1", "STALEMATE"], "pic_drawcircle"),
        _ => (["SCHGRD2", "LOST GROUND"], "pic_drawcircle"),
    }
}

/// A battle's row (`0x487020`) for `me`: the player's side on the left,
/// whether they attack or defend. Until it is committed each side's units
/// and strength are those it came with; then what is left of them.
pub fn row_content(state: &GameState, row: &Row, me: EmpireId, strings: &Strings) -> ScreenContent {
    let mut c = ScreenContent::default();
    let b = &row.battle;
    let v = &mut c.view;
    let t = &mut v.texts;
    let name = orbital::planet_at(state, b.star, b.orbit).map_or(String::new(), |p| p.1);
    t.insert("SysNameR/@0,5".into(), name);
    t.insert("SysNameR".into(), String::new());
    let mine = usize::from(b.empires[0] != me);
    let numbers = |side: usize| {
        let of = |f: fn(&Army) -> String| {
            let was = f(&b.before[side]);
            if row.done {
                format!("{} / {was}", f(&b.after[side]))
            } else {
                was
            }
        };
        [of(|a| a.units.to_string()), of(|a| a.strength.to_string())]
    };
    for (who, side) in [("Ally", mine), ("Enem", 1 - mine)] {
        t.insert(
            format!("{who}NmeR#2"),
            sch::empire_name(state, b.empires[side]),
        );
        let [units, strength] = numbers(side);
        t.insert(format!("{who}NumR#2"), units);
        t.insert(format!("{who}StrR#2"), strength);
    }
    // `0x487ea0`: committed, as a computer player always is.
    for (who, side) in [("Ally", mine), ("Enem", 1 - mine)] {
        let e = b.empires[side];
        let computer = state
            .empire(e)
            .is_some_and(|e| e.controller == Controller::Ai);
        if !row.done && (computer || row.committed.contains(&e)) {
            v.colours.insert(format!("{who}NmeR#2"), sch::COMPUTER);
        }
    }
    v.radio.insert("ParModeR".into(), usize::from(row.shown));
    if row.done {
        v.buttons.insert("ParModeR".into(), 3);
        let result = if mine == 0 { b.result } else { -b.result };
        let ([key, plain], badge) = outcome(result);
        let word = strings.get(key).unwrap_or(plain).trim().to_owned();
        t.insert("BitmapsR/@2,27".into(), word);
        v.pictures.insert("BitmapsR".into(), badge.into());
        v.hide.extend(["CommitR", "IconRect"].map(String::from));
    } else {
        let icon = ["ico_BSCede", "ico_BSFight"][usize::from(row.shown)];
        v.pictures.insert("IconRect".into(), icon.into());
        v.hide.push("BitmapsR".into());
    }
    c
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn battle(star: u32, empires: [u32; 2], result: i64) -> GroundRecord {
        let army = |units, strength| Army {
            units,
            strength,
            ..Army::default()
        };
        GroundRecord {
            star: StarId(star),
            orbit: 1,
            empires: empires.map(EmpireId),
            plans: [2, 25],
            result,
            tallies: Default::default(),
            strength: [40, 30],
            forces: Vec::new(),
            holders: Vec::new(),
            turns: 0,
            before: [army(12, 100), army(9, 80)],
            after: [army(5, 40), army(3, 30)],
            ordered: [false; 2],
            person: true,
            rating: [3, 3],
            battleground: [1, 1],
            region: 0,
            terrain: 10,
            field: 7,
            attacker_first: true,
            special: Default::default(),
            species: [0, 1],
            value: 0,
            rng: moo3_core::rng::GameRng::new(5),
        }
    }

    #[test]
    fn a_battle_is_left_to_the_computer_or_led() {
        let me = EmpireId(1);
        let all = [
            battle(1, [1, 2], 1),
            battle(2, [3, 2], 1),
            battle(3, [3, 1], CONQUERED),
        ];
        let mut i = Invasion::new(&all, me, &Invasion::default());
        // The one between others is not on the page.
        assert_eq!(i.rows.len(), 2);
        i.up = true;
        assert_eq!(i.commit(0), None);
        assert!(i.rows[0].done && !i.all_done());
        i.rows[1].control = true;
        assert_eq!(i.commit(1).unwrap().star, StarId(3));
        // Played again, the player is where they were.
        let mut i = Invasion::new(&all, me, &i);
        assert_eq!(i.target().unwrap().star, StarId(3));
        i.close();
        assert!(i.all_done() && i.up);
    }

    /// In 1.3 the page shows what is picked after a battle, as COMMIT does it.
    #[test]
    fn the_picks_stay_shown_after_a_battle_in_1_3() {
        let me = EmpireId(1);
        let all = [battle(1, [1, 2], 1), battle(3, [3, 1], 1)];
        for keeps in [false, true] {
            let mut i = Invasion::new(&all, me, &Invasion::default());
            i.keeps = keeps;
            i.pick(0, true);
            i.pick(1, true);
            i.commit(0).unwrap();
            let mut i = Invasion::new(&all, me, &i);
            i.close();
            assert!(i.rows[0].done && i.rows[1].control);
            assert_eq!(i.rows[1].shown, keeps);
        }
    }

    #[test]
    fn a_network_battle_waits_for_the_other_player() {
        let me = EmpireId(1);
        let all = [battle(1, [2, 1], 0), battle(3, [1, 2], 1)];
        let mut i = Invasion::new(&all, me, &Invasion::default());
        i.shared = true;
        // Left to the computer: nothing is told yet.
        assert!(i.commit(0).is_none());
        assert!(!i.rows[0].done);
        i.rows[0].committed.push(me);
        let state = GameState::new(5, &Default::default());
        let v = row_content(&state, &i.rows[0], me, &Strings::default()).view;
        assert_eq!(v.texts["AllyNumR#2"], "9");
        assert!(v.hide.contains(&"BitmapsR".to_owned()));
        assert_eq!(v.colours.get("AllyNmeR#2"), Some(&sch::COMPUTER));
        assert_eq!(v.colours.get("EnemNmeR#2"), None);
        // Led: its window can close before the battle is over.
        i.rows[1].control = true;
        assert!(i.commit(1).is_some());
        assert!(!i.fought());
        i.close();
        assert!(!i.rows[1].done);
        // Played again, that is as it was.
        let mut i = Invasion::new(&all, me, &i);
        assert_eq!(i.rows[0].committed, [me]);
        i.row_at(StarId(1), 1).unwrap().done = true;
        assert!(i.rows[0].done && !i.all_done());
    }

    /// A computer player has always committed, until the row is finished.
    #[test]
    fn a_computer_players_name_is_green() {
        let setups = [Controller::Human, Controller::Ai].map(|controller| moo3_sim::EmpireSetup {
            name: "E".into(),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let state = GameState::with_empires(5, &Default::default(), &setups);
        let ids = [state.empires[1].id, state.empires[2].id];
        for done in [false, true] {
            let row = Row {
                battle: battle(1, ids.map(|e| e.0), 1),
                control: false,
                shown: false,
                committed: Vec::new(),
                done,
            };
            let v = row_content(&state, &row, ids[0], &Strings::default()).view;
            assert_eq!(v.colours.get("AllyNmeR#2"), None);
            let green = (!done).then_some(&sch::COMPUTER);
            assert_eq!(v.colours.get("EnemNmeR#2"), green);
        }
    }

    #[test]
    fn a_row_shows_the_players_side_first() {
        let state = GameState::new(5, &Default::default());
        let me = EmpireId(1);
        let show = |b: GroundRecord, done| {
            let row = Row {
                battle: b,
                control: false,
                shown: false,
                committed: Vec::new(),
                done,
            };
            row_content(&state, &row, me, &Strings::default()).view
        };
        let v = show(battle(1, [1, 2], 1), false);
        assert_eq!(v.texts["AllyNumR#2"], "12");
        assert_eq!(v.texts["EnemStrR#2"], "80");
        assert!(v.hide.contains(&"BitmapsR".to_owned()));
        let v = show(battle(1, [1, 2], 1), true);
        assert_eq!(v.texts["AllyNumR#2"], "5 / 12");
        assert_eq!(v.texts["BitmapsR/@2,27"], "GAINED GROUND");
        // Finished, its choices are grey.
        assert_eq!(v.buttons.get("ParModeR"), Some(&3));
        // Defending, the result turns round.
        let v = show(battle(1, [2, 1], CONQUERED), true);
        assert_eq!(v.texts["AllyStrR#2"], "30 / 80");
        assert_eq!(v.texts["BitmapsR/@2,27"], "DEFEAT");
        let v = show(battle(1, [2, 1], REPULSED), true);
        assert_eq!(v.pictures["BitmapsR"], "pic_victorycircle");
    }
}
