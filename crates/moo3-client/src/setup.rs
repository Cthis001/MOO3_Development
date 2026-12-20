//! The MULTI-PLAYER SETUP screen (plan 6.6, `multiPlr` in
//! `MultiPlayerScreen.dat`): how to connect, the names, and creating or
//! joining a game. The window draws it from [`Setup::content`] and passes
//! it clicks and keys; the network work it asks for is the window's.

use crate::main_screen::{ScreenContent, Table};
use crate::screen::View;

/// The screen's layout.
pub const LAYOUT: &str = "multiPlr";
/// The panel at the top right, by what it is for: the master servers
/// (`upperRT0`, GameSpy only), a picked game (`upperRT1`) and a new
/// game's parameters (`upperRT2`).
pub const JOIN_PANEL: &str = "upperRT1";
pub const CREATE_PANEL: &str = "upperRT2";
/// Where the top-right panel goes, in the frame.
pub const PANEL_AT: &str = "GamePrmR";
/// The status and chat lines, and the games found.
pub const MESSAGES: &str = "ChatRect";
pub const GAMES: &str = "GamesRct";
/// The game port, which the address boxes leave out.
pub const PORT: u16 = moo3_net::DEFAULT_PORT;

/// Text typed into a box: its words and the cursor, in characters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextField {
    pub text: String,
    pub cursor: usize,
    /// The most characters it holds.
    pub max: usize,
    /// Only digits go in (the address boxes).
    pub digits: bool,
}

/// The cursor's mark in a box with the focus.
pub const CARET: char = '_';

/// A key that edits a box, from the window's keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Text(String),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Tab,
    Enter,
}

impl TextField {
    pub fn new(max: usize) -> TextField {
        TextField {
            max,
            ..TextField::default()
        }
    }

    pub fn with(text: &str, max: usize) -> TextField {
        let mut f = TextField::new(max);
        f.insert(text);
        f
    }

    fn byte(&self, chars: usize) -> usize {
        self.text
            .char_indices()
            .nth(chars)
            .map_or(self.text.len(), |(i, _)| i)
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// Type `s` at the cursor, as much of it as fits and is allowed. A
    /// character that goes in is heard ([`take_typed`]), as the
    /// original's text field plays `TEXTENTR` (`0x7309c9`).
    pub fn insert(&mut self, s: &str) {
        for c in s.chars() {
            if self.len() >= self.max || c.is_control() || (self.digits && !c.is_ascii_digit()) {
                continue;
            }
            let at = self.byte(self.cursor);
            self.text.insert(at, c);
            self.cursor += 1;
            TYPED_NOW.with(|t| t.set(true));
        }
    }

    /// Edit with `key`; whether it was an editing key.
    pub fn key(&mut self, key: &Key) -> bool {
        match key {
            Key::Text(s) => self.insert(s),
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                let at = self.byte(self.cursor);
                self.text.remove(at);
            }
            Key::Delete if self.cursor < self.len() => {
                let at = self.byte(self.cursor);
                self.text.remove(at);
            }
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(self.len()),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.len(),
            Key::Backspace | Key::Delete => {}
            Key::Tab | Key::Enter => return false,
        }
        true
    }

    /// The words as drawn: with a mark at the cursor when the box has the
    /// focus.
    pub fn shown(&self, focused: bool) -> String {
        if !focused {
            return self.text.clone();
        }
        let at = self.byte(self.cursor);
        format!("{}{CARET}{}", &self.text[..at], &self.text[at..])
    }
}

/// The sound a character typed into a text box makes (`TEXTENTR`).
pub const TYPED: &str = "textentryfield";

thread_local! {
    static TYPED_NOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a character went into a text box since the last call.
pub fn take_typed() -> bool {
    TYPED_NOW.with(|t| t.replace(false))
}

/// How to find the other machines (`CnTypesR`'s buttons; GameSpy's
/// service is gone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connect {
    Lan,
    Address,
}

/// The boxes, in the order Tab moves through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Octet(usize),
    YourName,
    PlayerName,
    GameName,
    Chat,
}

/// The top-right panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Join,
    Create,
}

/// A game seen on the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub address: String,
    pub players: String,
}

/// A player in the hosted game, as the original's player list shows
/// them (`0x4f0d30`, in the AVAILABLE GAMES box): the name, and in a
/// saved game the empire they will play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatShown {
    pub name: String,
    pub empire: Option<String>,
}

/// What the screen asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Host a game named `game` as `name`; with `resume`, the saved game
    /// of that name goes on.
    Create {
        name: String,
        game: String,
        resume: Option<String>,
    },
    /// List the saved games (RESUME GAME): the window fills
    /// [`Setup::saves`].
    ListSaves,
    /// Start the hosted game with whoever has joined.
    Launch,
    /// Join the game at `address` as `name`.
    Join { address: String, name: String },
    /// Look for games on the local network.
    Refresh,
    /// Send a chat line.
    Say(String),
    /// Give the `n`-th player (the host first) the saved game's next
    /// empire.
    NextEmpire(usize),
    /// Leave the screen (or the game being set up).
    Back,
}

/// The screen's state.
#[derive(Debug, Clone)]
pub struct Setup {
    pub connect: Connect,
    pub octets: [TextField; 4],
    pub your_name: TextField,
    pub player_name: TextField,
    pub game_name: TextField,
    pub chat: TextField,
    /// The top-right panel, or none: the original opens on LAN with the
    /// panel empty (`0x4f19e0`), shows SELECTED GAME INFO (`upperRT1`)
    /// once IP Address is picked (`0x4efeb0`) or a game is, and the
    /// create panel (`upperRT2`) after CREATE GAME.
    pub panel: Option<Panel>,
    pub focus: Option<Field>,
    /// Status and chat lines, oldest first.
    pub lines: Vec<String>,
    /// Games found on the network, and the one picked.
    pub games: Vec<Listed>,
    pub picked: Option<usize>,
    /// Saved games (name and turns played), listed in place of the games
    /// found while `Some`, and the one picked to resume.
    pub saves: Option<Vec<(String, u32)>>,
    pub resume: Option<String>,
    /// A game is being hosted or joined: the buttons that start one are
    /// off, and LAUNCH is on for the host.
    pub hosting: bool,
    pub joining: bool,
    /// The hosted game's players, listed in the games box while hosting.
    pub players: Vec<SeatShown>,
}

/// The lines shown at once.
pub const SHOWN_LINES: usize = 8;

impl Setup {
    pub fn new(name: &str) -> Setup {
        let octet = || TextField {
            max: 3,
            digits: true,
            ..TextField::default()
        };
        Setup {
            connect: Connect::Lan,
            octets: [octet(), octet(), octet(), octet()],
            your_name: TextField::with(name, 24),
            player_name: TextField::with(name, 24),
            game_name: TextField::with(&format!("{name}'s game"), 24),
            chat: TextField::new(120),
            panel: None,
            focus: None,
            lines: Vec::new(),
            games: Vec::new(),
            picked: None,
            saves: None,
            resume: None,
            hosting: false,
            joining: false,
            players: Vec::new(),
        }
    }

    /// The address boxes filled from the last address used
    /// (`lastIPAddress`, four numbers apart by dots, any of them empty):
    /// the original fills them so as it opens (`0x4f19e0`).
    pub fn with_address(mut self, last: &str) -> Setup {
        for (o, part) in self.octets.iter_mut().zip(last.split('.')) {
            o.text = part
                .chars()
                .filter(char::is_ascii_digit)
                .take(o.max)
                .collect();
            o.cursor = o.text.chars().count();
        }
        self
    }

    /// The address boxes as the original keeps them in `lastIPAddress`
    /// (`0x4ef3f0`: the four boxes joined by dots), saved when the screen
    /// is left by BACK (`0x4efdf0`) and on REQUEST JOIN (`0x4f0350`).
    pub fn address_kept(&self) -> String {
        let parts: Vec<&str> = self.octets.iter().map(|o| o.text.as_str()).collect();
        parts.join(".")
    }

    /// Add a status or chat line.
    pub fn say(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    fn field(&mut self, f: Field) -> &mut TextField {
        match f {
            Field::Octet(i) => &mut self.octets[i.min(3)],
            Field::YourName => &mut self.your_name,
            Field::PlayerName => &mut self.player_name,
            Field::GameName => &mut self.game_name,
            Field::Chat => &mut self.chat,
        }
    }

    /// The address typed, with the game's port, once the four boxes hold
    /// numbers up to 255.
    pub fn typed_address(&self) -> Option<String> {
        let mut parts = Vec::new();
        for o in &self.octets {
            let n: u8 = o.text.parse().ok()?;
            parts.push(n.to_string());
        }
        Some(format!("{}:{PORT}", parts.join(".")))
    }

    /// Where a join goes: the picked game on the network, or the typed
    /// address.
    pub fn join_address(&self) -> Option<String> {
        match self.connect {
            Connect::Lan => self
                .picked
                .and_then(|i| self.games.get(i))
                .map(|g| g.address.clone()),
            Connect::Address => self.typed_address(),
        }
    }

    fn tab_order(&self) -> Vec<Field> {
        let mut order = Vec::new();
        if self.connect == Connect::Address {
            order.extend((0..4).map(Field::Octet));
        }
        match self.panel {
            Some(Panel::Join) => order.push(Field::YourName),
            Some(Panel::Create) => order.extend([Field::PlayerName, Field::GameName]),
            None => {}
        }
        order.push(Field::Chat);
        order
    }

    /// A key from the keyboard: it edits the box with the focus; Tab moves
    /// on; Enter sends a chat line, or joins from the address boxes. A
    /// full address box moves on by itself, as a dot does.
    pub fn key(&mut self, key: &Key) -> Option<Action> {
        let focus = self.focus?;
        if let (Field::Octet(i), Key::Text(t)) = (focus, key) {
            if t == "." {
                self.focus = Some(Field::Octet((i + 1).min(3)));
                return None;
            }
        }
        if self.field(focus).key(key) {
            if let Field::Octet(i) = focus {
                if i < 3 && self.octets[i].text.len() == 3 && matches!(key, Key::Text(_)) {
                    self.focus = Some(Field::Octet(i + 1));
                }
            }
            return None;
        }
        match key {
            Key::Tab => {
                let order = self.tab_order();
                let at = order.iter().position(|f| *f == focus).unwrap_or(0);
                self.focus = order.get((at + 1) % order.len().max(1)).copied();
                None
            }
            Key::Enter => match focus {
                Field::Chat => self.send_chat(),
                Field::Octet(_) | Field::YourName => self.join(),
                Field::PlayerName | Field::GameName => self.create(),
            },
            _ => None,
        }
    }

    fn send_chat(&mut self) -> Option<Action> {
        let text = std::mem::take(&mut self.chat.text);
        self.chat.cursor = 0;
        let text = text.trim().to_owned();
        (!text.is_empty()).then_some(Action::Say(text))
    }

    fn join(&mut self) -> Option<Action> {
        if self.hosting || self.joining {
            return None;
        }
        let name = self.your_name.text.trim().to_owned();
        match self.join_address() {
            Some(address) if !name.is_empty() => Some(Action::Join { address, name }),
            Some(_) => {
                self.say("Type your name first.");
                None
            }
            None => {
                self.say(match self.connect {
                    Connect::Lan => "Pick a game from the list first.",
                    Connect::Address => "Type the host's address: four numbers up to 255.",
                });
                None
            }
        }
    }

    fn create(&mut self) -> Option<Action> {
        if self.hosting || self.joining {
            return None;
        }
        let name = self.player_name.text.trim().to_owned();
        let game = self.game_name.text.trim().to_owned();
        if name.is_empty() || game.is_empty() {
            self.say("Type a player name and a game name first.");
            return None;
        }
        Some(Action::Create {
            name,
            game,
            resume: self.resume.clone(),
        })
    }

    /// A click on the rect `name` of the screen (`panel` set when it is in
    /// the top-right panel). Rects of the address and name boxes take the
    /// focus.
    pub fn click(&mut self, name: &str, label: &str, panel: Option<Panel>) -> Option<Action> {
        match (panel, name) {
            (None, "RBtnR001") => {
                // LAN empties the panel (`0x4ef4e0`).
                self.connect = Connect::Lan;
                self.panel = None;
                self.focus = None;
                Some(Action::Refresh)
            }
            (None, "RBtnR002") => {
                self.connect = Connect::Address;
                self.panel = Some(Panel::Join);
                self.focus = Some(Field::Octet(0));
                None
            }
            (None, "RBtnR003") => {
                self.say("GameSpy's service has closed: use LAN or an IP address.");
                None
            }
            (None, "0" | "1" | "2" | "3") => {
                self.connect = Connect::Address;
                self.panel = Some(Panel::Join);
                self.focus = name.parse().ok().map(Field::Octet);
                None
            }
            (None, "createR") => {
                self.panel = Some(Panel::Create);
                self.focus = Some(Field::PlayerName);
                None
            }
            (None, "resumeR") if self.hosting || self.joining => None,
            (None, "resumeR") if self.saves.is_some() => {
                self.saves = None;
                self.resume = None;
                self.say("A new game, then.");
                None
            }
            (None, "resumeR") => Some(Action::ListSaves),
            (None, "ChatMsgR") => {
                self.focus = Some(Field::Chat);
                None
            }
            (None, "SendMsgR") => self.send_chat(),
            (None, _) if label.starts_with("Back") => Some(Action::Back),
            (Some(Panel::Create), "createR") => self.create(),
            (Some(Panel::Create), "launchR") if self.hosting => Some(Action::Launch),
            (Some(Panel::Create), "closeR") => {
                if self.hosting {
                    Some(Action::Back)
                } else {
                    // Back to what the connection shows.
                    self.panel = (self.connect == Connect::Address).then_some(Panel::Join);
                    self.focus = self.panel.map(|_| Field::YourName);
                    None
                }
            }
            (Some(Panel::Join), "joinR") => self.join(),
            (Some(Panel::Join), "refreshR") => {
                self.connect = Connect::Lan;
                Some(Action::Refresh)
            }
            (Some(Panel::Join), _) if label == "CANCEL" => {
                if self.joining {
                    Some(Action::Back)
                } else {
                    self.picked = None;
                    None
                }
            }
            _ => None,
        }
    }

    /// A click on a box's rect, by the field it holds.
    pub fn focus_on(&mut self, field: Field) {
        self.focus = Some(field);
    }

    /// The saved games to choose from (RESUME GAME).
    pub fn show_saves(&mut self, saves: Vec<(String, u32)>) {
        if saves.is_empty() {
            self.say("There are no saved games.");
            return;
        }
        self.say("Pick a saved game, then CREATE GAME to host it.");
        self.saves = Some(saves);
        self.resume = None;
    }

    /// A click on row `i` of the games found (or of the saved games, or,
    /// while hosting, of the players: in a saved game it gives that
    /// player the next empire).
    pub fn pick_game(&mut self, i: usize) -> Option<Action> {
        if self.hosting {
            return self
                .players
                .get(i)
                .and_then(|p| p.empire.as_ref())
                .map(|_| Action::NextEmpire(i));
        }
        if let Some(saves) = &self.saves {
            if let Some((name, _)) = saves.get(i) {
                let name = name.clone();
                self.say(format!(
                    "{name} goes on with as many players as it had. CREATE GAME to host it."
                ));
                self.resume = Some(name);
                self.panel = Some(Panel::Create);
                self.focus = Some(Field::PlayerName);
            }
            return None;
        }
        if i < self.games.len() {
            self.picked = Some(i);
            self.connect = Connect::Lan;
            self.panel = Some(Panel::Join);
        }
        None
    }

    /// What the screen shows.
    pub fn content(&self) -> ScreenContent {
        let mut view = View::default();
        let shown = |f: &TextField, field: Field| f.shown(self.focus == Some(field));
        for (i, o) in self.octets.iter().enumerate() {
            view.texts.insert(i.to_string(), shown(o, Field::Octet(i)));
        }
        view.texts
            .insert("ChatMsgR/@3,4".into(), shown(&self.chat, Field::Chat));
        view.radio.insert(
            "CnTypesR".into(),
            match self.connect {
                Connect::Lan => 0,
                Connect::Address => 1,
            },
        );
        // The master server panel and GameSpy's logo are for a service
        // that has closed.
        view.hide.push("GSpyLgoR".into());
        // CONNECTION sits on a white bar.
        view.dark.push("Header".into());
        let start = self.lines.len().saturating_sub(SHOWN_LINES);
        let mut tables = vec![Table {
            gap: 0,
            rect: MESSAGES,
            columns: vec![0],
            headings: vec![String::new()],
            rows: self.lines[start..]
                .iter()
                .map(|l| vec![l.clone()])
                .collect(),
            clicks: Vec::new(),
        }];
        if self.hosting {
            let saved = self.players.iter().any(|p| p.empire.is_some());
            tables.push(Table {
                gap: 0,
                rect: GAMES,
                columns: vec![0, 380],
                headings: vec!["PLAYER".into(), if saved { "EMPIRE" } else { "" }.into()],
                rows: self
                    .players
                    .iter()
                    .map(|p| vec![p.name.clone(), p.empire.clone().unwrap_or_default()])
                    .collect(),
                clicks: Vec::new(),
            });
        } else if let Some(saves) = &self.saves {
            tables.push(Table {
                gap: 0,
                rect: GAMES,
                columns: vec![0, 700],
                headings: vec!["SAVED GAME".into(), "TURN".into()],
                rows: saves
                    .iter()
                    .map(|(name, turns)| {
                        let mark = if self.resume.as_ref() == Some(name) {
                            "> "
                        } else {
                            ""
                        };
                        // Turns are shown from 1, as the game counts them.
                        vec![format!("{mark}{name}"), (turns + 1).to_string()]
                    })
                    .collect(),
                clicks: Vec::new(),
            });
        } else if self.connect == Connect::Lan {
            tables.push(Table {
                gap: 0,
                rect: GAMES,
                columns: vec![0, 700],
                headings: vec!["GAME".into(), "PLAYERS".into()],
                rows: self
                    .games
                    .iter()
                    .enumerate()
                    .map(|(i, g)| {
                        let mark = if self.picked == Some(i) { "> " } else { "" };
                        vec![format!("{mark}{}", g.name), g.players.clone()]
                    })
                    .collect(),
                clicks: Vec::new(),
            });
        }
        ScreenContent { view, tables }
    }

    /// What the top-right panel shows: its layout and its view; none
    /// while it is empty.
    pub fn panel_content(&self) -> Option<(&'static str, View)> {
        let mut view = View::default();
        Some(match self.panel? {
            Panel::Join => {
                view.texts.insert(JOIN_PANEL.into(), String::new());
                view.texts.insert(
                    "EUINRect@77,9/@4,2".into(),
                    self.your_name.shown(self.focus == Some(Field::YourName)),
                );
                let info = match (self.connect, self.join_address()) {
                    (_, _) if self.joining => "Waiting for the host to start".to_owned(),
                    (Connect::Lan, Some(_)) => self
                        .picked
                        .and_then(|i| self.games.get(i))
                        .map_or(String::new(), |g| g.name.clone()),
                    (Connect::Address, Some(a)) => a,
                    _ => String::new(),
                };
                view.texts.insert("upperRT1@0,0/@0,34".into(), info);
                (JOIN_PANEL, view)
            }
            Panel::Create => {
                view.texts.insert(CREATE_PANEL.into(), String::new());
                view.texts.insert(
                    "EUINRect@88,9/@4,2".into(),
                    self.player_name
                        .shown(self.focus == Some(Field::PlayerName)),
                );
                view.texts.insert(
                    "EUINRect@88,32/@4,2".into(),
                    self.game_name.shown(self.focus == Some(Field::GameName)),
                );
                if !self.hosting {
                    view.hide.push("launchR".into());
                } else {
                    view.hide.push("createR".into());
                }
                (CREATE_PANEL, view)
            }
        })
    }

    /// The box a click at a panel rect's place goes to: the rects the
    /// text boxes sit in, by their place in the panel.
    pub fn panel_field(&self, rect_at: [f32; 2]) -> Option<Field> {
        match (self.panel?, rect_at) {
            (Panel::Join, [x, y]) if x == 77.0 && y == 9.0 => Some(Field::YourName),
            (Panel::Create, [x, y]) if x == 88.0 && y == 9.0 => Some(Field::PlayerName),
            (Panel::Create, [x, y]) if x == 88.0 && y == 32.0 => Some(Field::GameName),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &mut Setup, text: &str) -> Option<Action> {
        let mut last = None;
        for c in text.chars() {
            last = s.key(&Key::Text(c.to_string()));
        }
        last
    }

    #[test]
    fn a_text_box_edits_at_its_cursor() {
        let mut f = TextField::with("helo", 7);
        f.key(&Key::Left);
        f.key(&Key::Text("l".into()));
        assert_eq!((f.text.as_str(), f.cursor), ("hello", 4));
        f.key(&Key::Text("!?x".into()));
        assert_eq!(f.text, "hell!?o");
        f.key(&Key::Home);
        f.key(&Key::Delete);
        f.key(&Key::End);
        f.key(&Key::Backspace);
        assert_eq!(f.text, "ell!?");
        assert_eq!(f.shown(true), "ell!?_");
        assert_eq!(f.shown(false), "ell!?");
        let mut d = TextField {
            max: 3,
            digits: true,
            ..TextField::default()
        };
        d.insert("1a2.34");
        assert_eq!(d.text, "123");
        let mut u = TextField::with("é", 5);
        u.key(&Key::Backspace);
        assert_eq!(u.text, "");
    }

    #[test]
    fn an_address_is_typed_into_four_boxes() {
        let mut s = Setup::new("Ann");
        assert_eq!(s.typed_address(), None);
        // The screen opens on LAN with the panel empty; IP Address shows
        // SELECTED GAME INFO.
        assert_eq!((s.connect, s.panel), (Connect::Lan, None));
        assert!(s.panel_content().is_none());
        assert_eq!(s.click("RBtnR002", "IP Address", None), None);
        assert_eq!(s.panel, Some(Panel::Join));
        typed(&mut s, "192168");
        assert_eq!(s.focus, Some(Field::Octet(2)));
        typed(&mut s, "0.7");
        assert_eq!(s.typed_address(), Some(format!("192.168.0.7:{PORT}")));
        assert_eq!(
            s.key(&Key::Enter),
            Some(Action::Join {
                address: format!("192.168.0.7:{PORT}"),
                name: "Ann".into()
            })
        );
        s.octets[0] = TextField::with("300", 3);
        assert_eq!(s.typed_address(), None);
        assert_eq!(s.key(&Key::Enter), None);
        assert!(s.lines.last().unwrap().contains("four numbers"));
    }

    #[test]
    fn the_last_address_fills_the_boxes_and_is_kept() {
        let s = Setup::new("Ann").with_address("192.168.86.71");
        assert_eq!(s.typed_address(), Some(format!("192.168.86.71:{PORT}")));
        assert_eq!(s.address_kept(), "192.168.86.71");
        // The original's fresh file: empty boxes.
        let s = Setup::new("Ann").with_address("...");
        assert_eq!(s.typed_address(), None);
        assert_eq!(s.address_kept(), "...");
        assert_eq!(
            Setup::new("Ann").with_address("10.0").address_kept(),
            "10.0.."
        );
    }

    #[test]
    fn create_then_launch() {
        let mut s = Setup::new("Ann");
        assert_eq!(s.click("createR", "CREATE GAME", None), None);
        assert_eq!(s.panel, Some(Panel::Create));
        assert_eq!(s.click("launchR", "LAUNCH", Some(Panel::Create)), None);
        assert_eq!(
            s.click("createR", "CREATE", Some(Panel::Create)),
            Some(Action::Create {
                name: "Ann".into(),
                game: "Ann's game".into(),
                resume: None,
            })
        );
        s.hosting = true;
        let (_, view) = s.panel_content().unwrap();
        assert!(view.hide.contains(&"createR".to_owned()));
        assert_eq!(
            s.click("launchR", "LAUNCH", Some(Panel::Create)),
            Some(Action::Launch)
        );
        assert_eq!(
            s.click("closeR", "CANCEL", Some(Panel::Create)),
            Some(Action::Back)
        );
    }

    #[test]
    fn resume_game_lists_the_saves_and_hosts_one() {
        let mut s = Setup::new("Ann");
        assert_eq!(
            s.click("resumeR", "RESUME GAME", None),
            Some(Action::ListSaves)
        );
        s.show_saves(Vec::new());
        assert!(s.saves.is_none());
        assert_eq!(s.lines.last().unwrap(), "There are no saved games.");
        s.show_saves(vec![("Ours".into(), 4), ("Old".into(), 0)]);
        let c = s.content();
        let games = c.tables.iter().find(|t| t.rect == GAMES).unwrap();
        assert_eq!(games.rows[0], ["Ours", "5"]);
        s.pick_game(0);
        assert_eq!(s.resume.as_deref(), Some("Ours"));
        assert_eq!(s.panel, Some(Panel::Create));
        let c = s.content();
        let games = c.tables.iter().find(|t| t.rect == GAMES).unwrap();
        assert_eq!(games.rows[0][0], "> Ours");
        assert_eq!(
            s.click("createR", "CREATE", Some(Panel::Create)),
            Some(Action::Create {
                name: "Ann".into(),
                game: "Ann's game".into(),
                resume: Some("Ours".into()),
            })
        );
        // A second click goes back to a new game.
        assert_eq!(s.click("resumeR", "RESUME GAME", None), None);
        assert!(s.saves.is_none() && s.resume.is_none());
    }

    #[test]
    fn chat_lines_are_sent_and_shown() {
        let mut s = Setup::new("Ann");
        s.click("ChatMsgR", "", None);
        typed(&mut s, "hi all");
        assert_eq!(s.key(&Key::Enter), Some(Action::Say("hi all".into())));
        assert_eq!(s.chat.text, "");
        for i in 0..12 {
            s.say(format!("line {i}"));
        }
        let c = s.content();
        assert_eq!(c.tables[0].rows.len(), SHOWN_LINES);
        assert_eq!(c.tables[0].rows.last().unwrap()[0], "line 11");
    }

    #[test]
    fn games_found_on_the_network_are_picked_to_join() {
        let mut s = Setup::new("Ann");
        assert_eq!(s.click("RBtnR001", "LAN", None), Some(Action::Refresh));
        assert_eq!(s.click("joinR", "REQUEST JOIN", Some(Panel::Join)), None);
        s.games.push(Listed {
            name: "Bo's game".into(),
            address: "10.0.0.2:25790".into(),
            players: "1 of 4".into(),
        });
        s.pick_game(0);
        assert_eq!(s.content().tables[1].rows[0][0], "> Bo's game");
        assert_eq!(
            s.click("joinR", "REQUEST JOIN", Some(Panel::Join)),
            Some(Action::Join {
                address: "10.0.0.2:25790".into(),
                name: "Ann".into()
            })
        );
    }

    #[test]
    fn tab_moves_through_the_boxes() {
        let mut s = Setup::new("Ann");
        s.click("RBtnR002", "IP Address", None);
        let mut seen = Vec::new();
        for _ in 0..6 {
            s.key(&Key::Tab);
            seen.push(s.focus.unwrap());
        }
        assert_eq!(
            seen,
            [
                Field::Octet(1),
                Field::Octet(2),
                Field::Octet(3),
                Field::YourName,
                Field::Chat,
                Field::Octet(0)
            ]
        );
    }

    #[test]
    fn the_host_lists_its_players_and_changes_their_saved_empires() {
        let mut s = Setup::new("Cy");
        s.hosting = true;
        s.players = vec![
            SeatShown {
                name: "Cy".into(),
                empire: Some("Velor".into()),
            },
            SeatShown {
                name: "Di".into(),
                empire: Some("Quan".into()),
            },
        ];
        let games = s.content().tables.remove(1);
        assert_eq!(games.headings, ["PLAYER", "EMPIRE"]);
        assert_eq!(games.rows[1], ["Di", "Quan"]);
        assert_eq!(s.pick_game(1), Some(Action::NextEmpire(1)));
        assert_eq!(s.pick_game(2), None);
        // A new game has no saved empires to give.
        s.players[1].empire = None;
        assert_eq!(s.pick_game(1), None);
    }

    #[test]
    fn a_character_typed_in_is_heard() {
        let mut f = TextField::new(2);
        take_typed();
        f.insert("\u{8}");
        assert!(!take_typed(), "a control character does not go in");
        f.insert("a");
        assert!(take_typed());
        assert!(!take_typed());
        f.insert("bc");
        assert!(take_typed());
        f.insert("d");
        assert!(!take_typed(), "the box is full");
    }
}
