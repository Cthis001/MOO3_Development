# Design: internet play through Steam or Discord (plan 9.46)

**Decision (cthis, 2026-12-24): on hold.** "We will stick to TCP/IP connections
with the game. Up to each player to open the ports to connect. Steam/Discord/Our
Relay will be on permanent hold until a requirement forces a change." So players
use LAN or IP Address, and the host opens TCP port 25711. When the host leaves, the
player who takes over listens on the same port, so to carry on over the internet
that player needs it open too; Multi-player Setup says both once a game is hosted,
and its "Room code" choice is hidden (`setup::ROOM_CODES`). Do not start anything below; it is kept in case
a requirement brings it back.

Written 2026-12-23 for cthis's decision on U-01: internet connections are
to be managed by Steam or Discord. Room codes (step 2) are built (plan 9.66); nothing
is written for Discord or Steam yet.

## What there is now

* **LAN** and **IP Address** in Multi-player Setup, over TCP.
* **A relay** (`moo3_net::relay`, the `moo3-relay` program, plan 4.9). The host
  opens a room and gets a six-character code; everyone connects out to the
  relay, so nobody opens a port on their router. The game uses it through
  Multi-player Setup's "Room code" (step 2). **Nobody runs a public relay yet**, so
  players need the address of one that a friend runs.

A game needs three things from the internet: a way to **find** each other, a way
to **invite**, and a way to **carry the bytes** past home routers. Turns are
small (orders and hashes), so speed hardly matters.

## What each offers

| | Our relay | Discord Social SDK | Steam (Steamworks) |
|---|---|---|---|
| Find each other | A code passed by hand | Friends see the game in a player's status | Lobbies, public or friends only, that can be listed |
| Invite | None | Invites built on the status: a party and a join secret | Invites in the Steam overlay; accepting one can start the game (`+connect_lobby`) |
| Carry the bytes | Yes, through a machine someone runs | **No.** Its lobbies are for text and voice, and the game keeps its own networking | Yes: peer-to-peer connections, relayed by Valve's network |
| Past home routers | Yes | Only with our relay | Yes |
| Cost | A small public server | None found | 100 US dollars an app, returned after 1,000 dollars of sales |
| What cthis must set up | The server | A Discord application | A Steamworks partner account and an app on Steam |
| What players need | Nothing | A Discord account | A Steam account and the game on Steam |
| Library in Rust | Ours | Not looked for yet; the SDK is a C++ library, so a binding may be ours to write | `steamworks` crate (MIT or Apache; Valve's own library has its own terms) |

Discord limits lobby messages to 100 every two hours for the whole application
until it approves more, so carrying turns in lobby messages is not an option.

**Not checked:** the terms for shipping each company's library with a game that
is free, and whether Valve would accept this game at all. It uses the name and
the player's own files of a game whose rights are someone else's. That question
comes before any money is spent on Steam.

## Recommendation

**Discord for invites, our relay for the bytes. Steam only if the game is ever
released there.** Discord needs no store page and works with the relay already
built; Steam does more by itself, but only for a game on Steam.

## The design

1. **One place to plug a service in.** Not needed for room codes: a relay's
   connection is a TCP stream too, so `moo3_client::net` only chooses where it
   comes from (`HostAt`, `JoinAt`). A Steam connection would need more:
   `Connection` holds a `TcpStream`, and would become a small trait (read, write,
   time out, close). The handshake, commit and reveal, and hashes would not change,
   so no service is trusted with more than the relay is now.
2. **Room codes in the game: built (plan 9.66).** Multi-player Setup's CONNECTION
   box has a third way, "Room code", where the original's closed service was, with a
   box for the code and one for the relay's address, kept in `Settings.ini`
   (`relayAddress`; port 25712 unless one is given). CREATE GAME opens a room and
   its code goes in the box and the chat lines; REQUEST JOIN takes a code. A player
   who drops comes back with the same code. When the host leaves, the player who
   takes over opens the same room again, so the others find them there. The host's
   line to the relay says something every 45 seconds, so that a home router does not
   drop it during a long turn.
3. **Discord on top.** While a game waits for players, the player's Discord status
   carries the party (its size and most) and a join secret made of the relay's
   address and the room code. Accepting an invite fills in the same code and
   presses REQUEST JOIN. Nothing else goes to Discord: no orders, no saves.
4. **Steam later, if at all.** A Steam lobby replaces the room, and a Steam
   connection is another case of the trait in step 1.

Both services are optional features of `moo3-client`, off when their library or
account is missing: LAN, IP address and room codes always work. The core, sim,
data and headless crates never depend on them.

**The secret is a key.** Whoever has a room code can ask to join, as now. The host
still sees each player before LAUNCH.

## What cthis would decide if this comes back

1. Discord with the relay, as recommended, or Steam.
2. Who runs the public relay, and where.
3. For Discord: making the application in cthis's own account. Its id is public
   and goes in the game; its secret is not needed and must not go in the
   repository.

## Sources

Read as search extracts on 2026-12-23; read the pages in full before building.

* Discord: [communication features](https://docs.discord.com/developers/discord-social-sdk/core-concepts/communication-features),
  [managing lobbies](https://docs.discord.com/developers/discord-social-sdk/development-guides/managing-lobbies),
  [managing game invites](https://docs.discord.com/developers/discord-social-sdk/development-guides/managing-game-invites.md),
  [proximity voice guide](https://docs.discord.com/developers/game-development/how-to-add-proximity-voice-chat-to-your-game)
  (the lobby is separate from the game's session)
* Steam: [Steam Datagram Relay](https://partner.steamgames.com/doc/features/multiplayer/steamdatagramrelay),
  [ISteamMatchmaking](https://partner.steamgames.com/doc/api/ISteamMatchmaking),
  [app fee](https://partner.steamgames.com/doc/gettingstarted/appfee)
* Rust: [`steamworks` crate](https://docs.rs/steamworks/)
