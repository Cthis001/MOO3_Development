# How the original processes a turn and syncs multiplayer

Findings from the first Ghidra pass on the GOG v1.25 `moo3.exe` (Ghidra 12.2,
2026-12-10). Written in our own words from reading the decompiled code; no
decompiled code is kept in the repo. Addresses are virtual addresses (image
base `0x400000`) so later passes can find the same spots. Builds on
`exe-first-pass.md` and `original-install-map.md`.

## TL;DR

* A turn is a **16-step state machine** (`tGameStateProcessGameTurn`). The
  order is: collect orders, reveal keys, apply orders, AI, **space combat,
  bombardment, ground combat, and only then "aging the galaxy"**
  (production, growth, research, eliminations), then autosave.
* Multiplayer is **deterministic lockstep with commit-reveal**. Each player
  sends their turn's orders zlib-compressed and XOR-encrypted with a secret
  8-byte key. Only after the host has every player's buffer are the keys sent
  out, so nobody can read an opponent's orders before committing their own.
  Then every PC decrypts all buffers and runs the same simulation.
* Orders and network messages are all **"events"** identified by an 8-character
  tag (`EPCMDBUF`, `PCMDBUFK`, `ChatMesg`, `AICMD  0`...). 46 are registered
  at start-up. The **AI issues exactly the same command events as a human**.
* Wire format: TCP, every message is a 4-byte length then the event, all
  integers **big-endian** (the code byte-swaps on PC, a leftover of the Mac
  version). The host relays messages for clients (star topology).
* Each turn the RNG is reseeded from three seeds kept in the game state and
  fills a **3,072-byte table of random bytes**; combat draws from it by index.

## The turn state machine

`tGameStateProcessGameTurn` (vtable `0x91f654`) keeps a step counter at
`this+8`. Its update method (`0x4d2390`) runs one step per frame and advances
the counter when the step is finished, so the UI and network keep running
during a long turn. Steps that wait on other machines show the wait screen
(`GWTITLE1-7`) and send a "generic wait" event with the tag in quotes below.

| Step | What happens | Where |
|---|---|---|
| 0-1 | Start; clear the wait screen. | |
| 2 | **Collect orders** (`waitProc`). Host waits for each remote human player's encrypted command buffer. | `0x4ac3c0` |
| 3 | **Reveal keys** (`waitKeys`). Each player's 8-byte key is broadcast as a `PCMDBUFK` event. | `0x4a6350` |
| 4 | **Restore the snapshot** step 14 took (`0x4b0070`), then **refill the 3,072-byte random table** from its three seeds, which gives step 14's table again ("Random numbers per turn"). | `0x4ac0a0`, `0x4ae660` |
| 5 | **Apply orders**: for each of 32 player slots, XOR-decrypt then zlib-inflate the buffer, parse its events and queue them; run every queued command (two virtual calls each, apparently check then execute); **turn number +1**; then a per-empire update. | `0x4d0a20` -> `0x4a6480`, `0x4a66e0`, `0x4ac530` |
| 6 | **Empire/AI phases**: five passes over all 32 empires, each pass calling the next of five phase methods on a sub-object at `tEmpire+0x26c` (probably its `tAIEmpire`), so every empire finishes phase N before any starts phase N+1. | `0x4d21f0` |
| 7 | **Find battles** (`scbtInit`): for every system, collect the empires present and pair up those at war; create one space-combat record per conflict (records sized `0x188`, one float per combat read from the random table). | `0x4d0a50` |
| 8 | One method is called on every fleet of every empire (not identified yet; movement or combat readiness are candidates); then **run space combat** if enabled. | `0x4d2020` |
| 9 | **Bombardment** done (`bombDone`). | |
| 10-13 | **Ground combat**: set up (`gcbtInit`), resolve for non-AI participants, wait until all are finished, clean up (`gcbtDone`). | `0x4d2080`-`0x4d2100`, `0x59c5e0` |
| 14 | **Aging the galaxy** (`ageGDone`): per-empire end-of-turn updates, galaxy-wide updates (several passes over all empires and planets), then **elimination / game-over checks** per empire, then a snapshot of the whole game (`0x4ac000`), then the refill of the random table. | `0x4ac190` |
| 15 | **Autosave** to `SaveGameFiles:AutoSaveHistory:AutoSave_%05d.gam`, on every machine ([save-files.md](save-files.md)). | `0x4b1390` |
| 16+ | Turn finished, back to `tGameStatePlayingGame`. | |

Steps that "wait" call a barrier (`0x4d09c0`) that sends the wait event to
the local player and every remote human (player type 3), so all machines move
through the phases together.

**Design notes for the rewrite**

* Combat resolves on positions **after** movement but **before** production
  and growth. But what planets finish with the money they already have is
  bought in the step after the orders (`0x4ac530`), before the battles are
  found (`0x4d0a50`), so a ship finished this turn fights this turn (plan
  8.1, 2026-12-27; the port built after the battles until network protocol
  68).
* The empire update is split into **five ordered phases run across all
  empires**, not one empire at a time. That ordering is what keeps results
  independent of empire index, and is worth copying.
* Next pass: name the five phase methods (vtable slots `0xcc`-`0xdc` of
  the object at `tEmpire+0x26c`) and the galaxy-wide calls inside "aging the galaxy"
  (`0x6baba0`, `0x6b6260`, `0x5be770`, `0x6b9750`, `0x403a10`...), which
  hold production, population growth and research.

## Events: one mechanism for orders and messages

Every order and network message is an object derived from a common event base
(`tEventBase`). At start-up `0x417070` registers each event class with an
8-character tag, its object size and a routing flag. A factory (`0x6004b0`)
builds the right object from a tag when reading a buffer or socket. Some of
the 46 tags:

| Tag | Class | Use |
|---|---|---|
| `StrtInfo` | `tStartUpInfo` | Lobby / game set-up info. |
| `GlxyCnfg`, `PlryCnfg` | `tGalaxyConfigChoices`, `tPlayerConfigChoices` | New-game settings. |
| `EPCMDBUF` | `tEncryptedPlayerCommandBuffer` | One player's orders for a turn. |
| `PCMDBUFK` | `tPlayerCommandBufferEncryptionKey` | That player's key, sent after all buffers are in. |
| `AICMD  0`..`AICMD  5`, `AICMD  B` | `tAICommand*` | Orders with 0-5 arguments or a data buffer. Used by **both humans and AI**. |
| `ChatMesg` | `tChatMessage` | Chat. |
| `PingEvnt`, `ConnPing`, `ConnRprt` | `tQueryPing`, `tConnectionPing`, `tConnectionReport` | Latency and connection health. |
| ` GenWait` | probably `tGenericWaitEvent` | Phase barrier (see above). |
| `FileCopy` | file-copy event (used by `tGameStateFileCopy`) | Host sends a save game to clients when resuming. |
| `SchdActn`, `GrdSched`, `CombRslt`, `BombDone`, `BOMBPLNT`, `LANDGFRC`, `LANDCLNY`, `GRNDCMBT` | combat scheduler and results | Who fights where, ceded battles, results. |
| `CreatTsk`, `AddShips`, `SetTskTg`, `TFRetret`, `StWpnEff`, `VisEffct`... | `tSCD_*` | Real-time space-combat events. |
| `SCbtDCon` | `tSpaceCombatDisconnectEvent` | A player dropped during combat. |

The routing flag (low two bits) says whether an event is handled locally,
sent to the network as well, or only sent. Events also carry a list of
recipient player IDs.

### Serialised layout

All multi-byte numbers are big-endian on the wire (helper `0x6eb550` swaps
on little-endian PCs).

* **Event header**: 8-byte tag, 1-byte recipient count, then that many
  2-byte player IDs.
* **`EPCMDBUF` body** (after the header): 1-byte player slot, 2-byte turn
  number, 4-byte uncompressed size, 4-byte payload size, then the payload
  (zlib 1.1.3 stream, XOR'd with the player's repeating 8-byte key).
* **Decrypted payload**: a run of events back to back, each an 8-byte tag
  followed by that event's own fields. This is the player's whole list of
  orders for the turn.
* **TCP framing** (`0x76b390`): 4-byte big-endian length, then the bytes.

The "encryption" is a repeating-key XOR. It only hides orders until the keys
are revealed; it is not real security.

### Routing

The host is the hub. A client sends to the host; the host forwards each event
to every recipient in its list except itself (`0x6fb020`). Local delivery
follows the event's routing flag.

## Random numbers per turn

Besides the per-call Wichmann-Hill generator described in `exe-first-pass.md`:

* The game state holds the three seeds (`+0x18`, `+0x1c`, `+0x20`).
* Steps 4 and 14 refill the table (`0x4ae660`): a generator of its own,
  started from the seeds, draws 3,072 integers in `[1, 256)` into the table
  at `+0x34`; its state after them becomes the new seeds, with nothing mixed
  in. Then the **shared stream** (pointer at `+0xb0`) starts from entry 0.
  Step 4 undoes step 14's refill first (it restores the snapshot), so the
  seeds move one refill a turn. Checked: 83 of 83 pairs of saves a turn
  apart, and all 88 saves (4 games, to turn 200) are as many refills from
  their game's first seeds as their turn number.
* Code that needs randomness during the turn can read from that table by a
  deterministic index (combat records use their combat ID modulo 1024), so
  the result does not depend on how many draws other code made first.

### After a reload

Traced 2026-12-24 (plan 9.91), from the code and the saves above.

* Saves are written from the snapshot (`0x4afe90`), and loading keeps the
  saved seeds (`0x602950`, `0x4ac6c0`). Every turn is played from a snapshot
  anyway. So **the same save with the same orders gives the same turn**
  after a fresh start of the game, unless a space battle is fought by hand,
  which depends on timing. QA saw both halves in the original (2026-12-24):
  the same first SitRep page after two fresh starts, another one when the save
  was loaded again from the GAME MENU.
* **Loaded again without closing the game, a turn can differ** (bug 157). The
  dice start the same, but the list sorts choose their pivots for 21 items or
  more by a counter of their own that starts at -4 with the program and that no
  load resets (30 sorts; for example military build orders `0x639e80` with
  `0x959578`, warship deployment `0x63a140` with `0x959570`, the reserve
  `0x5a4650` with `0x9592cc`). Equal items then come out in another order,
  which can change a computer player's choices and so the later dice. That the
  counters survive is read from the code; that they cause what QA saw is
  inferred, not tested. **The port leaves this out:** a load from any menu
  plays the same, since machines in a network game must agree whatever each
  one played before.
* **Other orders shift most other dice**, everybody's: these steps draw one
  after another on the shared stream, so a roll more or less in one moves
  all that follow: answers to messages (`0x5bea10`), military scrapping
  (`0x632850`), the spies' budget and phases, random events (`0x6baba0`) and
  what they give, the senate (`0x5c25c0`), leaders (`0x673250`), forced
  labour (`0x683560`), lost labourers (`0x682c68`), expeditions, research
  projects (`0x55e400`, `0x55ffc0`), unrest (`0x6864d0`) and diplomacy
  (`0x5b2420`; trade agreements roll 1 to 200 a turn, `0x5ca150`).
* These start from a table entry of their own, so other orders do not shift
  them: each computer player (`0x9d8ec8`, by slot), ground battles and
  planet destruction (by planet), scrapping for lack of money (`0x6a4580`),
  growth (`0x6b6340`), migration (`0x6b7000`), a breakaway empire's founding,
  the set-up of space battles.
* The clock (`0x61a820`) reaches a generator only through `0x6f64b0` given
  no seeds: a new game's first seeds, and the screens' own dice
  (`0x9d8bf4`). No table entry is 0.

The port does the same: the shared steps draw on one stream a turn
(`GameState::take_dice`), started from the seed and the turn, and the rest
have streams of their own. The port's steps run in its own order, and its
numbers are not the original's.

## What this means for our multiplayer design

* **Keep commit-reveal**: clients send a hash or an encrypted copy of their
  orders, and the host only releases plain orders once all are in. Use real
  crypto (e.g. send `hash(orders)` first, then orders) instead of XOR.
* **Commands as data**: model every player action as a serialisable command
  with a stable tag, and make the AI emit the same commands. That gives us
  replays, save-and-resume and testing for free.
* **Phase barriers**: the original synced on named phases (`waitProc`,
  `scbtInit`, `gcbtDone`, `ageGDone`). We need the same for real-time combat
  inside a turn.
* **Little-endian is fine**: we do not need to be wire compatible with the
  original, so we can pick our own format (e.g. little-endian with a
  version byte).

## What a LAN game sends (plan item 2.12)

cthis played the original between two PCs on 2026-12-17: the host on
Windows, a client under Wine on Linux, eight computer empires, three turns
and a task-force move. A tcpdump capture on port 25711 (kept in the RE
workspace, not in git) was read with `tools/re/lan_capture.py`. It confirms
the static findings above and adds these.

**Discovery (UDP 25711).** A machine on the LAN screen broadcasts one byte,
`B`, to 255.255.255.255:25711 about every 2.5 seconds. A host answers each
by unicast with 128 bytes: `R`, the game's name (ASCII, padded with zeros)
and set-up fields; part of the rest is uninitialised memory.

**Framing.** Every TCP message is a 4-byte big-endian length that does
not count itself, then one event. The event's 8-byte tag is stored with
its bytes reversed (`gniPnnoC` on the wire is `ConnPing`). Then come a
1-byte count and that many 16-bit player ids: **the first is the sender**
(1 = host, 2 = the client; 0 while the client has no seat), the rest the
recipients. All numbers are big-endian.

**Lobby.** The client sends `StrtInfo` with the game data set path and its
player name; the host sends `StrtInfo` updates (game data set, game name,
"slot|name|" lists), `EdRtGrup` (race-group edits), `GlxyCnfg` (galaxy
settings, 94 bytes) and each side a 950-byte `PlryCnfg`.

**Heartbeat.** `ConnPing` carries two floats and a byte: the sender's clock
in seconds and 0 for a request, or the requester's clock, the answerer's
clock and 1 for an answer. Pings went every 5 seconds in the lobby and
every 10 seconds in the game.

**A turn.** Seen on all four turns:

1. Each human's machine sends its own `EPCMDBUF` when the player ends the
   turn. The host sends one `EPCMDBUF` **for every empire it runs**: its
   player, the New Orions (slot 0) and every computer empire (slots 24 to
   31 here). The computer empires' orders are made on the host only and
   sent like a person's; the client does not run their AI.
2. As soon as a machine holds every buffer of the turn, it sends its keys
   (`PCMDBUFK`: slot, 16-bit turn, 32-bit length 8, the 8 key bytes), the
   host all ten in one packet. Each buffer has a **new key every turn**,
   and every key byte is two nibbles from {5, 6, 9, 10}, as `0x6fb860`
   makes them.
3. `GenWait` events mark the phases: a slot byte, the phase tag reversed
   (`waitBuld`, `waitProc`, `waitKeys`, `scbtInit`, `bombDone`, `gcbtInit`,
   `gcbtDone`, `ageGDone`) and a byte that is not set (it varies with the
   same phase). The host sends one per phase for each empire it runs; the
   client one per phase for its own slot.

The host does not echo the client's buffer back to it.

**Orders.** All 44 buffers XOR-decrypt with their key and inflate to their
stated size, and parse to the end as the `AICMD` layout in
`orders-espionage-aging.md`: tag (bytes reversed, `1  AICMD` for `AICMD  1`
and so on), a recipient count of 0, target and second object, flag, type,
then the arguments. 18 to 71 orders per buffer. Every empire re-sends its
settings each turn: types 57, 58, 59 and 60 make up most of each buffer,
in sets of six or four orders that differ in an index argument. Types
46, 47 and 55 appear on the first turn only, three per starting task
force; 47 is `AICMD  B` and carries the task force's name ("Scout Task
Force", "Colony Task Force"), so these set up the starting fleets. The host
player's move of all three task forces to one star shows up as type 64
with arguments (10, 1) on each of the three task forces (after a (-1, 0)
for each); taking 64 as "set destination" is a guess.

**For the port.** The rewrite does not need to talk to the original, and
`docs/design/multiplayer-protocol.md` keeps its own choices. The one real
difference: the original sends the computer empires' orders from the host,
where the port has every machine compute them inside the deterministic
turn. Both keep all machines in step; the port's way sends less and does
not trust the host with the AI. Nothing in the capture asks for a change.

## The port between two PCs (plan item 4.11)

On 2026-12-18 the port played a LAN game against itself between the same two
PCs as 2.12: the host on Windows, the guest under Wine on
Linux, both running one build (the branch
`claude/title-turn` at `5342abd`, one commit on top of `main`). Everything
was done through the screens: MAIN MENU, MULTI-PLAYER, CREATE GAME, LAUNCH,
CHOOSE PLAYER RACE and START NEW GAME on the host; MULTI-PLAYER, the IP
address boxes and REQUEST JOIN on the guest. Defaults otherwise (8 computer
players, 2-arm large galaxy).

**What worked.**

* Joining by typed address, choosing races on both machines (Human, Evon),
  and the start: both machines opened turn 1, the host as empire 1 and the
  guest as empire 2.
* Turns 1 to 4 in step. Whoever ended first saw the waiting screen
  ("Waiting for the other players to end their turn") until the other ended
  too; the next turn opened on both about 4 seconds later. The window titles
  agreed with the screens' turn counter on both.
* Drop: during turn 4, with the host's turn already ended, the guest's window
  was closed. The host went on to turn 5 within about 5 seconds (the
  computer played empire 2's turn).
* Rejoin: the guest started the port again and joined by address. It went
  straight into the running game as empire 2 at turn 5 (no race screen), and
  its chat said "Player has rejoined the game." Turns 5, 6 and 7 were then
  played in step, with no desync or hash message.

**Bugs found** (none fixed here):

1. LAN discovery does not work between the two PCs. With LAN chosen the
   host's beacon listens on UDP 25711 and answers a probe sent to its own
   address, to 127.0.0.1 and to 255.255.255.255 from the same PC, and a
   unicast probe from Linux to the host's address is answered too. But the
   guest's broadcast probes (to 255.255.255.255 and to the subnet's broadcast address) get no
   answer, so AVAILABLE GAMES stays empty and joining by address is the only
   way in. Windows Firewall allows the program on UDP and TCP (Private
   profile, which the network is). The original's broadcasts from the same
   Linux PC did reach the Windows host in 2.12, so the network passes them;
   the cause is on the Windows side of the port and not found yet.
2. In a first game the guest went back to the setup screen from the running
   game and then could not join again: the host said "the game is full". The
   host still held its seat. A seat is dropped for silence only while the
   host holds nothing from it (`listen_seat`: `held.is_empty() &&
   silent()`), and that guest had sent its turn's orders before it left. Even
   after the host's next turn the join was still refused. In the same game
   one TURN press on the host moved it from turn 2 to turn 4. Neither is
   traced; closing the window (above) is the way that works.
3. The IP address boxes: a `.` moves to the next box as well as the box
   filling up, so typing a whole address skips a box; typing the address
   quickly once dropped the guest back to the main menu; the boxes are empty
   again after a restart. The player name stays "Player" (on the host,
   typing into the name box did not take either), so both players were
   "Player".
4. After the rejoin the guest's turn 6 sitrep showed in red "An order was
   refused: IssuerIsAi": the guest's first orders came while its empire was
   still the computer's. The design hands the empire back at the next turn,
   so orders from the turn the guest rejoins in should wait or be dropped
   quietly.
5. The chat panel opens by itself on a drop and a rejoin. On the guest it
   covers the sitrep, and its tab does not fold it (the backquote key does).
   On the host it opens empty: the "left" and "rejoined" lines the design
   promises are not in it.

**Compared with the original's LAN game (2.12).**

| | The original | The port |
|---|---|---|
| Discovery | `B` (1 byte) broadcast to 255.255.255.255:25711 every 2.5 s while on the LAN screen; 128-byte `R` answer by unicast | `MOO3?` and the protocol number, broadcast once per REFRESH SERVERS; an answer with the game's name, seats and TCP port. Between these PCs only a unicast probe was answered (bug 1) |
| Connection | one TCP connection on 25711 | the same |
| Heartbeat | `ConnPing` every 5 s in the lobby, 10 s in the game; nobody is dropped for silence ([below](#a-player-who-says-nothing)) | `Heartbeat` every 2 s; a player silent for 60 s is dropped, 15 s in the lobby |
| Turn exchange | each person's machine sends its encrypted `EPCMDBUF`; the host also sends one for the New Orions and every computer empire, which only the host's AI makes | each machine sends a commitment, then its orders when the host asks; computer empires' orders are not sent, as every machine runs the same AI |
| Keys | once a machine holds every buffer it sends the keys (`PCMDBUFK`), new each turn | the reveal: the orders and their salt, checked against the commitment |
| Waits | `GenWait` per empire per phase | the waiting screen until everyone has ended the turn; seen on both PCs |
| Drop and rejoin | not tried in 2.12 | worked by closing the window and joining again (bugs 2, 4, 5) |

## A player who says nothing

Read in the code 2027-01-01 (not watched with two originals). **The original waits for a silent player without
limit, and tells nobody.**

* The network pump (`0x76ac10`) ends a connection only when `recv` gives less than 1: closed or broken. Nothing in it
  looks at how long a player has said nothing.
* A connection that ended: `0x6fb3e0` marks the player and takes them out; `0x4c6ac0` shows `MLTPLRDC` and hands the empire
  to the computer; `0x4b6c80` and `0x4da610` (`tSpaceCombatDisconnectEvent`) cede their battles that are not decided
  (`0x475350`). For a guest whose host is lost, `0x4c4db0` and `0x4da670` leave the game.
* The pings (`0x4a5f10`) measure the delay and no more: a guest sends one every 5 s (`0x900930`), the host every 10 s
  (`0x900948`). `0x4a52c0` adds up the answers, and `0x6fbef0` sends the figures on every 15 s (`0x900950`). That an answer is missing is not
  noticed. The function also has a guest's reconnect to the host, which seems never to run: `0x6fade0`
  takes the player's record out first.

So a computer that stands still holds an original game up for as long as its system keeps the connection, and the others see only
who has not ended the turn. The port's minute, and its words for a silent player, are its own
([plan](../plans/frozen-players.md)).

## Open questions for the next pass

1. ~~Where the 8-byte keys are generated~~: `0x6fb860`, a new key per
   buffer per turn (seen in the LAN capture).
2. The five AI phase methods and the "aging the galaxy" calls (production,
   growth, research, morale).
3. Payload layout of each `AICMD` variant and the list of command IDs inside
   them (the real order types: build, move fleet, set taxes...).
4. Real-time space combat tick rate and how `tCombatSchedulerActions` decides
   who watches or cedes a battle.
