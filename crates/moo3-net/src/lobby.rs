//! The lobby (plan 4.5): seats, who sits in them, the game settings, chat
//! routing, and the start message every machine builds the same game from.
//!
//! The host owns a [`Lobby`] and is client 0. Clients send
//! [`LobbyChoice`]; after every change the host sends everyone
//! [`LobbyState`]. When every seated person is ready, the host sends
//! [`StartGame`], and each machine builds its `GameState` from it and its
//! own copy of the rules (the handshake already checked they match).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4aa9a0: Applies the galaxy's new-game choices (difficulty, size, specials, turn limit, the
//   three seeds) and fills the random table.
// - 0x4aab60: Applies one player's new-game choices (race, picks, banner, seat type) to the empire.

use crate::message::Recipients;
use crate::wire::{Reader, WireError, Writer};
use moo3_core::EmpireId;
use moo3_sim::empire::Banner;
use moo3_sim::{
    Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, StartPreference,
};

/// The host's client id.
pub const HOST: u8 = 0;

/// Most people a new network game takes, the host among them: the original's
/// LAUNCH takes as many (`0x4a88d0`, compared at `0x4a898f`), though its
/// readme speaks of 8. Computer empires have seats beside them.
pub const MAX_PEOPLE: usize = 16;

/// What the host chose for the galaxy. Names are keys of the original's
/// rule tables, looked up on each machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// `GalaxyConfigurations` shape key or name; empty for the built-in
    /// test galaxy.
    pub galaxy: String,
    /// Star-lane preset key or name, if not the shape's own.
    pub lanes: Option<String>,
    /// Star count, if not the shape's own.
    pub stars: Option<u32>,
    /// 0 (easy) to 3 (impossible), the original's `0x9c7100`.
    pub difficulty: u8,
    /// How often random events come: 0 (rare) to 2 (frequent).
    pub events: u8,
    /// Which wins end the game: conquest, the Antaran X's, the senate.
    pub victories: [bool; 3],
    /// The space combat timer in minutes; `None` for no limit.
    pub combat_timer: Option<u32>,
    /// How many galactic specials: 0 fewer, 1 average, 2 more (the
    /// original's `0x9c7119`; `moo3_data::rules::specials::FEWER` ...).
    pub specials: u8,
    /// Minutes each turn may take before it ends by itself (the
    /// original's `0x9c7124`); `None` for no limit (`0x9c7128`).
    pub turn_timer: Option<u32>,
    /// How many space battles a player may watch or control each turn
    /// (the original's `0x97a038`); `None` for no limit (-1).
    pub combats: Option<u32>,
    /// Seconds the combat scheduler waits before it cedes the battles left:
    /// the host's option, for everyone (`0x4eadb0`, `0x97a034`); `None`
    /// for no limit (-1). A one-player game goes by the player's own.
    pub scheduler: Option<u32>,
    /// The version the game is played by, for everyone in it.
    pub edition: Edition,
}

impl Settings {
    /// The rest of the settings as the port has always played them:
    /// normal events, every victory, five-minute combats, the rules' own
    /// number of specials (Average; the original's START NEW GAME starts
    /// on Fewer).
    pub const EVENTS: u8 = 1;
    pub const SPECIALS: u8 = 1;
    /// No turn timer, as the port has always played (the original's
    /// START NEW GAME starts on ten minutes).
    pub const TURN_TIMER: Option<u32> = None;
    pub const VICTORIES: [bool; 3] = [true; 3];
    pub const COMBAT_TIMER: Option<u32> = Some(5);
    /// START NEW GAME's own default (`0x4c2a70`).
    pub const COMBATS: Option<u32> = Some(5);

    /// A galaxy with every other setting at its default.
    pub fn new(galaxy: &str, stars: Option<u32>, difficulty: u8) -> Settings {
        Settings {
            galaxy: galaxy.to_owned(),
            lanes: None,
            stars,
            difficulty,
            events: Self::EVENTS,
            victories: Self::VICTORIES,
            combat_timer: Self::COMBAT_TIMER,
            specials: Self::SPECIALS,
            turn_timer: Self::TURN_TIMER,
            combats: Self::COMBATS,
            scheduler: None,
            edition: Edition::Original,
        }
    }
}

/// Who sits in a seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seat {
    Open,
    Closed,
    Ai,
    Person { client: u8, name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub seat: Seat,
    /// Position in the race list.
    pub race: u8,
    pub start: StartPreference,
    pub ready: bool,
    /// The flag and colour its person picked on the race screen.
    pub banner: Banner,
    /// The race picks its person confirmed on RACE PICKS, if any.
    pub picks: Option<Vec<u32>>,
}

/// The host's view of the lobby, sent to everyone after each change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyState {
    pub settings: Settings,
    pub slots: Vec<Slot>,
}

/// A client's choice: which seat to take (`None` to stand up), the race and
/// starting area, and whether it is ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LobbyChoice {
    pub seat: Option<u8>,
    pub race: u8,
    pub start: StartPreference,
    pub ready: bool,
    /// The empire's name, typed on the race screen; empty keeps the
    /// player's own name.
    pub name: String,
    /// The flag and colour picked on the race screen.
    pub banner: Banner,
    /// The race picks confirmed on RACE PICKS (CUSTOMIZE), if any.
    pub picks: Option<Vec<u32>>,
}

/// Everything a machine needs to build the game: the settings, the seed,
/// one setup per empire in slot order, and each person's empire and
/// address (for rejoining and host migration, 4.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartGame {
    pub settings: Settings,
    pub seed: u64,
    /// The network game's name, which its saves keep as the original's do
    /// (the header's string, `0x4b15c0`); empty for a single-player game.
    pub game: String,
    pub empires: Vec<EmpireSetup>,
    /// `(client, empire slot, address)` for every person.
    pub people: Vec<(u8, u8, String)>,
}

impl StartGame {
    /// The first state of the new game this describes, by the rules of
    /// `config`, as a build with the rules `past` made it.
    pub fn new_game(&self, config: &GalaxyConfig, past: PastRules) -> GameState {
        let mut state = GameState::with_empires_by(self.seed, config, &self.empires, past);
        // A person's empire made as the computer's: auto-run.
        for &(_, empire, _) in &self.people {
            let id = EmpireId(empire.into());
            let e = state.empires.iter_mut().find(|e| e.id == id);
            if let Some(e) = e.filter(|e| e.controller == Controller::Ai) {
                e.auto_run = !past.auto_run_gets_bonus;
            }
        }
        state
    }
}

/// The lobby as the host keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lobby {
    pub state: LobbyState,
}

impl Lobby {
    /// A lobby with `seats` open seats (at most [`moo3_sim::empire::MAX_EMPIRES`]).
    pub fn new(settings: Settings, seats: usize) -> Self {
        let slot = Slot {
            seat: Seat::Open,
            race: 0,
            start: StartPreference::Either,
            ready: false,
            banner: Default::default(),
            picks: None,
        };
        Self {
            state: LobbyState {
                settings,
                slots: vec![slot; seats.min(moo3_sim::empire::MAX_EMPIRES)],
            },
        }
    }

    fn seat_of(&self, client: u8) -> Option<usize> {
        self.state
            .slots
            .iter()
            .position(|s| matches!(&s.seat, Seat::Person { client: c, .. } if *c == client))
    }

    /// `name` for `client`, or with a number after it if another person has
    /// it already: everyone sees who is who by it.
    fn name_for(&self, client: u8, name: &str) -> String {
        let taken = |n: &str| {
            self.state.slots.iter().any(
                |s| matches!(&s.seat, Seat::Person { client: c, name } if *c != client && name == n),
            )
        };
        if !taken(name) {
            return name.to_owned();
        }
        let mut numbered = (2..).map(|k| format!("{name} {k}"));
        numbered.find(|n| !taken(n)).unwrap_or_default()
    }

    /// The name `client` goes by, once seated.
    pub fn name_of(&self, client: u8) -> Option<&str> {
        match &self.state.slots[self.seat_of(client)?].seat {
            Seat::Person { name, .. } => Some(name),
            _ => None,
        }
    }

    /// Apply a person's choice. A seat must be open or already theirs;
    /// taking a new seat frees the old one.
    pub fn choose(&mut self, client: u8, name: &str, c: &LobbyChoice) -> Result<(), String> {
        if let Some(i) = c.seat {
            let i = usize::from(i);
            let slot = self
                .state
                .slots
                .get(i)
                .ok_or_else(|| format!("no seat {i}"))?;
            let theirs = matches!(&slot.seat, Seat::Person { client: x, .. } if *x == client);
            if !theirs && slot.seat != Seat::Open {
                return Err(format!("seat {i} is taken"));
            }
        }
        self.leave(client);
        if let Some(i) = c.seat {
            let name = if c.name.is_empty() { name } else { &c.name };
            let name = self.name_for(client, name);
            let slot = &mut self.state.slots[usize::from(i)];
            *slot = Slot {
                seat: Seat::Person { client, name },
                race: c.race,
                start: c.start,
                ready: c.ready,
                banner: Default::default(),
                picks: None,
            };
        }
        Ok(())
    }

    /// A seated person chose their race (and empire name, if not empty),
    /// their flag and colour on the race screen and any race picks.
    /// False if they have no seat.
    pub fn choose_race(&mut self, client: u8, c: &LobbyChoice) -> bool {
        let LobbyChoice {
            race, name, banner, ..
        } = c;
        let (race, banner) = (*race, *banner);
        let Some(i) = self.seat_of(client) else {
            return false;
        };
        let name = self.name_for(client, name);
        let slot = &mut self.state.slots[i];
        slot.race = race;
        slot.banner = banner;
        slot.picks.clone_from(&c.picks);
        if let Seat::Person { name: n, .. } = &mut slot.seat {
            if !name.is_empty() {
                *n = name;
            }
        }
        true
    }

    /// Gives the first `n` open seats to computer players, the k-th of
    /// them on race `races(k)`. Returns how many it seated.
    pub fn seat_computers(&mut self, n: usize, races: impl Fn(usize) -> u8) -> usize {
        let open: Vec<usize> = (0..self.state.slots.len())
            .filter(|&i| self.state.slots[i].seat == Seat::Open)
            .take(n)
            .collect();
        for (k, &i) in open.iter().enumerate() {
            let slot = &mut self.state.slots[i];
            slot.seat = Seat::Ai;
            slot.race = races(k);
        }
        open.len()
    }

    /// A person left: their seat opens.
    pub fn leave(&mut self, client: u8) {
        if let Some(i) = self.seat_of(client) {
            let s = &mut self.state.slots[i];
            s.seat = Seat::Open;
            s.ready = false;
        }
    }

    /// The host opens, closes or gives a seat to the AI, standing up
    /// anyone in it.
    pub fn set_seat(&mut self, seat: usize, to: Seat, race: u8) -> Result<(), String> {
        if matches!(to, Seat::Person { .. }) {
            return Err("people take seats themselves".into());
        }
        let slot = self
            .state
            .slots
            .get_mut(seat)
            .ok_or_else(|| format!("no seat {seat}"))?;
        *slot = Slot {
            seat: to,
            race,
            start: StartPreference::Either,
            ready: false,
            banner: Default::default(),
            picks: None,
        };
        Ok(())
    }

    /// New settings make everyone confirm again.
    pub fn set_settings(&mut self, settings: Settings) {
        self.state.settings = settings;
        for s in &mut self.state.slots {
            s.ready = false;
        }
    }

    /// At least one person is seated and every seated person is ready.
    pub fn can_start(&self) -> bool {
        let people: Vec<_> = self
            .state
            .slots
            .iter()
            .filter(|s| matches!(s.seat, Seat::Person { .. }))
            .collect();
        !people.is_empty() && people.iter().all(|s| s.ready)
    }

    /// The start message: open and closed seats are left out, so empire
    /// ids follow the remaining seats in order. `address` gives each
    /// client's address as the host sees it.
    pub fn start(&self, seed: u64, address: impl Fn(u8) -> String) -> Result<StartGame, String> {
        if !self.can_start() {
            return Err("not everyone is ready".into());
        }
        let mut empires = Vec::new();
        let mut people = Vec::new();
        for s in &self.state.slots {
            let (name, controller) = match &s.seat {
                Seat::Open | Seat::Closed => continue,
                // The game names it as it starts.
                Seat::Ai => (String::new(), Controller::Ai),
                Seat::Person { client, name } => {
                    // Empire 0 is the New Orions, so the players start at 1.
                    people.push((*client, empires.len() as u8 + 1, address(*client)));
                    (name.clone(), Controller::Human)
                }
            };
            empires.push(EmpireSetup {
                name,
                controller,
                start: s.start,
                race: s.race,
                banner: s.banner,
                picks: s.picks.clone(),
            });
        }
        Ok(StartGame {
            game: String::new(),
            settings: self.state.settings.clone(),
            seed,
            empires,
            people,
        })
    }

    /// Which clients a chat line from `from` goes to. In the lobby there
    /// are no treaties yet, so `allied` says who counts as an ally (5.3
    /// gives it); the sender never gets their own line back.
    pub fn route(&self, from: u8, to: Recipients, allied: impl Fn(u8, u8) -> bool) -> Vec<u8> {
        let mut clients: Vec<u8> = vec![HOST];
        for s in &self.state.slots {
            if let Seat::Person { client, .. } = s.seat {
                if !clients.contains(&client) {
                    clients.push(client);
                }
            }
        }
        clients.retain(|&c| c != from);
        match to {
            Recipients::All => clients,
            Recipients::Allies => clients.into_iter().filter(|&c| allied(from, c)).collect(),
            Recipients::Enemies => clients.into_iter().filter(|&c| !allied(from, c)).collect(),
            Recipients::One(seat) => match self.state.slots.get(usize::from(seat)).map(|s| &s.seat)
            {
                Some(Seat::Person { client, .. }) if *client != from => vec![*client],
                _ => Vec::new(),
            },
        }
    }
}

// ---- wire encoding ----

fn put_start(w: &mut Writer, s: StartPreference) {
    w.u8(match s {
        StartPreference::Either => 0,
        StartPreference::Inner => 1,
        StartPreference::Outer => 2,
    });
}

fn get_start(r: &mut Reader) -> Result<StartPreference, WireError> {
    Ok(match r.u8()? {
        0 => StartPreference::Either,
        1 => StartPreference::Inner,
        2 => StartPreference::Outer,
        k => return Err(r.err(format!("unknown start {k}"))),
    })
}

fn get_flag(r: &mut Reader) -> Result<bool, WireError> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        k => Err(r.err(format!("flag {k}"))),
    }
}

pub(crate) fn put_settings(w: &mut Writer, s: &Settings) {
    w.string(&s.galaxy);
    match &s.lanes {
        Some(l) => {
            w.u8(1);
            w.string(l);
        }
        None => w.u8(0),
    }
    match s.stars {
        Some(n) => {
            w.u8(1);
            w.u32(n);
        }
        None => w.u8(0),
    }
    w.u8(s.difficulty);
    w.u8(s.events);
    for v in s.victories {
        w.u8(u8::from(v));
    }
    match s.combat_timer {
        Some(n) => {
            w.u8(1);
            w.u32(n);
        }
        None => w.u8(0),
    }
    w.u8(s.specials);
    put_minutes(w, s.turn_timer);
    put_minutes(w, s.combats);
    put_minutes(w, s.scheduler);
    w.u8(s.edition.code());
}

fn put_minutes(w: &mut Writer, m: Option<u32>) {
    match m {
        Some(n) => {
            w.u8(1);
            w.u32(n);
        }
        None => w.u8(0),
    }
}

pub(crate) fn get_settings(r: &mut Reader) -> Result<Settings, WireError> {
    get_settings_of(r, crate::save::VERSION)
}

/// Settings as a save of `version` wrote them: from version 2 with the
/// events, victories and combat timer, from 6 the specials setting
/// (Average before), from 7 the turn timer (none before), from 9 the
/// combats per turn (the default before), from 21 the scheduler's time
/// (no limit before), from 24 the version played (the original before).
fn get_settings_of(r: &mut Reader, version: u16) -> Result<Settings, WireError> {
    let rest = version >= 2;
    let galaxy = r.string()?;
    let lanes = if get_flag(r)? {
        Some(r.string()?)
    } else {
        None
    };
    let stars = if get_flag(r)? { Some(r.u32()?) } else { None };
    let mut s = Settings::new(&galaxy, stars, r.u8()?);
    s.lanes = lanes;
    if rest {
        s.events = r.u8()?;
        for v in &mut s.victories {
            *v = get_flag(r)?;
        }
        s.combat_timer = if get_flag(r)? { Some(r.u32()?) } else { None };
    }
    if version >= 6 {
        s.specials = r.u8()?;
    }
    if version >= 7 {
        s.turn_timer = if get_flag(r)? { Some(r.u32()?) } else { None };
    }
    if version >= 9 {
        s.combats = if get_flag(r)? { Some(r.u32()?) } else { None };
    }
    if version >= 21 {
        s.scheduler = if get_flag(r)? { Some(r.u32()?) } else { None };
    }
    if version >= 24 {
        let code = r.u8()?;
        s.edition =
            Edition::from_code(code).ok_or_else(|| r.err(format!("unknown version {code}")))?;
    }
    Ok(s)
}

pub(crate) fn put_state(w: &mut Writer, s: &LobbyState) {
    put_settings(w, &s.settings);
    w.u32(s.slots.len() as u32);
    for slot in &s.slots {
        match &slot.seat {
            Seat::Open => w.u8(0),
            Seat::Closed => w.u8(1),
            Seat::Ai => w.u8(2),
            Seat::Person { client, name } => {
                w.u8(3);
                w.u8(*client);
                w.string(name);
            }
        }
        w.u8(slot.race);
        put_start(w, slot.start);
        w.u8(u8::from(slot.ready));
        put_banner(w, slot.banner);
        put_picks(w, slot.picks.as_deref());
    }
}

pub(crate) fn get_state(r: &mut Reader) -> Result<LobbyState, WireError> {
    let settings = get_settings(r)?;
    let n = r.count(4)?;
    let mut slots = Vec::with_capacity(n);
    for _ in 0..n {
        let seat = match r.u8()? {
            0 => Seat::Open,
            1 => Seat::Closed,
            2 => Seat::Ai,
            3 => Seat::Person {
                client: r.u8()?,
                name: r.string()?,
            },
            k => return Err(r.err(format!("unknown seat {k}"))),
        };
        slots.push(Slot {
            seat,
            race: r.u8()?,
            start: get_start(r)?,
            ready: get_flag(r)?,
            banner: get_banner(r)?,
            picks: get_picks(r)?,
        });
    }
    Ok(LobbyState { settings, slots })
}

pub(crate) fn put_choice(w: &mut Writer, c: &LobbyChoice) {
    match c.seat {
        Some(s) => {
            w.u8(1);
            w.u8(s);
        }
        None => w.u8(0),
    }
    w.u8(c.race);
    put_start(w, c.start);
    w.u8(u8::from(c.ready));
    w.string(&c.name);
    put_banner(w, c.banner);
    put_picks(w, c.picks.as_deref());
}

/// A flag and colour: 0 and 255 leave them to the game.
fn put_banner(w: &mut Writer, b: Banner) {
    w.u8(b.flag.unwrap_or(0));
    w.u8(b.colour.unwrap_or(u8::MAX));
}

fn get_banner(r: &mut Reader) -> Result<Banner, WireError> {
    Ok(Banner {
        flag: Some(r.u8()?).filter(|&f| f != 0),
        colour: Some(r.u8()?).filter(|&c| c != u8::MAX),
    })
}

pub(crate) fn get_choice(r: &mut Reader) -> Result<LobbyChoice, WireError> {
    Ok(LobbyChoice {
        seat: if get_flag(r)? { Some(r.u8()?) } else { None },
        race: r.u8()?,
        start: get_start(r)?,
        ready: get_flag(r)?,
        name: r.string()?,
        banner: get_banner(r)?,
        picks: get_picks(r)?,
    })
}

pub(crate) fn put_start_game(w: &mut Writer, s: &StartGame) {
    put_start_game_of(w, s, true, true);
    w.string(&s.game);
}

/// A game start, its empires with or without their flag and colour (saves
/// before version 3 had none) and their race picks (saves before version
/// 5 had none), without the game's name (saves before version 23 had none).
pub(crate) fn put_start_game_of(w: &mut Writer, s: &StartGame, banners: bool, picks: bool) {
    put_settings(w, &s.settings);
    w.u64(s.seed);
    w.u32(s.empires.len() as u32);
    for e in &s.empires {
        w.string(&e.name);
        w.u8(e.controller.code());
        put_start(w, e.start);
        w.u8(e.race);
        if banners {
            put_banner(w, e.banner);
        }
        if picks {
            put_picks(w, e.picks.as_deref());
        }
    }
    w.u32(s.people.len() as u32);
    for (client, empire, address) in &s.people {
        w.u8(*client);
        w.u8(*empire);
        w.string(address);
    }
}

pub(crate) fn get_start_game(r: &mut Reader) -> Result<StartGame, WireError> {
    get_start_game_of(r, crate::save::VERSION)
}

/// Race picks (CUSTOMIZE): a flag, then a count and each pick.
fn put_picks(w: &mut Writer, picks: Option<&[u32]>) {
    match picks {
        Some(p) => {
            w.u8(1);
            w.u8(p.len().min(usize::from(u8::MAX)) as u8);
            for &v in p.iter().take(usize::from(u8::MAX)) {
                w.u32(v);
            }
        }
        None => w.u8(0),
    }
}

fn get_picks(r: &mut Reader) -> Result<Option<Vec<u32>>, WireError> {
    if !get_flag(r)? {
        return Ok(None);
    }
    let n = r.u8()?;
    (0..n).map(|_| r.u32()).collect::<Result<_, _>>().map(Some)
}

/// A game start as a save of `version` wrote it: its settings (see
/// [`get_settings_of`]), its empires with their flag and colour from
/// version 3 and their race picks from version 5, and the game's name from
/// version 23.
pub(crate) fn get_start_game_of(r: &mut Reader, version: u16) -> Result<StartGame, WireError> {
    let (banners, picks) = (version >= 3, version >= 5);
    let settings = get_settings_of(r, version)?;
    let seed = r.u64()?;
    let n = r.count(4 + 3)?;
    let mut empires = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.string()?;
        let code = r.u8()?;
        let controller =
            Controller::from_code(code).ok_or_else(|| r.err(format!("controller {code}")))?;
        empires.push(EmpireSetup {
            name,
            controller,
            start: get_start(r)?,
            race: r.u8()?,
            banner: if banners {
                get_banner(r)?
            } else {
                Default::default()
            },
            picks: if picks { get_picks(r)? } else { None },
        });
    }
    let n = r.count(2 + 4)?;
    let mut people = Vec::with_capacity(n);
    for _ in 0..n {
        people.push((r.u8()?, r.u8()?, r.string()?));
    }
    let game = match version >= 23 {
        true => r.string()?,
        false => String::new(),
    };
    Ok(StartGame {
        game,
        settings,
        seed,
        empires,
        people,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            galaxy: "D".into(),
            lanes: None,
            stars: Some(40),
            difficulty: 2,
            events: Settings::EVENTS,
            victories: Settings::VICTORIES,
            combat_timer: Settings::COMBAT_TIMER,
            specials: Settings::SPECIALS,
            turn_timer: Settings::TURN_TIMER,
            combats: Settings::COMBATS,
            scheduler: None,
            edition: moo3_sim::Edition::Original,
        }
    }

    fn choice(seat: Option<u8>, ready: bool) -> LobbyChoice {
        LobbyChoice {
            seat,
            race: 3,
            start: StartPreference::Outer,
            ready,
            name: String::new(),
            banner: Default::default(),
            picks: None,
        }
    }

    #[test]
    fn races_are_chosen_and_computers_seated() {
        let mut l = Lobby::new(settings(), 5);
        l.choose(0, "Host", &choice(Some(0), true)).unwrap();
        l.choose(7, "Ann", &choice(Some(2), true)).unwrap();
        let race = |race: u8, name: &str, picks: Option<Vec<u32>>| LobbyChoice {
            race,
            name: name.into(),
            picks,
            ..choice(None, true)
        };
        assert!(l.choose_race(7, &race(12, "Ann's Empire", Some(vec![1, 0, 2]))));
        assert!(l.choose_race(0, &race(1, "", None)));
        assert!(!l.choose_race(9, &race(1, "", None)), "no seat");
        assert_eq!(l.seat_computers(5, |k| 20 + k as u8), 3);
        let s = l.start(1, |_| String::new()).unwrap();
        let empires: Vec<_> = s
            .empires
            .iter()
            .map(|e| (e.name.as_str(), e.race))
            .collect();
        assert_eq!(
            empires,
            [
                ("Host", 1),
                ("", 20),
                ("Ann's Empire", 12),
                ("", 21),
                ("", 22)
            ]
        );
        // Ann's picks go into her empire; the others take their race's.
        let picks: Vec<_> = s.empires.iter().map(|e| e.picks.clone()).collect();
        assert_eq!(picks[2], Some(vec![1, 0, 2]));
        assert!(picks.iter().enumerate().all(|(i, p)| i == 2 || p.is_none()));
    }

    #[test]
    fn seats_are_taken_freed_and_started() {
        let mut l = Lobby::new(settings(), 4);
        l.choose(HOST, "Host", &choice(Some(0), true)).unwrap();
        assert!(l.choose(1, "Ann", &choice(Some(0), true)).is_err());
        l.choose(1, "Ann", &choice(Some(2), false)).unwrap();
        // Moving frees the old seat.
        l.choose(1, "Ann", &choice(Some(1), false)).unwrap();
        assert_eq!(l.state.slots[2].seat, Seat::Open);
        l.set_seat(3, Seat::Ai, 5).unwrap();
        assert!(!l.can_start());
        l.choose(1, "Ann", &choice(Some(1), true)).unwrap();
        assert!(l.can_start());
        l.set_settings(Settings {
            stars: None,
            ..settings()
        });
        assert!(!l.can_start());
        l.choose(HOST, "Host", &choice(Some(0), true)).unwrap();
        l.choose(1, "Ann", &choice(Some(1), true)).unwrap();
        let s = l.start(9, |c| format!("10.0.0.{c}")).unwrap();
        assert_eq!(s.empires.len(), 3);
        assert_eq!(s.empires[1].name, "Ann");
        assert_eq!(s.empires[2].controller, Controller::Ai);
        assert_eq!(s.empires[2].race, 5);
        assert_eq!(
            s.people,
            [(0, 1, "10.0.0.0".into()), (1, 2, "10.0.0.1".into())]
        );
        l.leave(1);
        assert_eq!(l.state.slots[1].seat, Seat::Open);
    }

    /// Everyone starts out as "Player", in the lobby and on the race screen.
    #[test]
    fn a_name_already_taken_gets_a_number() {
        let mut l = Lobby::new(settings(), 4);
        for (client, seat) in [(HOST, 0), (1, 1), (2, 2)] {
            l.choose(client, "Player", &choice(Some(seat), true))
                .unwrap();
        }
        let names = |l: &Lobby| [HOST, 1, 2].map(|c| l.name_of(c).unwrap().to_owned());
        assert_eq!(names(&l), ["Player", "Player 2", "Player 3"]);
        for client in [HOST, 1, 2] {
            let c = LobbyChoice {
                name: "Player".into(),
                ..choice(None, true)
            };
            assert!(l.choose_race(client, &c));
        }
        assert_eq!(names(&l), ["Player", "Player 2", "Player 3"]);
        assert_eq!(l.name_of(9), None);
    }

    #[test]
    fn chat_goes_where_it_is_sent() {
        let mut l = Lobby::new(settings(), 3);
        l.choose(HOST, "Host", &choice(Some(0), false)).unwrap();
        l.choose(1, "Ann", &choice(Some(1), false)).unwrap();
        l.choose(2, "Bo", &choice(Some(2), false)).unwrap();
        let allied = |a: u8, b: u8| a + b == 3;
        assert_eq!(l.route(1, Recipients::All, allied), [0, 2]);
        assert_eq!(l.route(1, Recipients::Allies, allied), [2]);
        assert_eq!(l.route(1, Recipients::Enemies, allied), [0]);
        assert_eq!(l.route(1, Recipients::One(2), allied), [2]);
        assert!(l.route(1, Recipients::One(1), allied).is_empty());
        assert!(l.route(1, Recipients::One(7), allied).is_empty());
    }
}
