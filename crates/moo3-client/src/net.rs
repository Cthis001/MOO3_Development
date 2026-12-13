//! Playing over the network (plan 6.6): gathering the players, then each
//! turn's commit, reveal and hash check on a thread of its own, so the
//! window keeps drawing while the other players finish their turns.
//!
//! The lobby here is the plainest one: the host waits for a number of
//! players, seats them in the order they arrive, and starts. The lobby
//! screens come later.

use moo3_net::{
    client_turn, host_turn, Connection, Host, Lobby, LobbyChoice, Message, NetError, Settings,
    StartGame, Versions,
};
use moo3_sim::{CommandBuffer, GameState, StartPreference, TurnReport};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::thread;

/// One machine's place in a networked game.
pub enum Role {
    /// The host, with a connection to each other player.
    Host(Vec<moo3_net::turn::Seat>),
    /// Another player, with its connection to the host.
    Guest(Connection),
}

/// A game set up over the network: the start message every machine
/// builds the same game from, this machine's empire (as an id) and its
/// connections.
pub struct Joined {
    pub start: StartGame,
    pub empire: u8,
    pub role: Role,
}

fn net(e: NetError) -> String {
    e.to_string()
}

/// The host's side: wait on `host` for `guests` more players, seat
/// everyone in the order they came (the host first), and send them the
/// start. `seed` makes the galaxy. `told` hears each arrival, for a
/// message on screen or the console.
pub fn host_game(
    host: &mut Host,
    settings: Settings,
    guests: usize,
    seed: u64,
    told: &mut dyn FnMut(&str),
) -> Result<Joined, String> {
    let seat = |i: usize| LobbyChoice {
        seat: Some(i as u8),
        race: i as u8,
        start: StartPreference::Either,
        ready: true,
    };
    let mut lobby = Lobby::new(settings, guests + 1);
    lobby.choose(moo3_net::lobby::HOST, "Host", &seat(0))?;
    let mut conns = Vec::new();
    for i in 1..=guests {
        let (conn, client, name) = host.accept().map_err(net)?;
        lobby.choose(client, &name, &seat(i))?;
        told(&format!("{name} joined ({i} of {guests})"));
        conns.push((conn, client));
    }
    let start = lobby.start(seed, |c| format!("client {c}"))?;
    let mut seats = Vec::new();
    for (mut conn, client) in conns {
        conn.send(&Message::StartGame(start.clone())).map_err(net)?;
        let empire = empire_of(&start, client)?;
        seats.push(moo3_net::turn::Seat { conn, empire });
    }
    Ok(Joined {
        empire: empire_of(&start, moo3_net::lobby::HOST)?,
        start,
        role: Role::Host(seats),
    })
}

/// Another player's side: say hello to the host at `conn`, then wait for
/// the start.
pub fn join_game(mut conn: Connection, versions: &Versions, name: &str) -> Result<Joined, String> {
    let client = conn.hello(versions, name).map_err(net)?;
    loop {
        match conn.recv().map_err(net)? {
            Message::StartGame(start) => {
                return Ok(Joined {
                    empire: empire_of(&start, client)?,
                    start,
                    role: Role::Guest(conn),
                })
            }
            Message::LobbyState(_) | Message::Chat { .. } | Message::Heartbeat { .. } => {}
            other => return Err(format!("unexpected {other:?} before the start")),
        }
    }
}

/// The empire a client plays in the start message.
fn empire_of(start: &StartGame, client: u8) -> Result<u8, String> {
    start
        .people
        .iter()
        .find(|p| p.0 == client)
        .map(|p| p.1)
        .ok_or_else(|| format!("client {client} has no empire"))
}

/// What the turn thread is given: the state to run and this machine's
/// orders.
type Job = (GameState, CommandBuffer);
/// What it gives back: the state after the turn and its report, or why
/// the turn failed.
pub type Turned = Result<(GameState, TurnReport), String>;

/// The turns of a networked game, run on their own thread.
pub struct NetTurns {
    jobs: Sender<Job>,
    done: Receiver<Turned>,
    /// A turn is out and its result not yet taken.
    pub busy: bool,
}

impl NetTurns {
    /// Start the turn thread for `empire`'s seat.
    pub fn spawn(role: Role, empire: u8) -> NetTurns {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, done) = channel::<Turned>();
        thread::spawn(move || {
            let mut role = role;
            for (mut state, mine) in inbox {
                let result = match &mut role {
                    Role::Host(seats) => host_turn(&mut state, Some(empire), Some(mine), seats),
                    Role::Guest(conn) => client_turn(&mut state, conn, empire, mine),
                };
                let failed = result.is_err();
                if outbox
                    .send(result.map(|r| (state, r)).map_err(|e| e.to_string()))
                    .is_err()
                    || failed
                {
                    break;
                }
            }
        });
        NetTurns {
            jobs,
            done,
            busy: false,
        }
    }

    /// Hand a turn to the thread. Ignored while one is out.
    pub fn end_turn(&mut self, state: GameState, mine: CommandBuffer) {
        if !self.busy && self.jobs.send((state, mine)).is_ok() {
            self.busy = true;
        }
    }

    /// The turn's result, once everyone has played it.
    pub fn poll(&mut self) -> Option<Turned> {
        if !self.busy {
            return None;
        }
        match self.done.try_recv() {
            Ok(r) => {
                self.busy = false;
                Some(r)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.busy = false;
                Some(Err("the network game stopped".into()))
            }
        }
    }

    /// Wait for the turn's result (for runs without a window).
    pub fn wait(&mut self) -> Option<Turned> {
        if !self.busy {
            return None;
        }
        self.busy = false;
        Some(
            self.done
                .recv()
                .unwrap_or_else(|_| Err("the network game stopped".into())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::EmpireId;
    use moo3_sim::{Command, GalaxyConfig, Issuer};

    fn versions() -> Versions {
        Versions {
            protocol: moo3_net::PROTOCOL,
            build: moo3_net::build_id("client test"),
            data: moo3_net::data_id([("rules", &b"made up"[..])]),
        }
    }

    fn build(start: &StartGame) -> GameState {
        let mut c = GalaxyConfig::default();
        c.star_count = start.settings.stars.unwrap_or(c.star_count);
        GameState::with_empires(start.seed, &c, &start.empires)
    }

    #[test]
    fn two_players_play_turns_over_the_wire() {
        let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
        let addr = host.local_addr().unwrap();
        let guest = thread::spawn(move || {
            let conn = Connection::connect(addr).unwrap();
            join_game(conn, &versions(), "Guest").unwrap()
        });
        let settings = Settings {
            galaxy: String::new(),
            lanes: None,
            stars: Some(20),
            difficulty: 2,
        };
        let mut heard = Vec::new();
        let me = host_game(&mut host, settings, 1, 77, &mut |m| {
            heard.push(m.to_owned())
        })
        .unwrap();
        let them = guest.join().unwrap();
        assert_eq!(heard, ["Guest joined (1 of 1)"]);
        assert_eq!(me.start, them.start);
        // The New Orions are empire 0: the host plays 1, the guest 2.
        assert_eq!((me.empire, them.empire), (1, 2));
        let mut states = [build(&me.start), build(&them.start)];
        let mut turns = [
            NetTurns::spawn(me.role, me.empire),
            NetTurns::spawn(them.role, them.empire),
        ];
        for t in 0..2 {
            for (i, (turns, state)) in turns.iter_mut().zip(&states).enumerate() {
                let empire = [me.empire, them.empire][i];
                let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(empire.into())), state.turn);
                b.push(Command::SetName {
                    name: format!("Turn {t} empire {empire}"),
                });
                turns.end_turn(state.clone(), b);
                assert!(turns.busy);
            }
            for (turns, state) in turns.iter_mut().zip(&mut states) {
                let (after, report) = turns.wait().unwrap().unwrap();
                assert_eq!(report.turn, t + 1);
                *state = after;
            }
        }
        assert_eq!(states[0].state_hash(), states[1].state_hash());
        assert_eq!(states[0].empires[2].name, "Turn 1 empire 2");
        assert!(turns[0].poll().is_none());
    }
}
