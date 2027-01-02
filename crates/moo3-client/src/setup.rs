//! The MULTI-PLAYER SETUP screen (plan 6.6, `multiPlr` in
//! `MultiPlayerScreen.dat`): how to connect, the names, and creating or
//! joining a game. The window draws it from [`Setup::content`] and passes
//! it clicks and keys; the network work it asks for is the window's.

use crate::main_screen::{ScreenContent, Table};
use crate::screen::View;
use crate::scroll_bar::{Bar, Fit};
use moo3_data::layout::{Layout, Tag};
use moo3_sim::Edition;
use std::path::{Path, PathBuf};

/// The screen's layout.
pub const LAYOUT: &str = "multiPlr";
/// The panel at the top right, by what it is for: a picked game
/// (`upperRT1`) and a new game's parameters (`upperRT2`). The original's
/// `upperRT0`, for an internet service that has closed, is not used.
pub const JOIN_PANEL: &str = "upperRT1";
pub const CREATE_PANEL: &str = "upperRT2";
/// Where the top-right panel goes, in the frame.
pub const PANEL_AT: &str = "GamePrmR";
/// The status and chat lines, and the games found.
pub const MESSAGES: &str = "ChatRect";
pub const GAMES: &str = "GamesRct";
/// The games box's rows: how tall each is, and the box's height and scroll
/// bar thumb.
pub const GAME_ROW: f32 = 20.0;
/// Its scroll bar, on the right.
pub const GAMES_BAR: f32 = 15.0;
/// The box on a player's row with the saved empire they will play.
pub const PLAYER_EMPIRE: &str = "PlyrEmpR";
const GAMES_ROOM: f32 = 210.0;
pub const GAMES_THUMB: &str = "SH000000";
/// How `n` rows fit the games box.
pub fn games_fit(n: usize) -> Fit {
    Fit::even(n, GAME_ROW, GAMES_ROOM).on_track(181.0)
}

/// Whether the screen offers room codes, which need a relay. On hold
/// (cthis, 2026-12-24, plan 9.67): players connect by TCP/IP, so the third
/// button is hidden as the original's closed service would be.
pub const ROOM_CODES: bool = false;
const ROOM_BUTTON: &str = "RBtnR003";
/// The boxes for a room's code and the relay's address, which the port adds
/// beside the third button ([`add_room_boxes`]).
pub const ROOM_BOX: &str = "RoomCode";
pub const RELAY_BOX: &str = "RelayAdr";
/// How many characters of the relay's address its box shows.
const RELAY_SHOWN: usize = 19;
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
    /// Characters that cannot be typed in it (SAVE GAME's box).
    pub refuses: &'static str,
    /// The letters marked with the mouse: from the first to the second, the
    /// cursor's end, whichever is lower (`+0xec`, `+0xee`). Alike is none;
    /// -1 is before the first letter.
    pub mark: (i32, i32),
}

/// Where the cursor stands in the words of a box with the focus: a mark of
/// the port's own, which [`crate::screen`] draws as the original's line.
pub const CARET: char = '\u{E0CA}';
/// Where the marked letters begin and end, in the same way.
pub const MARK_FROM: char = '\u{E0CB}';
pub const MARK_TO: char = '\u{E0CC}';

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

impl Key {
    /// What `text`, the characters Windows makes of a key and the modifiers
    /// down with it, does in a box. The original takes them from `WM_CHAR`
    /// alone (`0x6e5340`): Ctrl and a letter make a control character, of
    /// which backspace, tab and enter (H, I and M) work and the rest show
    /// nothing, and Alt and a letter come as `WM_SYSCHAR`, which it ignores.
    /// AltGr is Ctrl and Alt together, or neither, and types.
    pub fn typed(text: Option<&str>, ctrl: bool, alt: bool) -> Option<Key> {
        let text = text?;
        match text {
            "\u{8}" => return Some(Key::Backspace),
            "\t" => return Some(Key::Tab),
            "\r" | "\n" => return Some(Key::Enter),
            _ => {}
        }
        // Where Ctrl is not in the text (not Windows), and on a Mac, whose
        // Option key types.
        let plain = ctrl == alt || alt && cfg!(target_os = "macos");
        (plain && !text.chars().all(char::is_control)).then(|| Key::Text(text.to_owned()))
    }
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

    /// A box the game itself puts `text` in, whole however long it is: only
    /// typing stops at `max` (`0x730570`; `0x72f720` cuts nothing).
    pub fn holding(text: &str, max: usize) -> TextField {
        let mut f = TextField::with(text, usize::MAX);
        f.max = max;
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
            let refused = self.refuses.contains(c);
            if refused || c.is_control() || (self.digits && !c.is_ascii_digit()) {
                continue;
            }
            // It takes the place of the marked letters.
            self.cut();
            if self.len() >= self.max {
                continue;
            }
            let at = self.byte(self.cursor);
            self.text.insert(at, c);
            self.cursor += 1;
            TYPED_NOW.with(|t| t.set(true));
        }
    }

    /// Puts the cursor `letters` in, as a click there does (`0x72f0a0`).
    pub fn put_cursor(&mut self, letters: usize) {
        self.cursor = letters.min(self.len());
    }

    /// The marked letters.
    pub fn marked(&self) -> Option<std::ops::Range<usize>> {
        let (a, b) = self.mark;
        let at = |i: i32| usize::try_from(i).unwrap_or(0).min(self.len());
        Some(at(a.min(b))..at(a.max(b))).filter(|r| !r.is_empty())
    }

    /// Takes the marked letters out, the cursor to where they were
    /// (`0x730460`); whether there were any.
    fn cut(&mut self) -> bool {
        let marked = self.marked();
        self.mark = (0, 0);
        let Some(r) = marked else { return false };
        let bytes = self.byte(r.start)..self.byte(r.end);
        self.text.replace_range(bytes, "");
        self.cursor = r.start;
        true
    }

    /// The left button goes down `letters` in: the cursor goes there, and
    /// what is marked from here on begins there (`0x72f0a0`).
    pub fn press(&mut self, letters: usize) {
        self.put_cursor(letters);
        let at = self.cursor as i32;
        self.mark = (at, at);
    }

    /// The pointer is `letters` in with the button held, or `None` left of
    /// the box: the mark's end and the cursor go with it (`0x72f260`).
    /// Whether anything changed.
    pub fn drag(&mut self, letters: Option<usize>) -> bool {
        let before = (self.cursor, self.mark);
        if !self.text.is_empty() {
            self.put_cursor(letters.unwrap_or(0));
            self.mark.1 = letters.map_or(-1, |_| self.cursor as i32);
        }
        before != (self.cursor, self.mark)
    }

    /// A double click: marks the word at the cursor, with the blank before
    /// it (`0x72f430`).
    pub fn mark_word(&mut self) {
        let letters: Vec<char> = self.text.chars().collect();
        let blank = |i: &usize| letters[*i] == ' ';
        // At the end of the words the last one, else the letter at the
        // cursor counts too.
        let back = if self.cursor == letters.len() {
            self.cursor
        } else {
            self.cursor + 1
        };
        let from = (0..back).rev().find(blank).map_or(-1, |i| i as i32);
        let to = (self.cursor..letters.len()).find(blank);
        self.mark = (from, to.unwrap_or(letters.len()) as i32);
    }

    /// A third click: marks everything.
    pub fn mark_all(&mut self) {
        self.mark = (-1, self.len() as i32);
    }

    /// The box comes up, or is gone to, with everything marked and the cursor at
    /// the end, so that typing takes its place. The original means to and marks
    /// nothing (`0x72f850`, original bug 200): 1.3 does.
    pub fn whole(mut self) -> TextField {
        self.cursor = self.len();
        self.mark_all();
        self
    }

    /// Edit with `key`; whether it was an editing key.
    pub fn key(&mut self, key: &Key) -> bool {
        match key {
            Key::Text(s) => self.insert(s),
            Key::Backspace | Key::Delete if self.cut() => {}
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                let at = self.byte(self.cursor);
                self.text.remove(at);
            }
            Key::Delete if self.cursor < self.len() => {
                let at = self.byte(self.cursor);
                self.text.remove(at);
            }
            // Marked letters are let go, the cursor after the first of them
            // or after the last.
            Key::Left => match self.marked() {
                Some(_) => self.put_cursor((self.mark.0.min(self.mark.1) + 1) as usize),
                None => self.cursor = self.cursor.saturating_sub(1),
            },
            Key::Right => match self.marked() {
                Some(r) => self.cursor = r.end,
                None => self.cursor = (self.cursor + 1).min(self.len()),
            },
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.len(),
            Key::Backspace | Key::Delete => {}
            Key::Tab | Key::Enter => return false,
        }
        self.mark = (0, 0);
        true
    }

    /// The words as drawn: with [`CARET`] at the cursor when the box has the
    /// focus, and then the marked letters between [`MARK_FROM`] and [`MARK_TO`].
    pub fn shown(&self, focused: bool) -> String {
        let marked = self.marked().filter(|_| focused);
        let mut out = String::with_capacity(self.text.len() + 9);
        for (i, c) in self.text.chars().map(Some).chain([None]).enumerate() {
            if focused && i == self.cursor {
                out.push(CARET);
            }
            if marked.as_ref().is_some_and(|r| r.start == i) {
                out.push(MARK_FROM);
            }
            if marked.as_ref().is_some_and(|r| r.end == i) {
                out.push(MARK_TO);
            }
            out.extend(c);
        }
        out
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

/// Puts the room code's and the relay's boxes into the screen's layout,
/// beside the third button: copies of the address box and of its first
/// number's text.
pub fn add_room_boxes(layout: &mut Layout) -> Option<()> {
    let tag = |s: &str| {
        let mut t = [0; 8];
        for (to, from) in t.iter_mut().zip(s.bytes()) {
            *to = from;
        }
        Tag(t)
    };
    let find = |l: &Layout, name: &str| l.nodes.iter().find(|n| n.name.text() == name).cloned();
    let group = find(layout, "CnTypesR")?;
    let words = find(layout, "0")?.id;
    let frame = layout
        .children(&group)
        .iter()
        .find(|n| n.position() == Some([84.0, 25.0]))?
        .id;
    for (name, x, wide) in [(ROOM_BOX, 84.0, 66.0), (RELAY_BOX, 154.0, 148.0)] {
        let empty = tag("");
        let into = layout.copy_rect(frame, group.id, empty, [x, 48.0], [wide, 20.0])?;
        layout.copy_rect(words, into, tag(name), [5.0, 4.0], [wide - 8.0, 14.0])?;
    }
    Some(())
}

/// How to find the other machines (`CnTypesR`'s buttons). The third was
/// for an internet service that has closed; the port has room codes there
/// (plan 9.66).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connect {
    Lan,
    Address,
    /// A room on a relay, by its code.
    Room,
}

/// The boxes, in the order Tab moves through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Octet(usize),
    RoomCode,
    Relay,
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
    /// It is being played: only someone who dropped out of it can join.
    pub playing: bool,
}

/// A player in the hosted game, as the original's player list shows
/// them (`0x4f0d30`, in the AVAILABLE GAMES box): the name, and in a
/// saved game the empire they will play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatShown {
    pub name: String,
    pub empire: Option<String>,
    /// The saved game's people's empires, of which `empire` is the
    /// `person`-th.
    pub empires: Vec<String>,
    pub person: usize,
}

/// What the screen asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Host a game named `game` as `name`; with `resume`, the saved game
    /// in that file goes on. With `relay`, players come in by a room on it.
    Create {
        name: String,
        game: String,
        resume: Option<PathBuf>,
        relay: Option<String>,
    },
    /// Open the LOAD GAME panel (RESUME GAME, `0x4f1510`): what is loaded
    /// there comes back by [`Setup::resume_save`].
    OpenSaves,
    /// Start the hosted game with whoever has joined.
    Launch,
    /// Join the game at `address` as `name`.
    Join { address: String, name: String },
    /// Join the game in the room `code` of `relay` as `name`.
    JoinRoom {
        relay: String,
        code: String,
        name: String,
    },
    /// Send a chat line.
    Say(String),
    /// Give the `player`-th player (the host first) the empire of the saved
    /// game's `person`-th person.
    Empire { player: usize, person: usize },
    /// Search the local network at once (REFRESH SERVERS in 1.3).
    Refresh,
    /// Leave the screen (or the game being set up).
    Back,
}

/// The first address in `words`, four numbers up to 255 with points between, and
/// the port after it if there is one.
fn address_in(words: &str) -> Option<([u8; 4], Option<u16>)> {
    words.split_whitespace().find_map(|w| {
        let w = w.trim_matches(|c: char| !c.is_ascii_digit());
        let (address, port) = match w.split_once(':') {
            Some((a, p)) => (a, Some(p.parse().ok()?)),
            None => (w, None),
        };
        let parts: Option<Vec<u8>> = address.split('.').map(|n| n.parse().ok()).collect();
        Some((parts?.try_into().ok()?, port))
    })
}

/// `word` and a number from 0 to 9999, from the clock: what the original calls
/// a player with no `defaultNetworkName` (`Name`, `0x4f15e0`) and a new network
/// game (`GAME`, `0x4ef840`).
pub fn numbered(word: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let n = now.map_or(0, |d| d.subsec_micros() % 10_000);
    format!("{word}{n}")
}

/// The saved game LOAD GAME gave to go on with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resumed {
    pub path: PathBuf,
    /// Its network game's name; empty for a single-player game.
    pub game: String,
}

/// The screen's state.
#[derive(Debug, Clone)]
pub struct Setup {
    /// The version picked on the main menu: the screen's own faults are mended
    /// in 1.3 (plan 10.44).
    edition: Edition,
    /// REFRESH SERVERS was pressed and its search has not ended.
    pub refreshing: bool,
    pub connect: Connect,
    pub octets: [TextField; 4],
    pub room_code: TextField,
    pub relay: TextField,
    /// The name the player last used (`0x97a0b4`, `defaultNetworkName`):
    /// each panel opens with it, and what was typed there before is gone.
    pub name: String,
    pub your_name: TextField,
    pub player_name: TextField,
    pub game_name: TextField,
    pub chat: TextField,
    /// The top-right panel, or none: the original opens on LAN with the
    /// panel empty (`0x4f19e0`), shows SELECTED GAME INFO (`upperRT1`)
    /// once IP Address is picked (`0x4efeb0`) or a game is, and the
    /// create panel (`upperRT2`) after CREATE GAME.
    pub panel: Option<Panel>,
    /// SELECTED GAME INFO is about the game picked in the list, and REQUEST
    /// JOIN joins that (`0x4f0160`), whatever the radio says; else the
    /// address typed (`0x4efeb0`).
    for_picked: bool,
    /// CREATE GAME and RESUME GAME are grey: from picking IP Address
    /// (`0x4efeb0`) until LAN or a panel's CANCEL (`0x4ef4e0`).
    no_hosting: bool,
    pub focus: Option<Field>,
    /// Status and chat lines, oldest first.
    pub lines: Vec<String>,
    /// Games found on the network, and the one picked.
    pub games: Vec<Listed>,
    pub picked: Option<usize>,
    /// The first row the games box shows.
    pub games_bar: Bar,
    /// The saved game CREATE hosts again, if one was loaded.
    pub resume: Option<Resumed>,
    /// A game is being hosted or joined: the buttons that start one are
    /// off, and LAUNCH is on for the host.
    pub hosting: bool,
    pub joining: bool,
    /// The hosted game's players, listed in the games box while hosting.
    pub players: Vec<SeatShown>,
}

/// How long a room's code is.
const ROOM_CODE: usize = 6;
/// The most characters in the players' and the game's names, and in a chat
/// line (their `SRTXTEDT`).
pub const NAME_CHARS: usize = 31;
pub const CHAT_CHARS: usize = 255;
/// The lines shown at once.
pub const SHOWN_LINES: usize = 8;

impl Setup {
    /// The screen for the player `name`.
    pub fn new(name: &str) -> Setup {
        let octet = || TextField {
            max: 3,
            digits: true,
            ..TextField::default()
        };
        Setup {
            edition: Edition::Original,
            refreshing: false,
            connect: Connect::Lan,
            octets: [octet(), octet(), octet(), octet()],
            room_code: TextField::new(ROOM_CODE),
            relay: TextField::new(255),
            name: name.to_owned(),
            your_name: TextField::with(name, NAME_CHARS),
            player_name: TextField::with(name, NAME_CHARS),
            game_name: TextField::new(NAME_CHARS),
            chat: TextField::new(CHAT_CHARS),
            panel: None,
            for_picked: false,
            no_hosting: false,
            focus: None,
            lines: Vec::new(),
            games: Vec::new(),
            picked: None,
            games_bar: Bar::default(),
            resume: None,
            hosting: false,
            joining: false,
            players: Vec::new(),
        }
    }

    /// The screen as the version `edition` has it.
    pub fn by(mut self, edition: Edition) -> Setup {
        self.edition = edition;
        self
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

    /// The relay's box filled with the one last used.
    pub fn with_relay(mut self, relay: &str) -> Setup {
        self.relay = TextField::with(relay, self.relay.max);
        self
    }

    /// The game `game` is hosted at `at`: what the host does next, and the
    /// ports the others need open: the search of the local network has its own.
    pub fn hosted(&mut self, game: &str, at: &str, port: u16) {
        self.hosting = true;
        self.say(format!("Hosting {game} on {at}."));
        self.say("Press LAUNCH when everyone has joined.");
        if self.connect == Connect::Lan {
            self.say(format!(
                "For LAN players, let TCP port {port} and UDP port {PORT} (the search for games) through your firewall."
            ));
        }
        self.say(format!(
            "For internet players, open TCP port {port} on your router and firewall. If you leave, the next host needs it open too."
        ));
    }

    /// The hosted game's room is open: its code goes in the box, to pass on.
    pub fn room_open(&mut self, code: &str) {
        self.room_code = TextField::with(code, ROOM_CODE);
        self.say(format!(
            "Room {code} is open. Give the others this code and the relay's address."
        ));
        self.say("Press LAUNCH when everyone has joined.");
    }

    /// The game hosted or joined is left, and the panel goes, as with every
    /// CANCEL.
    pub fn left_game(&mut self) {
        self.hosting = false;
        self.joining = false;
        self.refreshing = false;
        self.forget_save();
        self.close_panel();
        self.say("Left the game.");
    }

    /// No saved game goes on: CANCEL and each choice of the radio empty the
    /// save's name, so that CREATE GAME makes a new game (`0x4ef4e0`).
    fn forget_save(&mut self) {
        self.resume = None;
    }

    /// GAME PARAMETERS opens (`0x4ef840`), with the name last used, and the
    /// saved game's or a new number for the game's. The cursor is in no box.
    fn open_create(&mut self) {
        let saved = self.resume.as_ref().map(|r| r.game.clone());
        let game = saved.filter(|g| !g.is_empty());
        self.game_name = TextField::with(&game.unwrap_or_else(|| numbered("GAME")), NAME_CHARS);
        self.player_name = TextField::with(&self.name, NAME_CHARS);
        self.panel = Some(Panel::Create);
        self.focus = None;
    }

    /// SELECTED GAME INFO opens, about the game picked in the list or the
    /// address typed (`0x4f0160`, `0x4efeb0`).
    fn open_join(&mut self, for_picked: bool) {
        self.your_name = TextField::with(&self.name, NAME_CHARS);
        self.panel = Some(Panel::Join);
        self.for_picked = for_picked;
        self.focus = None;
    }

    /// LOAD GAME gave the save `path` (`0x4f1da0`), of the network game `game`
    /// (empty for none) whose first empire is `name`: CREATE hosts it. The
    /// player goes by that name from here on (`0x4b1b11`), whoever's it was,
    /// unless it is empty, as in a 1.3 game.
    pub fn resume_save(&mut self, path: &Path, game: &str, name: &str) {
        self.resume = Some(Resumed {
            path: path.to_owned(),
            game: game.to_owned(),
        });
        if !name.trim().is_empty() {
            self.name = name.trim().to_owned();
        }
        self.open_create();
    }

    /// The top-right panel goes, and a game can be hosted again (`0x4ef4e0`).
    /// The way into a room stays (the port's own).
    fn close_panel(&mut self) {
        self.panel = (self.connect == Connect::Room).then_some(Panel::Join);
        self.focus = self.panel.map(|_| Field::YourName);
        self.no_hosting = false;
    }

    /// The games a search found just now. The list is filled while LAN is
    /// chosen and otherwise stays as it was (`0x4ef0e0`). A game keeps its
    /// row, and the one picked stays picked. Whether anything changed. What
    /// REFRESH SERVERS asked for is taken whatever is chosen, and told.
    pub fn found(&mut self, now: Vec<Listed>) -> bool {
        let asked = std::mem::take(&mut self.refreshing);
        if asked {
            self.say(match now.len() {
                0 => "No game was found on the local network. One elsewhere is joined by its address."
                    .to_owned(),
                1 => "1 game was found on the local network.".to_owned(),
                n => format!("{n} games were found on the local network."),
            });
        }
        (asked || self.connect == Connect::Lan) && self.list(now) || asked
    }

    /// The search REFRESH SERVERS asked for could not be made. Whether one was
    /// asked for.
    pub fn not_searched(&mut self) -> bool {
        let asked = std::mem::take(&mut self.refreshing);
        if asked {
            self.say("The local network could not be searched.");
        }
        asked
    }

    fn list(&mut self, mut now: Vec<Listed>) -> bool {
        let place = |g: &Listed| {
            let old = self.games.iter().position(|o| o.address == g.address);
            old.unwrap_or(usize::MAX)
        };
        now.sort_by_key(place);
        if now == self.games {
            return false;
        }
        let picked = self.picked.and_then(|i| self.games.get(i));
        self.picked = picked.and_then(|p| now.iter().position(|g| g.address == p.address));
        self.games = now;
        // The panel about a game that is gone goes with it (`0x4f08d0`).
        if self.panel == Some(Panel::Join) && self.for_picked && self.picked.is_none() {
            self.close_panel();
        }
        true
    }

    /// Whether the screen looks for games: until one is hosted or joined
    /// (`0x4a86d0`, state 2).
    pub fn searching(&self) -> bool {
        !(self.hosting || self.joining)
    }

    /// Add a status or chat line.
    pub fn say(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    pub fn field(&mut self, f: Field) -> &mut TextField {
        match f {
            Field::Octet(i) => &mut self.octets[i.min(3)],
            Field::RoomCode => &mut self.room_code,
            Field::Relay => &mut self.relay,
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
        if self.connect == Connect::Room {
            None
        } else if self.for_picked {
            self.picked_game().map(|g| g.address.clone())
        } else {
            self.typed_address()
        }
    }

    fn picked_game(&self) -> Option<&Listed> {
        self.picked.and_then(|i| self.games.get(i))
    }

    /// The box Tab goes to from `focus`: the next one of the same group,
    /// round and round (`0x730570` looks among the rects beside its own). The
    /// address's four are a group, and the names of GAME PARAMETERS.
    fn after(focus: Field) -> Field {
        match focus {
            Field::Octet(i) => Field::Octet((i + 1) % 4),
            Field::RoomCode => Field::Relay,
            Field::Relay => Field::RoomCode,
            Field::PlayerName => Field::GameName,
            Field::GameName => Field::PlayerName,
            Field::YourName | Field::Chat => focus,
        }
    }

    /// A key from the keyboard: it edits the box with the focus; Tab moves
    /// on, and nothing else does: a point, or a digit in a full address box, is
    /// lost. Enter sends a chat line and does nothing in the other boxes,
    /// which have no routine for it (`+0x14c`, `0x72f5f0`).
    pub fn key(&mut self, key: &Key) -> Option<Action> {
        let focus = self.focus?;
        // The code of an open room is there to read, not to change.
        if matches!(focus, Field::RoomCode | Field::Relay)
            && (self.hosting || self.joining)
            && matches!(key, Key::Text(_) | Key::Backspace | Key::Delete)
        {
            return None;
        }
        if let (Field::Octet(i), false) = (focus, self.edition.is_original()) {
            if self.address_key(i, key) {
                return None;
            }
        }
        // Codes are in capitals.
        let upper = match (focus, key) {
            (Field::RoomCode, Key::Text(t)) => Some(Key::Text(t.trim().to_ascii_uppercase())),
            _ => None,
        };
        if self.field(focus).key(upper.as_ref().unwrap_or(key)) {
            return None;
        }
        match (key, focus) {
            (Key::Tab, _) => {
                self.focus = Some(Self::after(focus));
                None
            }
            (Key::Enter, Field::Chat) => self.send_chat(),
            (Key::Enter, Field::RoomCode | Field::Relay) => self.join(),
            _ => None,
        }
    }

    /// Goes to the `i`-th address box, all of it marked (1.3).
    fn enter_octet(&mut self, i: usize) {
        self.focus = Some(Field::Octet(i));
        self.octets[i] = std::mem::take(&mut self.octets[i]).whole();
    }

    /// A key in the `i`-th address box in 1.3, where an address is typed in one
    /// go: a point goes on to the next box, as does a digit too many, which
    /// lands there; Backspace in an empty box goes back. Whether it was such a
    /// key; the others do as in any box.
    fn address_key(&mut self, mut i: usize, key: &Key) -> bool {
        match key {
            Key::Text(s) => {
                for c in s.chars() {
                    let o = &self.octets[i];
                    // Some number pads have a comma.
                    let point = matches!(c, '.' | ',') && !o.text.is_empty();
                    let full = c.is_ascii_digit() && o.len() >= o.max;
                    // A box just gone to has had nothing typed in it yet.
                    if (point || full) && o.marked().is_none() && i < 3 {
                        i += 1;
                        self.enter_octet(i);
                    }
                    self.octets[i].insert(c.encode_utf8(&mut [0; 4]));
                }
            }
            Key::Backspace if i > 0 && self.octets[i].text.is_empty() => {
                self.focus = Some(Field::Octet(i - 1));
                let o = &mut self.octets[i - 1];
                o.press(o.len());
            }
            Key::Tab => self.enter_octet((i + 1) % 4),
            _ => return false,
        }
        true
    }

    /// A click gave the focus to a box that was not `before`'s: an address box is
    /// then marked whole in 1.3, and the click puts no cursor. Whether it is so.
    pub fn clicked_into(&mut self, before: Option<Field>) -> bool {
        match self.focus {
            Some(Field::Octet(i)) if !self.edition.is_original() && self.focus != before => {
                self.enter_octet(i);
                true
            }
            _ => false,
        }
    }

    /// Whether the keys to paste do anything: in 1.3, in the address boxes, and
    /// where IP Address is chosen and no box is in use.
    pub fn takes_paste(&self) -> bool {
        let typing = self.panel == Some(Panel::Join) && !self.for_picked && !self.joining;
        !self.edition.is_original()
            && match self.focus {
                Some(f) => matches!(f, Field::Octet(_)),
                None => self.connect == Connect::Address && typing,
            }
    }

    /// Pastes `copied`, the clipboard's words: the first address in them fills
    /// the four boxes.
    pub fn paste(&mut self, copied: &str) {
        let Some((address, port)) = address_in(copied) else {
            self.say(
                "There is no address in what you copied: four numbers up to 255, such as 192.168.1.20.",
            );
            return;
        };
        for (o, n) in self.octets.iter_mut().zip(address) {
            *o = TextField {
                digits: true,
                ..TextField::with(&n.to_string(), o.max)
            };
        }
        self.focus = Some(Field::Octet(3));
        if let Some(port) = port.filter(|p| *p != PORT) {
            self.say(format!(
                "Games are joined at port {PORT} here: the port you copied, {port}, is left out."
            ));
        }
    }

    /// Whether SEND MESSAGE works: it starts grey, and lights while the box
    /// holds more than blanks and there is a game to send to (`0x4eee30`,
    /// the network's `+0x12d0`). Enter presses it (`0x4eeee0`).
    fn can_send(&self) -> bool {
        (self.hosting || self.joining) && !self.chat.text.trim().is_empty()
    }

    fn send_chat(&mut self) -> Option<Action> {
        if !self.can_send() {
            return None;
        }
        let text = std::mem::take(&mut self.chat.text);
        self.chat.cursor = 0;
        Some(Action::Say(text.trim().to_owned()))
    }

    fn join(&mut self) -> Option<Action> {
        if self.hosting || self.joining {
            return None;
        }
        let name = self.your_name.text.trim().to_owned();
        if self.connect == Connect::Room {
            let relay = self.relay.text.trim().to_owned();
            let code = self.room_code.text.trim().to_owned();
            if code.len() != ROOM_CODE {
                self.say("Type the room's code: six letters and numbers.");
            } else if relay.is_empty() {
                self.say("Type the relay's address beside the code.");
            } else if name.is_empty() {
                self.say("Type your name first.");
            } else {
                self.name.clone_from(&name);
                return Some(Action::JoinRoom { relay, code, name });
            }
            return None;
        }
        match self.join_address() {
            Some(address) if !name.is_empty() => {
                self.name.clone_from(&name);
                Some(Action::Join { address, name })
            }
            Some(_) => {
                self.say("Type your name first.");
                None
            }
            None => {
                self.say(if self.for_picked {
                    "Pick a game from the list first."
                } else {
                    "Type the host's address: four numbers up to 255."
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
        let relay = (self.connect == Connect::Room).then(|| self.relay.text.trim().to_owned());
        if relay.as_ref().is_some_and(String::is_empty) {
            self.say("Type the relay's address first, beside the room's code.");
            return None;
        }
        self.name.clone_from(&name);
        Some(Action::Create {
            name,
            game,
            resume: self.resume.as_ref().map(|r| r.path.clone()),
            relay,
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
                self.forget_save();
                self.close_panel();
                None
            }
            (None, "RBtnR002") => {
                self.connect = Connect::Address;
                self.forget_save();
                self.open_join(false);
                self.no_hosting = true;
                if !self.edition.is_original() {
                    self.enter_octet(0);
                }
                None
            }
            // Typing an address does not choose IP Address.
            (None, "0" | "1" | "2" | "3") => {
                self.focus = name.parse().ok().map(Field::Octet);
                None
            }
            (None, ROOM_BUTTON | ROOM_BOX | RELAY_BOX) if ROOM_CODES => {
                // While a game is hosted or joined the way in stays.
                if !(self.hosting || self.joining) {
                    self.connect = Connect::Room;
                    self.panel = Some(Panel::Join);
                }
                self.focus = Some(if name == RELAY_BOX {
                    Field::Relay
                } else {
                    Field::RoomCode
                });
                None
            }
            (None, "createR" | "resumeR") if self.no_hosting || self.hosting => None,
            (None, "createR") => {
                self.open_create();
                None
            }
            (None, "resumeR") if self.hosting || self.joining => None,
            (None, "resumeR") => Some(Action::OpenSaves),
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
                    self.forget_save();
                    self.close_panel();
                    None
                }
            }
            (Some(Panel::Join), "joinR") => self.join(),
            // It only ever did something for GameSpy (`0x4ef490`): the list
            // of the local network renews itself.
            (Some(Panel::Join), "refreshR")
                if self.edition.is_original() || self.refreshing || !self.searching() =>
            {
                None
            }
            (Some(Panel::Join), "refreshR") => {
                self.refreshing = true;
                self.say("Looking for games on the local network ...");
                Some(Action::Refresh)
            }
            (Some(Panel::Join), _) if label == "CANCEL" => {
                if self.joining {
                    Some(Action::Back)
                } else {
                    self.forget_save();
                    self.close_panel();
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

    /// A click on row `i` of the games found.
    /// While hosting the rows are the players, whose empire boxes open
    /// lists of their own.
    pub fn pick_game(&mut self, i: usize) -> Option<Action> {
        if self.hosting {
            return None;
        }
        if i < self.games.len() {
            self.picked = Some(i);
            self.open_join(true);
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
        view.texts
            .insert(ROOM_BOX.into(), shown(&self.room_code, Field::RoomCode));
        // The end of a long address, where it is typed.
        let relay = match (self.relay.text.is_empty(), self.focus) {
            (true, Some(Field::Relay)) | (false, _) => shown(&self.relay, Field::Relay),
            (true, _) => "relay's address".to_owned(),
        };
        let skip = relay.chars().count().saturating_sub(RELAY_SHOWN);
        view.texts
            .insert(RELAY_BOX.into(), relay.chars().skip(skip).collect());
        if ROOM_CODES {
            view.texts.insert(ROOM_BUTTON.into(), "Room code".into());
        } else {
            view.hide.push(ROOM_BUTTON.into());
        }
        view.radio.insert(
            "CnTypesR".into(),
            match self.connect {
                Connect::Lan => 0,
                Connect::Address => 1,
                Connect::Room => 2,
            },
        );
        if !self.can_send() {
            view.buttons.insert("SendMsgR".into(), 3);
        }
        // Greyed too once a game is made (`0x4f0420`).
        if self.no_hosting || self.hosting {
            view.buttons.insert("createR".into(), 3);
            view.buttons.insert("resumeR".into(), 3);
        }
        // The logo is for an internet service that has closed.
        view.hide.push("GSpyLgoR".into());
        // CONNECTION sits on a white bar.
        view.dark.push("Header".into());
        let start = self.lines.len().saturating_sub(SHOWN_LINES);
        let tables = vec![Table {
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
        let fit = games_fit(self.rows().len());
        if !fit.fits() {
            // Its own only: the message box's bar has the same name.
            let thumb = format!("{GAMES}/{GAMES_THUMB}");
            view.thumbs.insert(thumb, self.games_bar.thumb(fit));
        }
        ScreenContent { view, tables }
    }

    /// The games box's rows, each its template (in the same file) and what
    /// it shows: while hosting the players, the host first (`0x4f0d30`);
    /// else the games found (`0x4f08d0`).
    pub fn rows(&self) -> Vec<(&'static str, View)> {
        let row = |words: String, lit: bool| {
            let mut v = View::default();
            v.texts.insert("name".into(), words);
            if lit {
                v.tiles.insert("txtEntry".into(), "c4white_semi".into());
            }
            v
        };
        if self.hosting {
            let player = |(i, p): (usize, &SeatShown)| {
                let mut v = row(p.name.clone(), false);
                // Players come in at once: each guest is accepted
                // (`0x4efbf0`), and there is nothing to answer.
                if i > 0 {
                    v.pictures.insert("iconRect".into(), "icon_accept".into());
                }
                v.hide
                    .extend(["EUINRect@254,2".into(), "EUINRect@272,2".into()]);
                match &p.empire {
                    Some(empire) => {
                        v.texts.insert(PLAYER_EMPIRE.into(), empire.clone());
                    }
                    None => v.hide.push(PLAYER_EMPIRE.into()),
                }
                ("txtSrvEn", v)
            };
            return self.players.iter().enumerate().map(player).collect();
        }
        let game = |(i, g): (usize, &Listed)| {
            let state = if g.playing { ", in play" } else { "" };
            let words = format!("{} ({}{state})", g.name, g.players);
            ("txtGmEnt", row(words, self.picked == Some(i)))
        };
        self.games.iter().enumerate().map(game).collect()
    }

    /// The wheel over the games box, as `by` presses of its bar's arrow.
    pub fn games_wheel(&mut self, by: isize) {
        let fit = games_fit(self.rows().len());
        self.games_bar = self.games_bar.step(by, fit);
    }

    /// A click `at` in the games box, `size` big: its bar scrolls it, and
    /// a row is picked.
    pub fn games_click(&mut self, at: [f32; 2], size: [f32; 2]) -> Option<Action> {
        let fit = games_fit(self.rows().len());
        if at[0] >= size[0] - GAMES_BAR {
            self.games_bar = self.games_bar.press(at[1], fit);
            return None;
        }
        self.pick_game(((at[1] + self.games_bar.above(fit)) / GAME_ROW) as usize)
    }

    /// What the top-right panel shows: its layout and its view; none
    /// while it is empty.
    pub fn panel_content(&self) -> Option<(&'static str, View)> {
        let mut view = View::default();
        Some(match self.panel? {
            Panel::Join => {
                view.texts.insert(
                    "EUINRect@77,9/@4,2".into(),
                    self.your_name.shown(self.focus == Some(Field::YourName)),
                );
                let info = if self.joining {
                    "Waiting for the host to start".to_owned()
                } else if self.connect == Connect::Room && !self.room_code.text.is_empty() {
                    format!("Room {}", self.room_code.text)
                } else if self.for_picked {
                    self.picked_game().map_or(String::new(), |g| g.name.clone())
                } else {
                    self.join_address().unwrap_or_default()
                };
                view.texts.insert("upperRT1@0,0/@0,34".into(), info);
                if !self.edition.is_original() && !self.searching() {
                    view.buttons.insert("refreshR".into(), 3);
                }
                (JOIN_PANEL, view)
            }
            Panel::Create => {
                view.texts.insert(
                    "EUINRect@88,9/@4,2".into(),
                    self.player_name
                        .shown(self.focus == Some(Field::PlayerName)),
                );
                view.texts.insert(
                    "EUINRect@88,32/@4,2".into(),
                    self.game_name.shown(self.focus == Some(Field::GameName)),
                );
                // LAUNCH is greyed until CREATE is pressed (`0x4ef840`),
                // and CREATE from then on (`0x4f0420`).
                let grey = if self.hosting { "createR" } else { "launchR" };
                view.buttons.insert(grey.into(), 3);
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
    fn ctrl_or_alt_with_a_letter_types_nothing_but_altgr_does() {
        let text = |s: &str| Some(Key::Text(s.into()));
        assert_eq!(Key::typed(Some("a"), false, false), text("a"));
        // Ctrl+A as Windows and as the others say it, and Alt+A.
        assert_eq!(Key::typed(Some("\u{1}"), true, false), None);
        assert_eq!(Key::typed(Some("a"), true, false), None);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(Key::typed(Some("a"), false, true), None);
        // AltGr+Q on a German keyboard, told as both keys or as neither.
        assert_eq!(Key::typed(Some("@"), true, true), text("@"));
        assert_eq!(Key::typed(Some("@"), false, false), text("@"));
        assert_eq!(Key::typed(Some("\u{8}"), true, false), Some(Key::Backspace));
        assert_eq!(Key::typed(None, true, true), None);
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
        assert_eq!(f.shown(true), format!("ell!?{CARET}"));
        f.put_cursor(1);
        assert_eq!(f.shown(true), format!("e{CARET}ll!?"));
        f.put_cursor(9);
        assert_eq!(f.cursor, 5);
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

    /// What the mouse marks (`0x72f0a0`, `0x72f260`, `0x72f430`), and what
    /// the keys do with it (`0x730570`).
    #[test]
    fn letters_are_marked_with_the_mouse() {
        let named = |cursor: usize| {
            let mut f = TextField::with("Red Sun Rising", 14);
            f.press(cursor);
            f
        };
        let marked = |f: &TextField| f.marked().map(|r| f.text[r].to_owned());
        let mut f = named(4);
        assert_eq!((f.cursor, marked(&f)), (4, None));
        // Dragged right, then left past the box's edge.
        assert!(f.drag(Some(7)) && !f.drag(Some(7)));
        assert_eq!((f.cursor, marked(&f)), (7, Some("Sun".into())));
        let shown = format!("Red {MARK_FROM}Sun{CARET}{MARK_TO} Rising");
        assert_eq!(f.shown(true), shown);
        let mut left = f.clone();
        left.drag(None);
        assert_eq!((left.cursor, marked(&left)), (0, Some("Red ".into())));
        // Typing takes their place, though the box was full.
        let mut typed = f.clone();
        typed.key(&Key::Text("Moon".into()));
        assert_eq!((typed.text.as_str(), typed.cursor), ("Red Moo Rising", 7));
        for key in [Key::Backspace, Key::Delete] {
            let mut cut = f.clone();
            cut.key(&key);
            assert_eq!((cut.text.as_str(), cut.cursor), ("Red  Rising", 4));
            assert_eq!(marked(&cut), None);
        }
        // The other keys let them go.
        for (key, at) in [
            (Key::Left, 5),
            (Key::Right, 7),
            (Key::Home, 0),
            (Key::End, 14),
        ] {
            let mut moved = f.clone();
            moved.key(&key);
            assert_eq!((moved.cursor, marked(&moved)), (at, None), "{key:?}");
        }
        // A double click takes the word and the blank before it, a third
        // everything.
        for (at, word) in [(0, "Red"), (2, "Red"), (5, " Sun"), (14, " Rising")] {
            let mut f = named(at);
            f.mark_word();
            assert_eq!(marked(&f).as_deref(), Some(word), "{at}");
        }
        f.mark_all();
        assert_eq!(marked(&f).as_deref(), Some("Red Sun Rising"));
        f.key(&Key::Text("x".into()));
        assert_eq!(f.text, "x");
    }

    /// As watched in the original: a point or a digit too many is lost, and
    /// Tab goes round the four boxes.
    #[test]
    fn an_address_is_typed_box_by_box() {
        let mut s = Setup::new("Ann");
        assert_eq!(s.typed_address(), None);
        // The screen opens on LAN with the panel empty; IP Address shows
        // SELECTED GAME INFO, and no box has the focus.
        assert_eq!((s.connect, s.panel), (Connect::Lan, None));
        assert!(s.panel_content().is_none());
        assert_eq!(s.click("RBtnR002", "IP Address", None), None);
        assert_eq!((s.panel, s.focus), (Some(Panel::Join), None));
        s.click("0", "", None);
        for part in ["192", "168", "0", "7"] {
            typed(&mut s, part);
            s.key(&Key::Tab);
        }
        assert_eq!(s.focus, Some(Field::Octet(0)));
        let join = Some(Action::Join {
            address: format!("192.168.0.7:{PORT}"),
            name: "Ann".into(),
        });
        assert_eq!(s.key(&Key::Enter), None, "Enter does nothing here");
        assert_eq!(
            (s.connect, s.focus),
            (Connect::Address, Some(Field::Octet(0)))
        );
        assert_eq!(s.click("joinR", "REQUEST JOIN", Some(Panel::Join)), join);
        s.octets[0] = TextField::with("300", 3);
        assert_eq!(s.typed_address(), None);
        assert_eq!(s.click("joinR", "REQUEST JOIN", Some(Panel::Join)), None);
        assert!(s.lines.last().unwrap().contains("four numbers"));
    }

    fn in_1_3(last: &str) -> Setup {
        Setup::new("Ann").by(Edition::V1_3).with_address(last)
    }

    #[test]
    fn in_1_3_an_address_is_typed_in_one_go() {
        for last in ["...", "192.168.86.71"] {
            for (keys, address) in [
                ("192.168.86.180", "192.168.86.180"),
                ("10.0.0.5", "10.0.0.5"),
                ("10,0,0,5", "10.0.0.5"),
                // No point is needed after three digits.
                ("192168100200", "192.168.100.200"),
                ("192..168.1.2", "192.168.1.2"),
            ] {
                let mut s = in_1_3(last);
                s.click("RBtnR002", "IP Address", None);
                assert_eq!(s.focus, Some(Field::Octet(0)), "the cursor is there");
                assert_eq!(typed(&mut s, keys), None);
                assert_eq!(s.address_kept(), address, "{keys} over {last}");
                assert_eq!(s.your_name.text, "Ann");
            }
        }
        // What comes after a full address is lost.
        let mut s = in_1_3("...");
        s.focus_on(Field::Octet(0));
        typed(&mut s, "1.2.3.456.7");
        assert_eq!(s.address_kept(), "1.2.3.456");
    }

    #[test]
    fn in_1_3_one_box_of_the_address_is_put_right() {
        let mut s = in_1_3("192.168.86.71");
        // The first click takes the whole box, the next puts the cursor.
        s.click("2", "", None);
        assert!(s.clicked_into(None));
        typed(&mut s, "1");
        assert_eq!(s.address_kept(), "192.168.1.71");
        s.click("2", "", None);
        assert!(!s.clicked_into(Some(Field::Octet(2))));
        typed(&mut s, "0");
        s.key(&Key::Tab);
        typed(&mut s, "9");
        assert_eq!(s.address_kept(), "192.168.10.9");
        // Backspace goes back once a box is empty.
        for _ in 0..3 {
            s.key(&Key::Backspace);
        }
        typed(&mut s, "2");
        assert_eq!(s.address_kept(), "192.168.12.");
        // The original marks nothing.
        let mut s = Setup::new("Ann").with_address("192.168.86.71");
        s.click("2", "", None);
        assert!(!s.clicked_into(None));
        assert_eq!(s.octets[2].marked(), None);
    }

    #[test]
    fn in_1_3_an_address_is_pasted() {
        let mut s = in_1_3("192.168.86.71");
        assert!(!s.takes_paste(), "no box is in use");
        s.click("RBtnR002", "IP Address", None);
        for (copied, address) in [
            ("203.0.113.5", "203.0.113.5"),
            ("  10.0.0.5\r\n", "10.0.0.5"),
            ("My address is 172.16.0.9.", "172.16.0.9"),
            ("tcp://10.1.2.3:25711", "10.1.2.3"),
        ] {
            assert!(s.takes_paste());
            s.paste(copied);
            assert_eq!(s.address_kept(), address);
            assert!(s.lines.is_empty(), "{:?}", s.lines);
        }
        assert_eq!(s.join_address(), Some(format!("10.1.2.3:{PORT}")));
        s.paste("10.1.2.4:25790");
        assert_eq!(s.address_kept(), "10.1.2.4");
        assert!(s.lines.last().unwrap().contains("25790"));
        for copied in ["", "hello", "1.2.3", "1.2.3.4.5", "300.1.2.3", "fe80::1"] {
            s.paste(copied);
            assert_eq!(s.address_kept(), "10.1.2.4", "{copied}");
            assert!(s.lines.last().unwrap().contains("no address"), "{copied}");
        }
        // The boxes still take digits alone.
        typed(&mut s, "x");
        assert_eq!(s.address_kept(), "10.1.2.4");
        s.focus_on(Field::YourName);
        assert!(!s.takes_paste());
        let mut s = Setup::new("Ann");
        s.click("RBtnR002", "IP Address", None);
        s.click("0", "", None);
        assert!(!s.takes_paste(), "the original has no such keys");
    }

    #[test]
    fn in_1_3_refresh_servers_searches() {
        let refresh = |s: &mut Setup| s.click("refreshR", "REFRESH SERVERS", Some(Panel::Join));
        let bo = Listed {
            name: "Bo's game".into(),
            address: "10.0.0.2:25711".into(),
            players: "1 of 16".into(),
            playing: false,
        };
        let mut s = in_1_3("...");
        s.click("RBtnR002", "IP Address", None);
        assert!(!s.found(vec![bo.clone()]), "not asked for");
        assert_eq!(refresh(&mut s), Some(Action::Refresh));
        assert_eq!(refresh(&mut s), None, "one at a time");
        assert!(s.found(vec![bo.clone()]));
        assert_eq!(s.games, std::slice::from_ref(&bo));
        assert!(s.lines.last().unwrap().starts_with("1 game was found"));
        // The same again is told too.
        refresh(&mut s);
        assert!(s.found(vec![bo.clone()]));
        refresh(&mut s);
        assert!(s.found(Vec::new()) && s.games.is_empty());
        assert!(s.lines.last().unwrap().starts_with("No game was found"));
        refresh(&mut s);
        assert!(s.not_searched() && !s.not_searched());
        let grey = |s: &Setup| {
            s.panel_content()
                .unwrap()
                .1
                .buttons
                .contains_key("refreshR")
        };
        assert!(!grey(&s));
        s.joining = true;
        assert!(grey(&s));
        assert_eq!(refresh(&mut s), None);
    }

    #[test]
    fn typing_over_a_full_address_spoils_no_other_box() {
        let mut s = Setup::new("Ann").with_address("192.168.86.71");
        s.click("RBtnR002", "IP Address", None);
        s.click("0", "", None);
        assert_eq!(typed(&mut s, "192.168.86.180"), None);
        assert_eq!(s.address_kept(), "192.168.86.71");
        assert_eq!(s.your_name.text, "Ann");
        for _ in 0..3 {
            s.key(&Key::Backspace);
        }
        typed(&mut s, "10.0.0.5");
        assert_eq!(s.address_kept(), "100.168.86.71");
        for _ in 0..3 {
            s.key(&Key::Tab);
        }
        s.key(&Key::Backspace);
        s.key(&Key::Backspace);
        typed(&mut s, "180");
        assert_eq!(s.address_kept(), "100.168.86.180");
    }

    /// Watched in the original: the radio stays where it is, and a game can be
    /// hosted again only after CANCEL or LAN.
    #[test]
    fn only_the_radio_chooses_the_connection() {
        let grey = |s: &Setup| {
            let at = |b| s.content().view.buttons.get(b) == Some(&3);
            assert_eq!(at("createR"), at("resumeR"));
            at("createR")
        };
        let mut s = Setup::new("Ann");
        s.click("2", "", None);
        assert_eq!((s.connect, s.panel), (Connect::Lan, None));
        assert!(!grey(&s));
        s.click("RBtnR002", "IP Address", None);
        assert!(grey(&s));
        assert_eq!(s.click("createR", "CREATE GAME", None), None);
        assert_eq!(s.panel, Some(Panel::Join));
        assert_eq!(s.click("resumeR", "RESUME GAME", None), None);
        assert_eq!(
            s.click("refreshR", "REFRESH SERVERS", Some(Panel::Join)),
            None
        );
        assert_eq!(s.connect, Connect::Address);
        s.click("closeR", "CANCEL", Some(Panel::Join));
        assert_eq!((s.connect, s.panel), (Connect::Address, None));
        assert!(!grey(&s));
        s.click("RBtnR002", "IP Address", None);
        s.click("RBtnR001", "LAN", None);
        assert_eq!((s.connect, s.panel), (Connect::Lan, None));
        assert!(!grey(&s));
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
        assert_eq!((s.panel, s.focus), (Some(Panel::Create), None));
        assert!(is_numbered(&s.game_name.text), "{}", s.game_name.text);
        s.game_name = TextField::with("Ann's game", NAME_CHARS);
        let grey = |s: &Setup| s.panel_content().unwrap().1.buttons;
        assert_eq!(grey(&s), [("launchR".to_owned(), 3)].into());
        assert!(!s.content().view.buttons.contains_key("createR"));
        assert_eq!(s.click("launchR", "LAUNCH", Some(Panel::Create)), None);
        assert_eq!(
            s.click("createR", "CREATE", Some(Panel::Create)),
            Some(Action::Create {
                name: "Ann".into(),
                game: "Ann's game".into(),
                resume: None,
                relay: None,
            })
        );
        s.hosting = true;
        assert_eq!(grey(&s), [("createR".to_owned(), 3)].into());
        for button in ["createR", "resumeR"] {
            assert_eq!(s.content().view.buttons[button], 3, "{button}");
        }
        assert_eq!(s.click("createR", "CREATE", Some(Panel::Create)), None);
        assert_eq!(
            s.click("launchR", "LAUNCH", Some(Panel::Create)),
            Some(Action::Launch)
        );
        assert_eq!(
            s.click("closeR", "CANCEL", Some(Panel::Create)),
            Some(Action::Back)
        );
    }

    /// Whether `game` is the name a new game gets: GAME and a number.
    fn is_numbered(game: &str) -> bool {
        let n = game.strip_prefix("GAME").unwrap_or("x");
        !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
    }

    /// As watched in the original: LOAD in the panel fills GAME PARAMETERS
    /// from the save, and each opening does so anew.
    #[test]
    fn resume_game_opens_load_game_and_hosts_the_save() {
        let mut s = Setup::new("Ann");
        let resume = s.click("resumeR", "RESUME GAME", None);
        assert_eq!(resume, Some(Action::OpenSaves));
        assert_eq!((s.panel, &s.resume), (None, &None), "nothing yet");
        s.resume_save(Path::new("Ours.moo3save"), "GAME1516", "KLACKON ");
        assert_eq!((s.panel, s.focus), (Some(Panel::Create), None));
        assert_eq!(s.player_name.text, "KLACKON");
        assert_eq!(s.game_name.text, "GAME1516");
        assert!(s.rows().is_empty(), "the games box lists no saves");
        s.focus_on(Field::GameName);
        typed(&mut s, "x");
        s.focus_on(Field::PlayerName);
        typed(&mut s, "x");
        assert_eq!(s.click("createR", "CREATE GAME", None), None);
        assert_eq!(s.player_name.text, "KLACKON");
        assert_eq!(s.game_name.text, "GAME1516");
        let create = |resume: Option<PathBuf>, game: &str| {
            Some(Action::Create {
                name: "KLACKON".into(),
                game: game.into(),
                resume,
                relay: None,
            })
        };
        assert_eq!(
            s.click("createR", "CREATE", Some(Panel::Create)),
            create(Some("Ours.moo3save".into()), "GAME1516")
        );
        // A single-player save has no game's name: it gets a number.
        s.resume_save(Path::new("Alone.moo3save"), "", "");
        assert!(is_numbered(&s.game_name.text), "{}", s.game_name.text);
        assert_eq!(s.player_name.text, "KLACKON", "no name: the last stays");
        // While a game is hosted neither button does anything.
        s.hosting = true;
        assert_eq!(s.click("resumeR", "RESUME GAME", None), None);
    }

    /// A long list of games scrolls by its bar, and a click picks what is
    /// there.
    #[test]
    fn the_games_box_scrolls() {
        let mut s = Setup::new("Ann");
        let game = |n: usize| Listed {
            name: format!("{n}"),
            address: format!("10.0.0.{n}:{PORT}"),
            players: String::new(),
            playing: false,
        };
        assert!(s.found((0..12).map(game).collect()));
        assert_eq!(s.games_click([295.0, 205.0], [304.0, 210.0]), None);
        // Five of the 22 pixels its thumb can go: 7 of the 30 below, so the
        // third game is a little higher.
        assert_eq!(s.games_bar.above(games_fit(12)), 7.0);
        s.games_wheel(4);
        assert_eq!(s.games_bar.above(games_fit(12)), 30.0);
        s.games_wheel(-4);
        s.games_wheel(1);
        s.games_click([20.0, 35.0], [304.0, 210.0]);
        assert_eq!(s.picked, Some(2));
    }

    /// QA, 2026-12-25: a cancelled RESUME GAME hosted the save again
    /// (`0x4ef4e0` forgets it).
    #[test]
    fn cancel_forgets_the_saved_game() {
        let picked = || {
            let mut s = Setup::new("Ann");
            s.resume_save(Path::new("Ours.moo3save"), "Ours", "Bo");
            s
        };
        let new_game = |s: &mut Setup| {
            assert_eq!(s.resume, None);
            s.click("createR", "CREATE GAME", None);
            assert_eq!(s.player_name.text, "Bo", "the name stays");
            assert!(is_numbered(&s.game_name.text), "{}", s.game_name.text);
            match s.click("createR", "CREATE", Some(Panel::Create)) {
                Some(Action::Create { resume, .. }) => assert_eq!(resume, None),
                other => panic!("{other:?}"),
            }
        };
        // Before it is hosted.
        let mut s = picked();
        assert_eq!(s.click("closeR", "CANCEL", Some(Panel::Create)), None);
        assert_eq!(s.panel, None);
        new_game(&mut s);
        // While it is hosted: the window takes the game down.
        let mut s = picked();
        s.hosting = true;
        let cancel = s.click("closeR", "CANCEL", Some(Panel::Create));
        assert_eq!(cancel, Some(Action::Back));
        s.left_game();
        assert_eq!((s.hosting, s.panel), (false, None));
        assert_eq!(s.lines.last().unwrap(), "Left the game.");
        new_game(&mut s);
        // Picking the way in does as CANCEL does, but a game can be hosted
        // after IP Address only once its panel is closed.
        let mut s = picked();
        s.click("RBtnR001", "", None);
        new_game(&mut s);
        let mut s = picked();
        s.click("RBtnR002", "", None);
        assert_eq!(s.resume, None);
        assert_eq!(s.your_name.text, "Bo");
        s.click("closeR", "CANCEL", Some(Panel::Join));
        new_game(&mut s);
        // CREATE GAME and RESUME GAME alone do not: the save picked stays.
        let mut s = picked();
        s.click("createR", "CREATE GAME", None);
        s.click("resumeR", "RESUME GAME", None);
        assert_eq!(s.resume.unwrap().path, Path::new("Ours.moo3save"));
    }

    #[test]
    fn chat_lines_are_sent_and_shown() {
        let mut s = Setup::new("Ann");
        s.click("ChatMsgR", "", None);
        let grey = |s: &Setup| s.content().view.buttons.get("SendMsgR") == Some(&3);
        // Without a game there is nobody to send to: the words stay.
        assert!(grey(&s));
        typed(&mut s, "hi all");
        assert!(grey(&s));
        assert_eq!(s.key(&Key::Enter), None);
        assert_eq!(s.click("SendMsgR", "SEND MESSAGE", None), None);
        assert_eq!(s.chat.text, "hi all");
        s.hosting = true;
        assert!(!grey(&s));
        // Blanks are no message.
        let words = std::mem::replace(&mut s.chat, TextField::with("  ", CHAT_CHARS));
        assert!(grey(&s));
        s.chat = words;
        assert_eq!(s.key(&Key::Enter), Some(Action::Say("hi all".into())));
        assert_eq!(s.chat.text, "");
        assert!(grey(&s), "grey again once sent");
        for i in 0..12 {
            s.say(format!("line {i}"));
        }
        let c = s.content();
        assert_eq!(c.tables[0].rows.len(), SHOWN_LINES);
        assert_eq!(c.tables[0].rows.last().unwrap()[0], "line 11");
    }

    #[test]
    fn games_found_on_the_network_are_picked_to_join() {
        let listed = |name: &str, address: &str, playing| Listed {
            name: name.into(),
            address: address.into(),
            players: "1 of 4".into(),
            playing,
        };
        let bo = listed("Bo's game", "10.0.0.2:25790", false);
        let cy = listed("Cy's game", "10.0.0.3:25711", true);
        let mut s = Setup::new("Ann");
        assert_eq!(s.click("joinR", "REQUEST JOIN", Some(Panel::Join)), None);
        assert!(s.found(vec![bo.clone()]));
        s.pick_game(0);
        let (_, v) = &s.rows()[0];
        assert_eq!(v.texts["name"], "Bo's game (1 of 4)");
        assert_eq!(v.tiles["txtEntry"], "c4white_semi");
        let join = Some(Action::Join {
            address: "10.0.0.2:25790".into(),
            name: "Ann".into(),
        });
        // A game keeps its row and stays picked, whoever answers first.
        assert!(s.found(vec![cy.clone(), bo.clone()]));
        assert!(!s.found(vec![cy.clone(), bo.clone()]), "nothing new");
        assert_eq!((s.picked, s.games[0].name.as_str()), (Some(0), "Bo's game"));
        // One being played is there too, for who dropped out of it.
        assert_eq!(s.rows()[1].1.texts["name"], "Cy's game (1 of 4, in play)");
        assert_eq!(s.click("joinR", "REQUEST JOIN", Some(Panel::Join)), join);
        // With IP Address chosen the list stays as it is, and REQUEST JOIN
        // is for the address until a game is picked.
        s.click("RBtnR002", "IP Address", None);
        assert!(!s.found(Vec::new()));
        assert_eq!(s.rows().len(), 2);
        assert_eq!(s.join_address(), None);
        s.pick_game(0);
        assert_eq!(s.connect, Connect::Address);
        assert_eq!(s.click("joinR", "REQUEST JOIN", Some(Panel::Join)), join);
        // A host that is gone is no longer picked.
        s.click("RBtnR001", "LAN", None);
        s.pick_game(0);
        assert!(s.found(vec![cy]));
        assert_eq!((s.picked, s.games.len(), s.panel), (None, 1, None));
        assert!(s.searching());
        s.joining = true;
        assert!(!s.searching());
    }

    #[test]
    fn tab_goes_round_the_boxes_of_a_group() {
        let mut s = Setup::new("Ann");
        let mut round = |from| {
            s.focus_on(from);
            s.key(&Key::Tab);
            s.focus.unwrap()
        };
        assert_eq!(round(Field::Octet(0)), Field::Octet(1));
        assert_eq!(round(Field::Octet(3)), Field::Octet(0));
        assert_eq!(round(Field::PlayerName), Field::GameName);
        assert_eq!(round(Field::GameName), Field::PlayerName);
        assert_eq!(round(Field::YourName), Field::YourName);
        assert_eq!(round(Field::Chat), Field::Chat);
    }

    #[test]
    fn the_host_lists_its_players_and_changes_their_saved_empires() {
        let mut s = Setup::new("Cy");
        s.hosting = true;
        s.players = vec![
            SeatShown {
                name: "Cy".into(),
                empire: Some("Velor".into()),
                empires: vec!["Velor".into(), "Quan".into()],
                person: 0,
            },
            SeatShown {
                name: "Di".into(),
                empire: Some("Quan".into()),
                empires: vec!["Velor".into(), "Quan".into()],
                person: 1,
            },
        ];
        let rows = s.rows();
        assert!(!rows[0].1.pictures.contains_key("iconRect"));
        let di = &rows[1].1;
        assert_eq!((&*di.texts["name"], &*di.texts["PlyrEmpR"]), ("Di", "Quan"));
        assert_eq!(di.pictures["iconRect"], "icon_accept");
        // Only the box on the row does anything.
        assert_eq!(s.pick_game(1), None);
        // A new game has no saved empires to give.
        s.players[1].empire = None;
        assert!(s.rows()[1].1.hide.iter().any(|h| h == PLAYER_EMPIRE));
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

    #[test]
    fn the_screen_offers_lan_and_ip_address_only() {
        let mut s = Setup::new("Ann");
        assert!(s.content().view.hide.iter().any(|h| h == ROOM_BUTTON));
        for name in [ROOM_BUTTON, ROOM_BOX, RELAY_BOX] {
            assert_eq!(s.click(name, "", None), None);
            assert_eq!((s.connect, s.panel, s.focus), (Connect::Lan, None, None));
        }
    }

    #[test]
    fn a_host_is_told_which_port_to_open() {
        let mut s = Setup::new("Ann");
        s.hosted("Ann's game", "0.0.0.0:25711", PORT);
        assert!(s.hosting);
        assert!(s.lines[1].contains("LAUNCH"));
        assert!(s.lines[2].contains("UDP port 25711"), "{}", s.lines[2]);
        assert!(s.lines[3].contains("open TCP port 25711"), "{}", s.lines[3]);
        // Nobody searches for a game joined by its address.
        let mut s = Setup::new("Ann");
        s.click("RBtnR002", "IP Address", None);
        s.hosted("Ann's game", "0.0.0.0:25711", PORT);
        assert!(!s.lines.iter().any(|l| l.contains("UDP")));
    }

    /// The room codes' own rules, which wait behind [`ROOM_CODES`].
    #[test]
    fn a_room_is_opened_and_joined_by_its_code() {
        let mut s = Setup::new("Ann");
        (s.connect, s.panel) = (Connect::Room, Some(Panel::Join));
        s.focus_on(Field::RoomCode);
        assert_eq!(typed(&mut s, "k7q2mxz"), None);
        assert_eq!(s.room_code.text, "K7Q2MX");
        // It needs the relay's address too.
        assert_eq!(s.key(&Key::Enter), None);
        assert!(s.lines.last().unwrap().contains("relay"));
        s.click("createR", "CREATE GAME", None);
        assert_eq!(s.click("createR", "CREATE", Some(Panel::Create)), None);
        s.panel = Some(Panel::Join);
        s.focus_on(Field::Relay);
        typed(&mut s, "relay.example.org");
        assert_eq!(
            s.key(&Key::Enter),
            Some(Action::JoinRoom {
                relay: "relay.example.org".into(),
                code: "K7Q2MX".into(),
                name: "Ann".into(),
            })
        );
        s.click("createR", "CREATE GAME", None);
        s.game_name = TextField::with("Ann's game", NAME_CHARS);
        assert_eq!(
            s.click("createR", "CREATE", Some(Panel::Create)),
            Some(Action::Create {
                name: "Ann".into(),
                game: "Ann's game".into(),
                resume: None,
                relay: Some("relay.example.org".into()),
            })
        );
        // Once it is open, the box shows the code and keeps it.
        s.hosting = true;
        s.room_open("ABC234");
        s.focus_on(Field::RoomCode);
        s.key(&Key::Backspace);
        assert_eq!(s.room_code.text, "ABC234");
        assert_eq!(s.panel, Some(Panel::Create));
        // The kept relay fills its box; the end of a long one shows.
        let s = Setup::new("Ann").with_relay("a-very-long-name.relay.example.org");
        let view = s.content().view;
        assert_eq!(view.texts[RELAY_BOX], "e.relay.example.org");
    }
}
