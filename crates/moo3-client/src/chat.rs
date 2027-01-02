//! Chat during a network game (plan 6.6): the main screen's chat panel
//! (`MainUI_Screen`'s `ChatDspR`), which the original opens and closes
//! with the `` ` `` key (`HOTCHAT1`). It lists the lines heard, takes a
//! line in its box, and sends it with SEND or Enter to the players picked
//! under "Send To:": all, allies, enemies, or one empire.

use crate::main_screen::{ScreenContent, Table};
use crate::screen::View;
use crate::setup::{Key, TextField};
use moo3_core::EmpireId;
use moo3_net::Recipients;

/// The panel, the list of lines, the box, SEND, the "Send To:" buttons
/// and the empire for the fourth of them.
pub const PANEL: &str = "ChatDspR";
pub const MESSAGES: &str = "MsgsRct";
pub const ENTRY: &str = "ChatMsgR";
/// The box's words: the text rect inside `ChatMsgR`.
pub const ENTRY_TEXT: &str = "ChatMsgR/@3,5";
pub const SEND: &str = "SendMsgR";
pub const SEND_TO: &str = "ChatOptR";
pub const TO_EMPIRE: &str = "ChtEmprR";
/// The "Send To:" buttons in order: All, Allies, Enemies, one empire.
pub const SEND_TO_BUTTONS: [&str; 4] = ["RBtnR001", "RBtnR002", "RBtnR003", "RBtnR004"];

/// The tab under the panel, which opens and shuts it.
pub const TAB: &str = "ChatTogR";
/// Where the panel is when shut, from its place when open: behind the top bar,
/// with only the tab in view (`0x44f210`).
pub const SHUT: [f32; 2] = [0.0, -117.0];

/// The lines the list shows at once (57 pixels of 18-pixel rows).
pub const SHOWN: usize = 3;
/// The most characters a line holds (its `SRTXTEDT`).
pub const LONGEST: usize = crate::setup::CHAT_CHARS;

/// The chat panel's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub open: bool,
    pub entry: TextField,
    /// Which "Send To:" button is picked.
    pub to: usize,
    /// Which of the other empires the fourth button names.
    pub empire: usize,
    /// The lines heard and said, oldest first.
    pub lines: Vec<String>,
}

impl Default for Chat {
    fn default() -> Chat {
        Chat {
            open: false,
            entry: TextField::new(LONGEST),
            to: 0,
            empire: 0,
            lines: Vec::new(),
        }
    }
}

impl Chat {
    /// A line from `name`.
    pub fn hear(&mut self, name: &str, text: &str) {
        self.lines.push(format!("{name}: {text}"));
    }

    /// A line from the game itself.
    pub fn note(&mut self, text: &str) {
        self.lines.push(text.to_owned());
    }

    /// Who the line goes to, given the other empires (id and name).
    pub fn recipients(&self, others: &[(u8, String)]) -> Option<Recipients> {
        match self.to {
            0 => Some(Recipients::All),
            1 => Some(Recipients::Allies),
            2 => Some(Recipients::Enemies),
            _ => others.get(self.empire).map(|e| Recipients::One(e.0)),
        }
    }

    /// Send what is in the box, as `me`: the line to pass to the other
    /// players. An empty box sends nothing.
    fn send(&mut self, me: &str, others: &[(u8, String)]) -> Option<(Recipients, String)> {
        let text = self.entry.text.trim().to_owned();
        let to = self.recipients(others)?;
        if text.is_empty() {
            return None;
        }
        self.entry = TextField::new(LONGEST);
        self.hear(me, &text);
        Some((to, text))
    }

    /// A key while the panel is open: Enter sends.
    pub fn key(
        &mut self,
        key: &Key,
        me: &str,
        others: &[(u8, String)],
    ) -> Option<(Recipients, String)> {
        match key {
            Key::Enter => self.send(me, others),
            k => {
                self.entry.key(k);
                None
            }
        }
    }

    /// Line `line` of the empire box's list was picked: the fourth button
    /// names it, and is picked with it.
    pub fn pick_empire(&mut self, line: usize) {
        self.to = 3;
        self.empire = line;
    }

    /// A click on the panel's rect `name`, but for the empire box's list.
    pub fn click(
        &mut self,
        name: &str,
        me: &str,
        others: &[(u8, String)],
    ) -> Option<(Recipients, String)> {
        if name == SEND {
            return self.send(me, others);
        }
        if let Some(i) = SEND_TO_BUTTONS.iter().position(|b| *b == name) {
            self.to = i;
        }
        None
    }

    /// What the panel shows.
    pub fn content(&self, others: &[(u8, String)]) -> ScreenContent {
        let mut view = View::default();
        view.texts.insert(ENTRY_TEXT.into(), self.entry.shown(true));
        view.radio.insert(SEND_TO.into(), self.to);
        let empire = others.get(self.empire).map(|e| e.1.clone());
        view.texts
            .insert(TO_EMPIRE.into(), empire.unwrap_or_default());
        let start = self.lines.len().saturating_sub(SHOWN);
        ScreenContent {
            view,
            tables: vec![Table {
                rect: MESSAGES,
                columns: vec![0],
                headings: Vec::new(),
                rows: self.lines[start..]
                    .iter()
                    .map(|l| vec![l.clone()])
                    .collect(),
                clicks: Vec::new(),
                gap: 0,
            }],
        }
    }
}

/// The empires a person played before a turn and the computer plays
/// after it: players who left (the host hands their empires to the AI).
///
/// The other way round says nothing: a saved game gives an empire back on its
/// first turn to a player who was away when it was saved, and who has sat at
/// the table with the others since. Who comes back is told by the host.
pub fn left(before: &moo3_sim::GameState, after: &moo3_sim::GameState) -> Vec<EmpireId> {
    let to = moo3_sim::Controller::Ai;
    after
        .empires
        .iter()
        .filter(|e| e.controller == to)
        .filter(|e| before.empire(e.id).is_some_and(|b| b.controller != to))
        .map(|e| e.id)
        .collect()
}

/// The other people whose empires fell in the turn that led from `before` to
/// `after`. Their players are out of the game, and no connection was lost. `me`
/// gets the end screen. Nothing where the turn decided the game for all.
pub fn fell(
    before: &moo3_sim::GameState,
    after: &moo3_sim::GameState,
    me: Option<EmpireId>,
) -> Vec<EmpireId> {
    if after.victory.outcome.is_some() {
        return Vec::new();
    }
    let out = |state, id: EmpireId| moo3_net::turn::fallen(state, id.0 as u8);
    before
        .empires
        .iter()
        .filter(|e| e.controller == moo3_sim::Controller::Human && Some(e.id) != me)
        .filter(|e| !out(before, e.id) && out(after, e.id))
        .map(|e| e.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn others() -> Vec<(u8, String)> {
        vec![(1, "Testers".into()), (3, "Others".into())]
    }

    fn type_in(c: &mut Chat, s: &str) {
        c.key(&Key::Text(s.into()), "Me", &others());
    }

    #[test]
    fn lines_go_to_who_is_picked() {
        let mut c = Chat::default();
        type_in(&mut c, " hello ");
        let sent = c.key(&Key::Enter, "Me", &others());
        assert_eq!(sent, Some((Recipients::All, "hello".into())));
        assert_eq!(c.entry.text, "");
        assert_eq!(c.key(&Key::Enter, "Me", &others()), None, "nothing typed");
        c.click("RBtnR003", "Me", &others());
        type_in(&mut c, "war");
        assert_eq!(
            c.click(SEND, "Me", &others()),
            Some((Recipients::Enemies, "war".into()))
        );
        // A line of the empire box's list picks the fourth button too.
        c.click(TO_EMPIRE, "Me", &others());
        assert_ne!(c.to, 3, "the box alone picks nobody");
        c.pick_empire(0);
        assert_eq!((c.to, c.empire), (3, 0));
        assert_eq!(c.recipients(&others()), Some(Recipients::One(1)));
        c.pick_empire(1);
        assert_eq!(c.recipients(&others()), Some(Recipients::One(3)));
        c.hear("Testers", "hi");
        assert_eq!(c.lines, ["Me: hello", "Me: war", "Testers: hi"]);
    }

    #[test]
    fn players_who_left_are_found() {
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};
        let setups = ["Ann", "Bo"].map(|name| EmpireSetup {
            name: name.into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let before = GameState::with_empires(1, &GalaxyConfig::default(), &setups);
        let mut after = before.clone();
        assert!(left(&before, &after).is_empty());
        let bo = after.empires.iter_mut().find(|e| e.name == "Bo").unwrap();
        bo.controller = Controller::Ai;
        let bo = bo.id;
        assert_eq!(left(&before, &after), [bo]);
        assert!(left(&after, &before).is_empty());
    }

    #[test]
    fn the_panel_shows_the_last_lines() {
        let mut c = Chat::default();
        for i in 0..5 {
            c.hear("A", &i.to_string());
        }
        type_in(&mut c, "hi");
        c.to = 3;
        let content = c.content(&others());
        // No empty heading over them, which pushed the newest line out.
        assert!(content.tables[0].headings.is_empty());
        assert_eq!(content.tables[0].rows, [["A: 2"], ["A: 3"], ["A: 4"]]);
        let marked = format!("hi{}", crate::setup::CARET);
        assert_eq!(content.view.texts[ENTRY_TEXT], marked);
        assert_eq!(content.view.texts[TO_EMPIRE], "Testers");
        assert_eq!(content.view.radio[SEND_TO], 3);
    }
}
