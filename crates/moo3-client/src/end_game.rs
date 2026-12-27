//! The end of the game (`Screen_EndGame`, `0x4b94e0`): how it ended, the
//! player's figures on the left and every other empire's on the right.
//! It comes up after the ending's movie and leads back to the main menu
//! (plan 9.20; `docs/reverse-engineering/victory.md`, "The end game
//! screen").

use moo3_core::EmpireId;
use moo3_sim::victory::Victory;
use moo3_sim::GameState;

use crate::main_screen::{worded, Names};
use crate::screen::{Area, View};

pub const LAYOUT: &str = "Screen_EndGame";
/// Another empire's figures, a row of the list on the right.
pub const ROW: &str = "EndGame_OtherEmp";
/// The box HISTORY opens, and the rect in it the power graph goes in.
pub const HISTORY: &str = "EndGame_History";
pub const HISTORY_AT: &str = "GameHstR";
/// The power graph panel's button that closes the box.
pub const HISTORY_DONE: &str = "CnfrmBtR";

/// The list on the right, how many empires it shows at once and how far
/// apart they are (`SDYNHOOK`: 3, and 20 between rows 122 high).
pub const LIST: &str = "egsRDSOE";
pub const SHOWN: usize = 3;
pub const STEP: f32 = 122.0 + 20.0;

/// The portrait's rect on the screen and on a row.
const PORTRAIT: &str = "EUINRect@-1,0";
const ROW_PORTRAIT: &str = "EUINRect@0,0";

/// How the game ended for the player (`0x9c04a4`, with the kind at
/// `0x9c04a8` or the reason at `0x9c04ac`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// It won, by [`moo3_sim::victory::kind`].
    Won(u8),
    /// Another empire won.
    Beaten(u8),
    /// It died, of [`moo3_sim::victory::reason`].
    Fallen(u8),
}

impl Ending {
    /// The end the last turn brought the player, if it brought one.
    pub fn of(before: &Victory, now: &Victory, me: EmpireId) -> Option<Self> {
        let death = |v: &Victory| v.deaths.iter().rev().find(|d| d.empire == me).copied();
        if let (None, Some(d)) = (death(before), death(now)) {
            return Some(Self::Fallen(d.reason));
        }
        match (before.outcome, now.outcome) {
            (None, Some(o)) if o.winner == Some(me) => Some(Self::Won(o.kind)),
            (None, Some(o)) => Some(Self::Beaten(o.kind)),
            _ => None,
        }
    }

    /// Its movie (`0x4b9830`).
    pub fn movie(self) -> &'static str {
        match self {
            Self::Won(kind) => crate::movie::ending(kind, true),
            Self::Beaten(_) | Self::Fallen(_) => crate::movie::DEFEAT,
        }
    }

    /// The screen's title (`0x4b8ee0`, `0x4b90f0`, `0x4b8fd0`).
    pub fn title(self, names: &Names) -> String {
        let kind = |k: u8| match k {
            0 => worded(names, "ENDGVISS", "Sole Survivor"),
            1 => worded(names, "ENDGVIXS", "Antaran X Ownership"),
            2 => worded(names, "ENDGVIOS", "Orion Senate Presidency"),
            _ => String::new(),
        };
        match self {
            Self::Won(k) => worded(
                names,
                "ENDGUWIN",
                "Congratulations! You are victorious! (%value%)",
            )
            .replace("%value%", &kind(k)),
            // The original never says who, and its words are in the code.
            Self::Beaten(k) => worded(
                names,
                "ENDGLOOE",
                "%empire% has achieved victory: %victory%",
            )
            .replace("%empire%", "A rival empire")
            .replace("%victory%", &kind(k)),
            Self::Fallen(reason) => {
                let why = match reason {
                    0 => worded(names, "ENDGLOPL", "Military Defeat"),
                    1 => worded(names, "ENDGLORE", "Revolt"),
                    2 => worded(names, "ENDGLOSH", "No Citizens"),
                    3 => worded(names, "ENDGLOBA", "Bankruptcy"),
                    _ => String::new(),
                };
                worded(names, "ENDGLOYO", "Your empire has fallen: %value%")
                    .replace("%value%", &why)
            }
        }
    }
}

/// How many Antaran Xs an empire holds (`0x464a50`).
fn artifacts(state: &GameState, id: EmpireId) -> usize {
    let lists = state.antarans.holders.iter();
    lists.filter(|h| h.contains(&id)).count()
}

/// An empire's figures (`0x4b8790`).
#[derive(Debug, Clone, PartialEq)]
pub struct Figures {
    pub empire: EmpireId,
    pub name: String,
    pub race: String,
    /// `endgame_human`; none for a race the original has no picture of.
    pub picture: String,
    /// Its place in the newest power snapshot.
    pub rank: u8,
    pub turn: u32,
    /// The Antaran Xs it holds.
    pub artifacts: usize,
    pub balance: i64,
    pub production: i64,
    /// The level of each school's first field, in the order of
    /// [`crate::main_screen::MATRIX_SCHOOLS`].
    pub schools: [u8; 6],
    pub people: i64,
}

impl Figures {
    pub fn of(state: &GameState, names: &Names, id: EmpireId) -> Option<Self> {
        let e = state.empire(id)?;
        let rules = state.races.as_ref();
        let race = rules.and_then(|r| Some(r.race_for(id, e.race)?.race));
        let picture = race
            .map(|r| match r.species {
                moo3_sim::empire::ELDER_SPECIES => "antaran".to_owned(),
                _ => r.name.trim().to_ascii_lowercase(),
            })
            .filter(|n| crate::menu::RACES.contains(&n.as_str()))
            .map_or_else(String::new, |n| format!("endgame_{n}"));
        let level = |school: &str| {
            let r = &rules?.research;
            let k = r.schools.iter().position(|s| s.id == school)?;
            let i = r.fields.iter().position(|f| f.school == Some(k))?;
            Some(e.tech.fields.get(i)?.level)
        };
        let people = state
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(id))
            .flat_map(|p| &p.body.regions)
            .fold(moo3_core::Fixed::ZERO, |a, r| a + r.population);
        let ranks = state.events.history.last().map(|h| &h.ranks);
        Some(Self {
            empire: id,
            name: e.name.clone(),
            race: crate::system_screen::empire_race(state, names, id).unwrap_or_default(),
            picture,
            rank: ranks
                .and_then(|r| r.get(id.0 as usize).copied())
                .unwrap_or(0),
            turn: state.turn + 1,
            artifacts: artifacts(state, id),
            balance: e.treasury,
            production: moo3_sim::spending::production_points(state, id),
            schools: crate::main_screen::MATRIX_SCHOOLS.map(|s| level(s).unwrap_or(0)),
            people: people.trunc(),
        })
    }

    /// The figures on the screen's left half or on a row (`0x4b8c10`).
    fn write(&self, names: &Names, portrait: &str, name: &str, v: &mut View) {
        let mut text = |k: &str, w: String| v.texts.insert(k.into(), w);
        text(name, self.name.clone());
        text("egsRTPGR", self.rank.to_string());
        text("egsRTRac", self.race.clone());
        text("egsRTTur", self.turn.to_string());
        text("egsRTNXA", self.artifacts.to_string());
        let money = worded(names, "BUDGXXAU", "%value% AU");
        text(
            "egsRTFiB",
            money.replace("%value%", &self.balance.to_string()),
        );
        text("egsRTPro", self.production.to_string());
        text("egsRTPop", self.people.to_string());
        for (i, level) in self.schools.iter().enumerate() {
            text(&format!("egsRTTe{}", i + 1), level.to_string());
        }
        v.pictures.insert(portrait.into(), self.picture.clone());
    }
}

/// The screen while it is up.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub title: String,
    pub me: Option<Figures>,
    /// Every other empire left, by its place in the power snapshot.
    pub others: Vec<Figures>,
    /// The first of them shown.
    pub first: usize,
    /// HISTORY's box is open.
    pub history: bool,
}

/// What a press on the screen did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// OK, QUIT: back to the main menu.
    Quit,
    History,
    Page,
}

impl Screen {
    /// The end of the game for `me`. An empire that fell shows what it had
    /// as it died (`0x4b8b40`, at the end of the turn): its planets have left
    /// it by then, so one that revolted has no people. Only its Antaran Xs
    /// are still its own there, which [`GameState`] has taken from it since:
    /// they are those it had `before` the turn.
    pub fn new(
        ending: Ending,
        before: &GameState,
        state: &GameState,
        me: EmpireId,
        names: &Names,
    ) -> Self {
        let mut mine = Figures::of(state, names, me);
        if let (Ending::Fallen(_), Some(f)) = (ending, &mut mine) {
            f.artifacts = artifacts(before, me);
        }
        let mut others: Vec<Figures> = (state.empires.iter())
            .filter(|e| e.alive && e.id != me)
            .filter_map(|e| Figures::of(state, names, e.id))
            .collect();
        // Equal places keep the empires' order (`0x4b8a80`).
        others.sort_by_key(|f| f.rank);
        Self {
            title: ending.title(names),
            me: mine,
            others,
            first: 0,
            history: false,
        }
    }

    pub fn view(&self, names: &Names) -> View {
        let mut v = View::default();
        v.texts.insert("endRTitl".into(), self.title.clone());
        if let Some(me) = &self.me {
            me.write(names, PORTRAIT, "_statnme", &mut v);
        }
        v
    }

    /// The rows shown: each one's view, and how far down the list it is.
    pub fn rows(&self, names: &Names) -> Vec<(View, f32)> {
        let shown = self.others.iter().skip(self.first).take(SHOWN);
        shown
            .enumerate()
            .map(|(i, f)| {
                let mut v = View::default();
                f.write(names, ROW_PORTRAIT, "EmpNameR", &mut v);
                (v, i as f32 * STEP)
            })
            .collect()
    }

    /// The list `by` empires on, as PAGE UP and PAGE DOWN go three.
    pub fn scroll(&mut self, by: isize) {
        let most = self.others.len().saturating_sub(SHOWN);
        let by = crate::scroll_bar::lines(by, SHOWN);
        self.first = self.first.saturating_add_signed(by).min(most);
    }

    /// A press at `q` on the screen laid out as `parts`.
    pub fn press(&mut self, parts: &[Area], q: [f32; 2]) -> Option<Press> {
        let list = parts.iter().find(|a| a.name == "egsROthE")?.at;
        let a = parts.iter().rev().find(|a| a.clickable && a.contains(q))?;
        if a.name == "HistoryR" {
            self.history = true;
            return Some(Press::History);
        }
        // The three buttons under the list share a name.
        match (a.at[0] - list[0]) as i32 {
            5 => self.scroll(-(SHOWN as isize)),
            125 => self.scroll(SHOWN as isize),
            274 => return Some(Press::Quit),
            _ => return None,
        }
        Some(Press::Page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_sim::victory::{Death, Outcome};

    fn figures(id: u32, rank: u8) -> Figures {
        Figures {
            empire: EmpireId(id),
            name: format!("E{id}"),
            race: "Human".into(),
            picture: "endgame_human".into(),
            rank,
            turn: 12,
            artifacts: 1,
            balance: -40,
            production: 7,
            schools: [1, 2, 3, 4, 5, 6],
            people: 90,
        }
    }

    #[test]
    fn the_end_is_a_win_anothers_or_a_fall() {
        let me = EmpireId(1);
        let names = Names::default();
        let going = Victory::default();
        assert_eq!(Ending::of(&going, &going, me), None);
        let mut won = going.clone();
        won.outcome = Some(Outcome {
            winner: Some(me),
            kind: 1,
            turn: 9,
        });
        let end = Ending::of(&going, &won, me).unwrap();
        assert_eq!(end.movie(), "fifth_x_win.bik");
        assert_eq!(
            end.title(&names),
            "Congratulations! You are victorious! (Antaran X Ownership)"
        );
        let other = Ending::of(&going, &won, EmpireId(2)).unwrap();
        assert_eq!(other.movie(), "defeat.bik");
        assert_eq!(
            other.title(&names),
            "A rival empire has achieved victory: Antaran X Ownership"
        );
        // Its own death comes before another's win the same turn, and is
        // told once.
        let mut fell = won.clone();
        fell.deaths.push(Death {
            empire: EmpireId(2),
            reason: 3,
            turn: 9,
        });
        let end = Ending::of(&going, &fell, EmpireId(2)).unwrap();
        assert_eq!(end.title(&names), "Your empire has fallen: Bankruptcy");
        assert_eq!(Ending::of(&fell, &fell, EmpireId(2)), None);
    }

    /// `0x4b8b40` takes the figures at the end of the turn it died in, once
    /// the turn is counted, and before its Antaran Xs are taken from it.
    #[test]
    fn a_fallen_empire_shows_what_it_had_as_it_died() {
        let me = EmpireId(1);
        let setups = [moo3_sim::EmpireSetup {
            name: "E1".into(),
            controller: moo3_sim::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        }];
        let mut before = GameState::with_empires(3, &moo3_sim::GalaxyConfig::default(), &setups);
        before.empires[1].treasury = 500;
        before.antarans.holders[2] = vec![me];
        let mut after = before.clone();
        after.turn += 1;
        after.empires[1].treasury = 320;
        after.empires[1].alive = false;
        after.antarans.holders[2].clear();
        let names = Names::default();
        let s = Screen::new(Ending::Fallen(1), &before, &after, me, &names);
        let f = s.me.unwrap();
        assert_eq!((f.balance, f.turn), (320, after.turn + 1));
        assert_eq!((f.artifacts, f.people), (1, 0));
    }

    #[test]
    fn the_list_goes_three_empires_a_page() {
        let mut s = Screen {
            title: "T".into(),
            me: Some(figures(1, 2)),
            others: (2..7).map(|i| figures(i, 1)).collect(),
            first: 0,
            history: false,
        };
        let names = Names::default();
        let v = s.view(&names);
        assert_eq!(v.texts["endRTitl"], "T");
        assert_eq!(v.texts["egsRTFiB"], "-40 AU");
        assert_eq!(v.texts["egsRTTe6"], "6");
        assert_eq!(v.pictures[PORTRAIT], "endgame_human");
        let first = |s: &Screen| s.rows(&names)[0].0.texts["EmpNameR"].clone();
        assert_eq!((s.rows(&names).len(), first(&s)), (3, "E2".into()));
        s.scroll(3);
        assert_eq!(first(&s), "E4", "the last page is full");
        s.scroll(-3);
        assert_eq!(first(&s), "E2");
    }
}
