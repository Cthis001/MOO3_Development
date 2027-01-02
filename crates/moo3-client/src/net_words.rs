//! What a player is told when a network game cannot be hosted, joined or
//! gone on with: a short sentence, and what helps where something does.
//! The technical text goes to the log, never on the screen.
//!
//! The original has words for two of these: a lost host ([`LOST`]) and a
//! player with another version ([`VERSION`]). The others are the port's own.

use moo3_net::{NetError, TurnError};
use std::io::{self, ErrorKind};

/// The original's words for a lost host (`MMNDISCN`).
pub const LOST: &str = "Network connection lost.";
/// Its words on the line of a player with another version (`0x4f0d30`).
pub const VERSION: &str = "Version Mismatch:";

/// Something in the program went wrong that no player can help.
pub const FAULT: &str = "The game could not be set up, by a fault in the program. Try again.";
/// The turns' thread is gone.
pub const STOPPED: &str = "The network game stopped, by a fault in the program.\n\
     To play on together, host its last save with RESUME GAME in MULTI-PLAYER.";
/// The host is lost, and no other player could be reached to host.
pub const NOBODY_HOSTS: &str = "The host has left, and no other player could take over the game.";
/// The host stands still and holds the game's port.
pub const HOST_SILENT: &str =
    "The host does not answer, and this computer could not take over the game.";
/// A save that is no save, or cut short.
pub const SAVE_UNREADABLE: &str =
    "That saved game cannot be read. It may be damaged, or from a newer version of the game.";
/// A save of a newer build that this one cannot go on with.
pub const SAVE_NEWER: &str =
    "That saved game comes from a newer version of the game. Update the game to play it on.";
/// A save whose turns come out otherwise here.
pub const SAVE_DIFFERS: &str =
    "That saved game cannot be played on here. It may be from another version of the game, or \
     from one with other rule files.";
/// A new game this computer cannot build.
pub const NOT_STARTED: &str =
    "The game could not start on this computer. Check that its copy of Master of Orion 3 is \
     the same as the host's.";

/// What a player is told of a save that does not open because of `error`: to update,
/// where a newer build wrote it, else `words`.
pub fn save_refused(error: &str, words: &str) -> String {
    let newer = error.contains(moo3_net::NEWER);
    logged(
        "the saved game",
        error,
        if newer { SAVE_NEWER } else { words },
    )
}

/// Writes the technical text to the log, and gives back `words`.
pub fn logged(what: &str, error: impl std::fmt::Display, words: impl Into<String>) -> String {
    eprintln!("network: {what}: {error}");
    words.into()
}

/// What goes wrong between two computers, whatever they do.
enum Trouble {
    /// Nothing listens there.
    Closed,
    /// No answer in time.
    Silent,
    /// No network leads there.
    NoWay,
    /// The other side went.
    BrokenOff,
}

fn trouble(e: &io::Error) -> Trouble {
    match e.kind() {
        ErrorKind::ConnectionRefused => Trouble::Closed,
        // A read that is out of time is the second of them on some systems.
        ErrorKind::TimedOut | ErrorKind::WouldBlock => Trouble::Silent,
        ErrorKind::NetworkUnreachable
        | ErrorKind::HostUnreachable
        | ErrorKind::NetworkDown
        | ErrorKind::AddrNotAvailable => Trouble::NoWay,
        _ => Trouble::BrokenOff,
    }
}

/// The address `typed` means nothing, or its name is not known.
pub fn no_such_address(typed: &str) -> String {
    let typed = typed.trim();
    if typed.is_empty() {
        return "Type an address first.".into();
    }
    format!("The address {typed} cannot be found. Check how it is typed, and this computer's network connection.")
}

/// No connection to the host at `at`.
pub fn host_unreached(e: &NetError, at: &str) -> String {
    let NetError::Io(e) = e else {
        return not_this_game(at);
    };
    match trouble(e) {
        Trouble::Closed => {
            format!("No game is open at {at}. Check the address, and that the host has created the game.")
        }
        Trouble::Silent => format!(
            "{at} does not answer. Check the address, and that the host's firewall and router let the game through."
        ),
        Trouble::NoWay => no_way(at),
        Trouble::BrokenOff => format!("The game at {at} could not be reached. Try again."),
    }
}

fn no_way(to: &str) -> String {
    format!("This computer has no network that leads to {to}. Check its network connection.")
}

fn not_this_game(at: &str) -> String {
    format!("What answers at {at} is not this game, or another version of it.")
}

/// The host `at` was reached and did not let this computer in.
pub fn not_let_in(e: &NetError, at: &str) -> String {
    match e {
        NetError::Refused(reason) => refusal(reason),
        NetError::Io(e) => match trouble(e) {
            Trouble::Silent => format!("The host at {at} does not answer. Try again in a moment."),
            _ => format!("The host at {at} broke off the connection. Try again in a moment."),
        },
        _ => not_this_game(at),
    }
}

/// Whose version of the game is the newer, by the reason a host gives for
/// turning a player away ([`moo3_net::Versions::mismatch`], as the host sees it).
enum Mismatch {
    HostNewer,
    HostOlder,
    Program,
    Rules,
}

fn mismatch(reason: &str) -> Option<Mismatch> {
    if reason.contains("rule files differ") {
        return Some(Mismatch::Rules);
    }
    if reason.contains("builds differ") || reason == "expected Hello" {
        return Some(Mismatch::Program);
    }
    let (host, player) = reason
        .strip_prefix("protocol ")?
        .strip_suffix(" there")?
        .split_once(" here, ")?;
    let (host, player): (u16, u16) = (host.parse().ok()?, player.parse().ok()?);
    Some(match host > player {
        true => Mismatch::HostNewer,
        false => Mismatch::HostOlder,
    })
}

/// Why a host turned this player away. Hosts of every version send the same
/// few technical reasons; the others are sentences already.
pub fn refusal(reason: &str) -> String {
    match mismatch(reason) {
        Some(Mismatch::HostNewer) => {
            format!("{VERSION} the host has a newer version of the game. Get the same one to join.")
        }
        Some(Mismatch::HostOlder) => {
            format!("{VERSION} the host has an older version of the game. The host needs the same one as you.")
        }
        Some(Mismatch::Program) => {
            format!(
                "{VERSION} the host has another version of the game. Everyone needs the same one."
            )
        }
        Some(Mismatch::Rules) => {
            "The host plays with other rule files. Everyone needs the same copy of Master of \
             Orion 3, with the same mods."
                .into()
        }
        None if reason == "the game is full" => "The game is full.".into(),
        None if reason == LAUNCHED => {
            "The host has already launched this game. Nobody new can join it.".into()
        }
        None if reason == "the game has gone on" => {
            "The others have gone on without this computer.".into()
        }
        None => match reason.trim_end().ends_with('.') {
            true => reason.trim_end().into(),
            false => format!("{}.", reason.trim_end()),
        },
    }
}

/// The host's line about somebody it could not let in.
pub fn turned_away(e: &NetError) -> String {
    let why = match e {
        NetError::Refused(reason) => match mismatch(reason) {
            Some(Mismatch::HostNewer) => {
                format!("{VERSION} theirs is an older version of the game.")
            }
            Some(Mismatch::HostOlder) => {
                format!("{VERSION} theirs is a newer version of the game.")
            }
            Some(Mismatch::Rules) => "they have other rule files than the host.".into(),
            Some(Mismatch::Program) | None => {
                format!("{VERSION} theirs is another version of the game.")
            }
        },
        NetError::Io(e) => match trouble(e) {
            Trouble::Silent => "their computer did not answer.".into(),
            _ => "the connection to them was lost.".into(),
        },
        _ => "what called is not this game, or another version of it.".into(),
    };
    format!("A player could not join: {why}")
}

/// What the lobby says when `who` comes and every seat is taken.
pub fn no_room(who: &str) -> String {
    format!("{who} could not join: the game is full.")
}

/// What a host tells somebody who comes after LAUNCH.
pub const LAUNCHED: &str = "the game has been launched";

/// The host's line about somebody who came after LAUNCH.
pub fn too_late(who: &str) -> String {
    format!("{who} could not join: the players are already choosing their races.")
}

/// The host is lost before the game has begun.
pub fn lost_host(e: &NetError) -> String {
    match e {
        NetError::Io(_) => format!("{LOST} The host has left the game or cannot be reached."),
        NetError::Refused(reason) => refusal(reason),
        _ => "What the host's computer sent makes no sense here. Check that everyone has the same version of the game."
            .into(),
    }
}

/// The player `who` could not be sent the game that starts.
pub fn not_sent(e: &NetError, who: &str) -> String {
    match e {
        NetError::TooLarge { .. } => format!("The saved game is too large to send to {who}."),
        _ => {
            format!("The connection to {who} was lost as the game started. Create the game again.")
        }
    }
}

/// No room on the relay `at`, for a new game or, with a `code`, to join.
pub fn relay_failed(e: &NetError, at: &str, code: Option<&str>) -> String {
    let reason = match e {
        NetError::Refused(reason) => reason.as_str(),
        NetError::Io(e) => {
            return match trouble(e) {
                Trouble::Closed => {
                    format!("No relay runs at {at}. Check the address, and that the relay has been started.")
                }
                Trouble::Silent => format!("The relay at {at} does not answer. Check its address."),
                Trouble::NoWay => no_way(&format!("the relay at {at}")),
                Trouble::BrokenOff => {
                    format!("The relay at {at} broke off the connection. Check its address.")
                }
            }
        }
        _ => return format!("What answers at {at} is not a relay for this game."),
    };
    match code {
        Some(code) if reason.contains("no room with that code") => format!(
            "There is no room {code}. Check the code with the host: a room closes when its host leaves."
        ),
        _ if reason.contains("too many players waiting") => {
            "Too many players are joining that game at once. Try again in a moment.".into()
        }
        _ if reason.contains("the host has gone") => "The host has just left that game.".into(),
        _ if reason.contains("the relay is full") => {
            format!("The relay at {at} has no place for another game. Try again later, or use another relay.")
        }
        _ => format!("The relay at {at} turned this computer away. Try again in a moment."),
    }
}

/// The way into a game that waits for its players is gone.
pub fn entrance_lost(in_room: bool) -> String {
    match in_room {
        true => {
            "The connection to the relay was lost, and the room is closed. Create the game again."
        }
        false => "Players can no longer reach this computer. Create the game again.",
    }
    .into()
}

/// The port of an address to host on.
fn port_of(at: &str) -> &str {
    at.rsplit_once(':').map_or(at, |(_, port)| port)
}

/// A game cannot be hosted `at` an address of this computer.
pub fn cannot_host(e: &io::Error, at: &str) -> String {
    let port = port_of(at);
    match e.kind() {
        ErrorKind::AddrInUse => format!(
            "Another program on this computer uses TCP port {port}, perhaps a second copy of the game. Close it and \
             create the game again."
        ),
        ErrorKind::PermissionDenied => format!(
            "This computer does not let the game use TCP port {port}. Another program may hold it, or a security \
             program block it."
        ),
        ErrorKind::AddrNotAvailable => format!("This computer does not have the network address {at}."),
        _ => format!("This computer could not open TCP port {port} for the game. Check its network connection."),
    }
}

/// The search for games on the local network does not find this one, which
/// others can still join by its address.
pub fn not_listed(e: &io::Error, port: u16) -> String {
    let why = match e.kind() {
        ErrorKind::AddrInUse | ErrorKind::PermissionDenied => {
            format!("another program on this computer uses UDP port {port}")
        }
        _ => format!("this computer could not open UDP port {port}"),
    };
    format!("LAN players cannot find this game yet: {why}. They can join by this computer's IP address.")
}

/// The game's way in could not be opened again by the player who takes over,
/// `port` being where, or nothing for a relay's room.
pub fn not_taken_over(e: &NetError, port: Option<u16>) -> String {
    match (port, e) {
        (None, _) => "The host has left, and the game's room could not be opened again.".into(),
        (Some(port), NetError::Io(e)) if e.kind() == ErrorKind::AddrInUse => {
            format!("The host has left, and another program here uses the game's port {port}.")
        }
        (Some(port), _) => {
            format!("The host has left, and this computer could not open the game's port {port}.")
        }
    }
}

/// Why a turn could not be played and the network game ends: a line for the
/// chat panel and, where something helps, a second. `name` names an empire.
pub fn turn_stopped(e: &TurnError, hosting: bool, name: impl Fn(u8) -> String) -> String {
    const HOST_IT: &str =
        "To play on together, host the last save with RESUME GAME in MULTI-PLAYER.";
    match e {
        TurnError::Desync { empire, .. } => format!(
            "The turn came out different on the computer of {}.\n{HOST_IT}",
            name(*empire)
        ),
        TurnError::HostSaysDesync => {
            format!("The turn did not come out the same on every computer.\n{HOST_IT}")
        }
        TurnError::Cheat { empire } => format!(
            "The orders of {} are not those their computer announced.\n{HOST_IT}",
            name(*empire)
        ),
        TurnError::Net(NetError::Io(_)) if !hosting => "The host has left the game or cannot be reached.".into(),
        TurnError::Net(NetError::Io(_)) | TurnError::Alone => "The other players are gone.".into(),
        TurnError::Net(_) => format!(
            "What {} computer sent makes no sense here.\nCheck that everyone has the same version of the game.",
            match hosting {
                true => "another player's",
                false => "the host's",
            }
        ),
    }
}

/// Tells everyone that no empire of the resumed game has the name of `who`, who
/// was given `empire` (1.3, original bug 230).
pub fn no_empire_called(who: &str, empire: &str) -> String {
    format!(
        "No empire left in this saved game is called {who}: {who} gets {empire}. The host can give out the empires in the list."
    )
}

/// And that `who` gives up the empire they had to its own player.
pub fn empire_changed(who: &str, empire: &str) -> String {
    format!("{who} gets {empire} instead.")
}

/// Tells the players of a game's lobby which version it is played by, where that
/// is not the original's.
pub fn edition_played(edition: moo3_sim::Edition) -> Option<String> {
    let name = crate::menu::version_words(edition);
    (!edition.is_original()).then(|| format!("This game is played by version {name}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_net::{Message, Versions};

    /// Nothing of the program, the system or the wire shows in `said`.
    pub(crate) fn assert_plain(said: &str) {
        for technical in [
            "os error",
            "connection:",
            "buffer",
            "frame",
            "socket",
            "protocol",
            "refused",
            "relay:",
            "unexpected",
            "Hello",
            "desync",
            "hash",
            "commit",
            "Io(",
            "::",
            "{",
            "}",
            "[",
            "]",
            "  ",
        ] {
            assert!(!said.contains(technical), "{technical:?} in {said:?}");
        }
        for line in said.lines() {
            assert!(line.ends_with('.'), "{line:?}");
            assert!(
                line.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit()),
                "{line:?}"
            );
        }
    }

    fn versions(protocol: u16, build: u8, data: u8) -> Versions {
        Versions {
            protocol,
            build: [build; 32],
            data: [data; 32],
        }
    }

    /// Every error a connection can give.
    fn errors() -> Vec<NetError> {
        let kinds = [
            ErrorKind::ConnectionRefused,
            ErrorKind::ConnectionReset,
            ErrorKind::ConnectionAborted,
            ErrorKind::NotConnected,
            ErrorKind::AddrInUse,
            ErrorKind::AddrNotAvailable,
            ErrorKind::NetworkDown,
            ErrorKind::NetworkUnreachable,
            ErrorKind::HostUnreachable,
            ErrorKind::PermissionDenied,
            ErrorKind::BrokenPipe,
            ErrorKind::WouldBlock,
            ErrorKind::TimedOut,
            ErrorKind::UnexpectedEof,
            ErrorKind::InvalidInput,
            ErrorKind::NotFound,
            ErrorKind::Other,
        ];
        let mut all: Vec<NetError> = kinds.map(|k| NetError::Io(k.into())).into();
        // The system's own words, by number.
        all.extend(
            [10048, 10054, 10060, 10061, 11001, 98, 111]
                .map(|n| NetError::Io(io::Error::from_raw_os_error(n))),
        );
        let ours = versions(7, 1, 1);
        let others = [
            versions(8, 1, 1),
            versions(6, 1, 1),
            versions(7, 2, 1),
            versions(7, 1, 2),
        ];
        all.extend(others.map(|o| NetError::Refused(ours.mismatch(&o).unwrap())));
        all.extend(
            [
                "expected Hello",
                "the game is full",
                "the game has gone on",
                "relay: no room with that code",
                "relay: too many players waiting",
                "relay: the host has gone",
                "relay: the relay is full",
                "relay: that room is open already",
                "the relay gave another room",
                "the relay closed the room",
            ]
            .map(|r| NetError::Refused(r.into())),
        );
        all.push(NetError::Malformed("frame length 1".into()));
        all.push(NetError::TooLarge {
            kind: 17,
            len: 1 << 30,
        });
        all.push(NetError::Unexpected(Box::new(Message::Heartbeat {
            seq: 1,
        })));
        all
    }

    #[test]
    fn every_error_is_put_into_plain_words() {
        let at = "10.0.0.2:25711";
        for e in errors() {
            assert_plain(&host_unreached(&e, at));
            assert_plain(&turned_away(&e));
            assert_plain(&not_sent(&e, "Bo"));
            assert_plain(&relay_failed(&e, at, None));
            assert_plain(&relay_failed(&e, at, Some("K7Q2MX")));
            assert_plain(&not_taken_over(&e, Some(25711)));
            assert_plain(&not_taken_over(&e, None));
            // The relay's reasons come from the relay, not from a host.
            if !matches!(&e, NetError::Refused(r) if r.contains("relay")) {
                assert_plain(&not_let_in(&e, at));
                assert_plain(&lost_host(&e));
            }
            if let NetError::Io(io) = &e {
                assert_plain(&cannot_host(io, "0.0.0.0:25711"));
                assert_plain(&not_listed(io, 25711));
            }
            for hosting in [false, true] {
                let e = TurnError::Net(match &e {
                    NetError::Io(e) => NetError::Io(e.kind().into()),
                    NetError::Refused(r) => NetError::Refused(r.clone()),
                    e => NetError::Malformed(e.to_string()),
                });
                assert_plain(&turn_stopped(&e, hosting, |_| "Bo".into()));
            }
        }
        for e in [
            TurnError::HostSaysDesync,
            TurnError::Alone,
            TurnError::Cheat { empire: 2 },
        ] {
            assert_plain(&turn_stopped(&e, true, |_| "Bo".into()));
        }
        for said in [
            FAULT,
            STOPPED,
            NOBODY_HOSTS,
            HOST_SILENT,
            SAVE_UNREADABLE,
            SAVE_NEWER,
            SAVE_DIFFERS,
            NOT_STARTED,
        ] {
            assert_plain(said);
        }
        for typed in ["", "10.0.0", "nowhere"] {
            assert_plain(&no_such_address(typed));
        }
        for in_room in [false, true] {
            assert_plain(&entrance_lost(in_room));
        }
    }

    /// The host names its own version first; each side hears whose is newer.
    #[test]
    fn a_mismatch_says_whose_version_is_newer() {
        let (old, new) = (versions(6, 1, 1), versions(7, 1, 1));
        let old_host = old.mismatch(&new).unwrap();
        let new_host = new.mismatch(&old).unwrap();
        assert!(refusal(&old_host).contains("the host has an older version"));
        assert!(refusal(&new_host).contains("the host has a newer version"));
        assert!(turned_away(&NetError::Refused(old_host)).contains("theirs is a newer version"));
        assert!(turned_away(&NetError::Refused(new_host)).contains("theirs is an older version"));
    }

    /// The chat panel shows three lines, the last of which says that the game
    /// goes on alone.
    #[test]
    fn a_stopped_game_says_so_in_two_lines() {
        for said in [STOPPED, NOBODY_HOSTS, HOST_SILENT] {
            assert!(said.lines().count() <= 2, "{said}");
        }
        let cheat = turn_stopped(&TurnError::Cheat { empire: 2 }, true, |e| format!("E{e}"));
        assert_eq!(cheat.lines().count(), 2);
        assert!(cheat.contains("The orders of E2 are not"), "{cheat}");
    }
}
