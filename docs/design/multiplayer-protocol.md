# Multiplayer protocol design

Plan item 4.1. This is the design the multiplayer crates (4.2 to 4.10) are
built against. It keeps what worked in the original (deterministic lockstep
on per-turn order buffers, commit before reveal, the host as relay) and fixes
what did not (a guessable XOR "key", no desync check, the game ending for
everyone when the host leaves).

Background: [`turn-and-multiplayer.md`](../reverse-engineering/turn-and-multiplayer.md)
and [`orders-espionage-aging.md`](../reverse-engineering/orders-espionage-aging.md).

## Goals

1. Up to 16 human players, the host among them (32 empire slots in total, the
   rest AI), over LAN and direct IP. The original's code enforces 16
   (`0x4a88d0`), while its readme and old online listing say 8; internet play through a relay later (4.9).
2. Simultaneous turns: everyone plans at once, then all orders resolve
   together.
3. Nobody can see an opponent's orders before committing their own.
4. Every machine computes the same game. A divergence is detected the same
   turn and repaired without ending the game.
5. A player who drops is handed to the AI and can rejoin. Losing the host
   does not end the game.
6. Resume from any save, with the host sending the save to clients.

Non-goal: hiding game state from a modified client. Like the original, every
machine simulates the whole galaxy, so fog of war is enforced by the
frontend, not the network. A host-authoritative mode that only sends each
player what they can see would fix that, and is listed under "Later".

## Model: deterministic lockstep on turns

The simulation is a pure function:

```text
state(turn N+1) = advance(state(turn N), orders of every empire for turn N)
```

Only orders cross the network, never game state (except to repair a desync
or to bring a joining player up to date). For that to work, `advance` must
give bit-identical results on Windows, macOS and Linux, on any CPU.

### Determinism rules for `moo3-sim`

These are binding for all sim code and are checked in review.

| Rule | Why |
|---|---|
| Game quantities are fixed point (48.16 in an `i64`, as in the original), not `f32`/`f64`. | Float results can differ with compiler flags, fused multiply-add and library maths (`sin`, `sqrt`, `powf`). Integer maths cannot. |
| Floats are allowed only in presentation (frontend, logs) and in one-off setup code whose result is rounded to fixed point before it enters the state. | Keeps any float difference out of the state. |
| No `HashMap`/`HashSet` iteration in the sim; use `BTreeMap`, `Vec` or sorted keys. | Hash iteration order is randomised per process. |
| No clock, OS RNG, thread scheduling or file system access inside `advance`. | Each would differ between machines. |
| Every random draw comes from the game state's RNG streams (below). | |
| Empires are processed in phases across all empires (phase 1 for every empire, then phase 2, ...), never one empire start-to-finish, and orders within a phase are applied in a defined order (below). | Results must not depend on slot number by accident. The original did the same. |
| Parallel code may only compute values that are then combined in a fixed order. | |

Current code that needs adjusting under these rules: `GameRng::next_f64` /
`range_f64` and `math::Vec2` use `f64`. They are fine for galaxy layout only
if positions are rounded to fixed point before being stored; that change is
part of 3.1 and 3.2.

### Random number streams

The game state holds one master seed. As in the original, most steps of a
turn draw one after another on one stream derived from `(master seed,
turn)`, so an order that adds a roll shifts the later ones (plan 9.91);
every machine has the same orders and so the same rolls. Computer players,
battles, growth and migration draw from streams of their own derived from
`(master seed, turn, subsystem id, object id)`, for example combat in system
17 on turn 40. The original starts those from its 3,072-byte per-turn random
table.

The state hash (below) includes the master seed and the turn, so a stream
mismatch shows up as a desync, not as silent drift.

## Commands

Every action a player or the AI can take is a `Command` value (plan item
3.3). There is no other way to change the game.

* A command names its target by a stable object handle (empire, kind,
  index, generation), like the original's 32-bit IDs. A command whose target
  no longer exists, or whose generation does not match, is dropped and
  reported, never applied to the wrong object.
* Commands are validated when applied (owner check, affordability, range),
  on every machine, with the same result. A client cannot do anything the
  rules do not allow, whatever it sends.
* Order of application within a turn: by phase, then by empire slot, then
  by the order the player issued them. Commands that replace earlier ones of
  the same kind (the original's "same order" rule in its 104-entry command
  table) are collapsed when the buffer is built, before it is committed.
* The AI produces the same `Command` values as a human, from the state at
  the start of the turn, inside `advance`. Because the AI is part of the
  deterministic sim, AI orders are never sent over the network: every
  machine computes them. A dropped human's empire is switched to the AI by
  a `SetController` command, which every machine applies at the same turn.

A turn's orders for one empire are a `CommandBuffer`:

```text
CommandBuffer { empire: u8, turn: u32, commands: Vec<Command> }
```

## Turn flow

```text
          planning                  commit           reveal          resolve
client  ── build orders ──▶ Commit(hash) ──▶   ◀── RevealRequest   
                                              Reveal(buffer, salt) ──▶
host    ── collects Commits ── all in? ──▶ RevealRequest to all ──▶ checks
                                              ──▶ TurnOrders(all buffers + salts)
all     ────────────────────────────────────────────────▶ advance() ──▶ StateHash
host    ── compares hashes ──▶ TurnOk or Desync
```

1. **Planning.** Each player edits orders locally. Nothing is sent. A
   player can mark "turn done" and undo it until the commit deadline.
2. **Commit.** On "turn done" the client sends
   `Commit { turn, empire, hash }` with `hash = SHA-256(encode(buffer) ||
   salt)` and a fresh 32-byte random `salt`. The host forwards each commit to
   everyone, so the host is bound by its own commit too.
3. **Reveal.** When the host holds a commit for every human empire still in
   the game (or the turn timer runs out, see "Dropped players"), it sends
   `RevealRequest { turn }`. Each client answers
   `Reveal { turn, empire, buffer, salt }`. Once commits are in, revealing
   gives no one an advantage, since commits cannot change.
4. **Distribute.** The host checks every reveal against its commit and
   broadcasts `TurnOrders { turn, buffers, salts }`. Each client checks
   every hash again itself, so a cheating host is caught too.
5. **Resolve.** Every machine runs `advance`. Real-time space combat, when
   players choose to fight it themselves, happens inside this step (see
   "Combat").
6. **Verify.** Every machine sends `StateHash { turn, hash }` of the new
   state. The host compares them and broadcasts `TurnOk { turn }`, or
   starts desync repair.

The host is a player like any other. Its own commit goes out to the others
before any reveal, so it gains nothing from being the relay.

## State hash and desync repair (4.2)

* `hash = SHA-256(canonical encoding of the whole game state)`. Canonical
  means fields in a fixed order, maps sorted by key, no padding or pointers.
  The save-game encoding is the canonical encoding, so the hash is simply
  the hash of the save bytes.
* Alongside the full hash, each machine keeps per-subsystem hashes
  (galaxy, each empire, fleets, RNG streams) for the last few turns, so a
  desync report can say where the states diverged.
* On a mismatch the host's state is taken as correct (a majority vote can be
  added later; with 2 players there is no majority). The host pauses the
  game, sends `Resync { turn, save }` to the machines that differ, and they
  load it and continue. Both sides write a desync report (subsystem hashes,
  the turn's orders, build id) to a local folder so the bug can be replayed
  from a save and fixed.
* CI runs the multiplayer soak test (4.10) on all three OSes and compares
  hashes across them, which catches platform differences before players do.

**Built (4.2).** `GameState::state_hash` gives the full hash, one per
subsystem (`header`, `galaxy`, `empires`, `fleets`, `fog`, `leaders`) and
one per empire. These are 64-bit FNV-1a over a fixed field order
(`moo3_core::hash`), not SHA-256 of the save: there is no save encoding
yet, and a desync check does not need a cryptographic hash. When saves
exist (7.1) the full hash can move to the save bytes. Every random draw
counts on a per-thread counter (`moo3_core::rng::draws`); the state keeps
the count for the last turn and hashes it in `header`, so a machine that
drew a different number of times is caught even if its state still
matches. `moo3_sim::desync` compares two hashes and names the differing
parts, empire slots and draw counts, keeps the last few turns' hashes
(`HashHistory`), and renders the local report (`DesyncReport`). The
headless runner's `--verify` plays a second copy in lockstep and compares
every turn; CI runs it. Sending `StateHash` and `Resync` is 4.3 and 4.6.

## Combat inside a turn (4.8)

The original runs real-time tactical combat inside the turn, between
"find battles" and bombardment. Our options:

* **Auto-resolve** (default and first to ship): combat is part of
  `advance` and needs no network traffic.
* **Played battles**: the players in a battle play it out in real time;
  everyone else waits or watches. This runs as a nested lockstep: a fixed
  simulation tick (start with 10 ticks a second), each participant sends its
  inputs for tick `t + d` (input delay `d`, about 100 ms), and the tick only
  runs once every participant's inputs for it are in. The battle result is
  then part of the turn, and the state hash covers it. A player who drops
  mid-battle is handed to the AI for the rest of the battle (the original's
  `SCbtDCon` event).

**Built (4.8, pass 205).** Not a tick lockstep: a battle is worked out
whole inside `advance`, and an order is a command for a moment of it
(`Command::BattleOrder`, "Orders in a battle" in
[`combat-and-columns.md`](../reverse-engineering/combat-and-columns.md)).
So the played battle runs as a round between running the turn and the
hash check (`moo3_net::battles`), only when the turn has a battle a person
is in:

1. Every machine runs the turn as usual. The battles then go in the
   original's three phases, space combat, bombardment and ground combat,
   which everyone goes through together. A machine says once in each that its
   person is done with it (`BattleInput` with the step `Done`), at once when
   they have nothing in it. When every machine has, the host ends the phase
   (`BattleTick` with the news `PhaseOver`). After the third the hash check
   runs on the turn as it now is. The turn's orders, the battle orders in
   them, are what the save keeps.
2. In the space phase each person commits to their battles in the combat
   scheduler (`Commit`: cede, watch or control). A battle starts when every
   person in it has: the host gives the orders that say who watches or
   controls it (`Command::TakePart`), starts its clock and tells everyone
   (`Started`, with whom it opens for). It is `Settled` when its film has run
   by that clock, or everyone who saw it has closed it. One battle waits while
   someone who is to see it has another open.
3. A person's orders go to the host as `BattleInput`. The host checks they
   are only battle orders or missions and that empire's, moves any order for a
   moment the battle's clock has passed up to the clock (nobody's battle
   changes behind where it is being watched), and sends them to every machine,
   the sender too, as `BattleTick`. The host's own person's orders go the same
   way.
4. Every machine adds each tick's orders to that empire's orders for the
   turn, in the order the ticks come, and runs the turn again from its
   start. A battle comes out the same up to the order's moment, so it goes
   on from there.

No time runs out here (until 2026-12-25 a machine took its person as done 3
seconds after the battles' films would have ended, though they were still
choosing). The host's option for the scheduler's time (`Settings::scheduler`)
is each machine's to keep for its own person. A mission
(`Command::BattleMission`) goes as battle orders do and counts until its
battle starts, each side's own person's. Someone done with the space phase, or
gone, has ceded every battle that has not started.

A machine sends heartbeats while its person watches, so the host can tell
a slow person from one who has gone; one who goes is dropped as in any
turn, and their side fights on as the computer would. Every machine sees
every battle (each runs the whole turn), as in any lockstep game.

A turn stops for every battle with a person in it (`TurnReport::schedule`),
also one the computer's own missions would call off: its people are asked
first. Until protocol 40 a turn with only such battles went straight on.

## Dropped players, rejoin and host migration (4.6, 4.7)

* **Drop**: if a client stops responding (no traffic for 60 s, `DROP_AFTER`; heartbeats
  every 2 s), the host broadcasts `PlayerLeft { empire }`. If that empire
  has not committed this turn, the AI computes its orders for this turn, and
  `SetController(AI)` takes effect from this turn on every machine.
* **Rejoin**: the player connects, the host sends `Resync` with the save at
  the start of the current turn plus the orders already committed, and a
  `SetController(Human)` command applies next turn.
* **Turn timer** (optional lobby setting): players who have not committed
  when it runs out are treated as "no new orders" for that turn, not as
  dropped.
* **Host migration**: every machine already has the full state and the
  list of player addresses (sent by the host at game start and on every
  join). When the host drops, the connected player with the lowest empire
  slot becomes host, the others connect to it, and the turn restarts from
  the commit step with the last agreed state. If that player is not
  reachable (NAT), the next lowest is tried. An eliminated host leaves
  the game like any fallen player (below), and the next one hosts.
* **Resume from save**: the host loads the save and sends it with
  `Resync`; each player re-takes their empire in the lobby.
* **Built (4.7)** in `moo3_net::session`, decided only from facts every
  machine shares, so all reach the same answer without asking:
  * `Liveness` records when each connection was last heard from and
    reports the ones silent for `DROP_AFTER`, once each. Heartbeats every 2 s.
  * `Roster` comes from the start message's people. `left` and `joined`
    apply `PlayerLeft` and `PlayerJoined` and return the system
    `SetController` order (AI, then Human again) for the turn.
  * `successors` lists the connected people other than the host, lowest
    empire first, with their addresses. The first one reachable hosts
    next, and `host_changed` applies `HostChange`.
  * The host's turn (`host_turn_heard`, 6.6) drops a player whose
    connection closes or breaks, during a turn or between turns
    (`host_listen`): the seat goes, and each person's empire with no seat
    is handed to the AI by a system `SetController` order at the head of
    that turn's `TurnOrders`, so every machine makes the change in the
    same turn. The client's chat panel says who left, and its tab blinks.
  * Rejoining (client `net::Door`): the host keeps listening after the
    start and keeps the game so far (start and turns). Between turns, and while the host
    has ended its turn and waits for the others (`BattleSide::let_in`, 4.12), a
    player who connects takes a person's empire that has no seat, and gets the game as a `Resync` (as a resumed
    game is sent), with their new client id in the list of people. They
    rebuild it by playing the turns again. The next turn's orders start
    with a system `SetController(Human)` for every seated empire the AI
    plays (`turn::reseated`), so their empire is theirs again on every
    machine. Anyone connecting when no empire is free is refused ("the
    game is full"). Who rejoins is not checked: a player whose name is a free
    empire's gets that one (4.18: capitals and blanks around it do not count).
    Under any other name they get the only free one; with more than one free
    they are refused and told whose are free, so that nobody plays another
    player's empire unawares.
  * A fallen player (`turn::fallen`, [plan](../plans/fallen-player.md)): an
    empire is out for good once it is dead, or another has its slot since.
    Its machine says goodbye by itself as that turn is over, whatever its
    window shows, and a host lets go of a fallen empire's seat before it
    waits for anyone. Such an empire is not free to come back to, is not
    counted in the LAN list, and does not host or go on with a new host.
    Its player is told that the empire has fallen. With somebody fallen, a
    name that is no free empire's is told whose are free, also when there is
    only one. A resumed save is played again on the lobby's thread before
    players come in, and only the living have seats; one alone can launch.
  * How the turn stands (4.18, `net::turn_so_far`): after the `Resync` come
    `PlayerLeft` and `PlayerJoined` for who left or came back since the turn
    began, and the `Commit` of each player who has ended it, as the others
    heard them. An older build reads these too, so `PROTOCOL` stays.
    Who is let in while the host waits gets the host's own `Commit` as well, and
    one they had sent before they left counts no more (`turn::seat_returned`).
    While the turn's battles are fought nobody is let in: its orders are set. Who comes then gets `Welcome` at once all the
    same (the door's own thread says it, `Doorman`), and is seated when the turn is over. Welcomed and then sent nothing for 3 s, their
    window says that the others are in the middle of a turn: a lobby speaks at once (4.23).
  * Who comes back while their old seat is still held, silent for 10 s or more, gets it (4.23): the host closes the old
    connection if the name is that empire's, and seats them once it is gone. Their computer may have gone off without a word.
  * The LAN beacon (`moo3_net::Listing`) belongs to the lobby and then to
    the `Door`, so a LAN search finds the game while it is played, marked
    as started, with its free seats. A new host opens one when it had
    reached the old host at a local address. The lobby numbers names that
    are taken (`Lobby::name_for`).
  * Silence: every machine sends `Heartbeat` every 2 s on each connection
    from the game's start, from a thread of the connection's own
    (`Connection::stay_heard`), so also while it loads the game or works
    out a long turn (4.14). A game that has not touched the connection for
    ten minutes is stuck, and goes quiet. The host listens to each player
    with a 60 s limit (`Seat::silence`, 15 s until protocol 164), during a turn and between turns,
    and drops one it hears nothing from for that long, as if the
    connection had closed. Only time spent listening counts (`Quiet`): a
    computer that slept or was held up does not take the others for gone. It listens to all of them at once
    (`turn::hear_all`), so two silent players cost one minute.
  * After 10 s (`Seat::patience`, `HOST_QUIET`) the host tells the others, and its own player, with `PlayerQuiet`, and again when
    the player is heard. Who is gone is told at once (`PlayerLeft`) wherever the turn is, in its battles too (protocol 164).
  * Host migration (client `net::Successor`, 6.6). The start message's
    people carry the address the host saw each player at (the IP alone;
    the host's own is empty). When a guest's connection to the host
    closes, between turns or in a turn before its orders have come, the
    guest marks the lost host gone and works out the successors from the
    last turn's state (the people whose empires a person still plays,
    lowest empire first), which every guest shares. The first of them
    listens on the game's port (the port the old host had) and waits up
    to 15 s for the others; the others connect to it, trying for up to
    15 s each before moving to the next, greet it (`Hello`) and say which
    empire they play (`PlayerJoined`). A turn the host left in is played
    again from its start with the new host, whose first turn hands the
    old host's empire to the computer (it has no seat). The chat panel
    opens and says who hosts now (`News::Hosts`, inside the client; not a
    message). Once a turn's orders have come, the turn stands even if the
    host goes before the hash check (`client_turn_heard`), so a turn is
    never played twice. A player left alone hosts with no seats and
    plays on.
  * What the players are told (4.15). Each gets the original's line for a
    lost player, "... has disconnected. Empire is reverting to AI control.",
    for the old host too. Not for one whose empire has fallen (4.24): the turn itself says "The empire ... has fallen. The game goes on
    without it.", and if that one hosted, the next player is told that they host now (`News::Hosts`), also when alone. One left alone by a lost host also gets the original's box for a lost host,
    "Network connection lost.", and the chat panel opens with what happens now
    (`News::Alone`). A take-over that fails is told at once, not at the next END TURN.
  * A guest that was itself given up (4.15) does not host a second game. Its
    connection knows whether this machine stood still (its "still here" thread went
    round late, by either clock) or heard nothing for 11 s
    (`Connection::given_up`: a sleep can break the connection long before the host's minute is over). If so it looks for the others' game before it takes over (`Look`, 4.20), as a
    woken host does, for 15 s from when it has a network and 60 s at most. If somebody hosts, the
    others play on without it: its network game ends, with the same box and how to join
    again. No seat is taken by asking. One that heard nothing but did not stand still asks once, when it has a
    network: most likely its host is the one that is gone.
    * At a port the system takes a connection also for a game that stands still, so the game has to answer as well (4.21,
      `ask_at_port`), within 3 s. A port that only takes the call (`Knock::Taken`) counts as a host for a machine that was away, and
      not for one that was there all the time: that one takes over, as when the host is gone.
      The last player left, if there all the time, waits 10 s for the answer (`BUSY_HOST`): the host's computer may be very busy.
    * Only a machine that stood still for as long as a host waits (60 s), while the host was still heard, and that has not heard the host go on for long since,
      is told that it did not answer (`GIVEN_UP`, `Connection::did_not_answer`). Any other that finds the others
      playing, also one that was slow beside the loss, is told that it lost touch with the host (`CUT_OFF`); one that cannot open the port or room because a silent
      host still holds it is told that.
    * Left alone, it looks first and opens the game after.
    * With others after it in the line of new hosts it opens the game after one knock, since they wait only 15 s for it,
      and goes on knocking at the machines that are not its own while it waits. If one answers and nobody has come, it closes again.
    * One before it in the line is joined as in any take-over. A new host that no longer waits for players answers
      as to one who comes back, or refuses the name ("empire 3"), and the woken guest knows that the game has gone on.
    * In a relay's room no look is needed first, as only one machine can open the room. While it cannot be
      opened, the answer of a host in it counts, and not that the room is there: a relay may keep that of a host asleep. The question is
      asked again, first after 3 s, while the earlier ones wait (`ask_in_room`), and a relay that cannot be reached or says nothing
      for 10 s counts as no network yet; one that is only slower than usual does not. The relay closes the room of a host that has left, so while the room is open its host is waited
      for up to the 60 s, however busy its computer is. One that did not stand still waits only a few seconds there.
    * A host that is just leaving can answer when its players have lost it already. So it shuts its door before it lets go of them,
      and an answer counts only if there is one again a second later (`Way::still_there`). If the relay is too slow for that question it is
      asked again, and the answer counts in the end unless the room has closed. A connection that leads to itself, as one to a closed port of the same machine can, is none.
  * A host that stood still (4.17, `Awake`) and has lost its last player looks for them before it goes
    on. It shuts its port or room and leaves the network's list, then knocks for up to 15 s at
    the game's port where its players were (at all of them at once), or in the room, where only a
    host's answer counts. The 15 s run from when this machine has a network, 60 s at most. A host answers a
    knock at any time, also in a turn: its door has a thread of its own (`Doorman`), and who says hello
    there waits for the turn's end to be seated. If
    one of them hosts now, its network game ends as a woken guest's does. If not, it opens again and says
    that it was away. In a turn it looks before the turn is played (`TurnError::Alone`), or, in the battles, as soon as the last player is lost (`BattleSide::given_up`). It looks once for
    one stop, and not for a player who came in after it (`Awake::settled`).
  * A player who leaves on purpose says so ([plan](../plans/goodbye-after-a-stop.md)): as they quit the program or go to another game, their
    machine sends `PlayerLeft` for its own empire and closes (`conn::Farewell`). The host takes them for gone wherever it reads that
    (`Seat::goodbye`), and one that stood still does not look for its players if all those lost since the stop said goodbye.
    Writing to a machine that has closed can lose what it had sent. So nothing is sent while a goodbye waits to be
    read (`Connection::send` passes over it, and so do the heartbeats), and a host reads what is there before it sends a turn's first message.
    A player who is leaving does not take the game over.
  * A host that leaves on purpose says so too ([plan](../plans/host-says-goodbye.md)): it shuts its door, then sends every player
    `PlayerLeft` for its own empire and waits up to 2 s for them to close. From the first goodbye on it tells nobody that another
    player has left: they close because of it, and play on together. A guest that stood still does not look for that host
    (`Connection::goodbye`), whose program may be at the same port with another game. With nobody else left it goes on at once; with others it still
    looks for them, as one may have taken over while it stood still.
  * Catching up (9.33): with `PlayerJoined` each player sends the new
    host the last turn it played (`TurnOrders`, with the turn its game is
    at), and the new host answers with the latest anyone has. A player
    whom the old host left without the last orders plays those.
  * A new host opens a door as the first one had, with the game so far,
    so players who drop can still come back. One left alone tries for 3 s
    to open it and plays on either way, trying again every second or so (`News::Open`).
    Its record numbers the players again (itself 0, the others as they
    came to it), so one who comes back, the old host too, knows who hosts
    now and where the others are, and can go on if that host is lost.
  * A guest gives up a host that has said nothing for 60 s
    (`turn::HOST_SILENCE`). After 10 s (`turn::HOST_QUIET`, 4.21) its player is told that the host is not answering, and
    when it is heard again (`News::Silent`, `News::Answers`): in the chat panel, and beside the host's name while the turn waits. The host sends heartbeats while it waits for
    commits and while battles are fought.
  * Where a player is now (4.18, [plan](../plans/back-from-another-address.md)): a player may come back from another address than the
    start message names. The host tells the others with `PlayerAt` as it lets them in, and a new host tells everyone where those
    are who took over with it, so that whoever hosts next is found. A loopback address means the host's own machine, which each
    player knows by the address it reached the host at.
  * The host passes each `Commit` on as it comes, and `PlayerLeft` and
    `PlayerJoined` when someone leaves or returns (`turn::News`), so every
    window can show who has ended the turn and who is gone.
  * Auto-run, which is for one player alone, uses `ShareTurn` instead: the
    computer's orders come first, then the player's (saves from before protocol 90
    use `HandOver`: the empire changes hands as the turn ends).
  * The system's `SetController` orders are carried out before anything
    else in a turn (`GameState::apply_orders`): the computer orders for a
    dropped empire in that same turn, and a returning player's first
    orders are taken.
  * Limit: players behind two home routers cannot host one another
    directly; in a relay room (9.66) they can.

## Running a turn and the soak (4.10)

* `moo3_net::turn` runs one turn on each side: `host_turn` and
  `client_turn`. The host collects every commit before sending anyone
  the others' commits and `RevealRequest`, checks each reveal against its
  commit, and sends `TurnOrders`. Clients check the reveals against the
  commits they saw too. After the turn the host compares each client's
  `StateHash` and answers `TurnOk`, or `Desync { turn, empire }` (message
  21) naming the machine that differs.
* `moo3_net::soak` plays a whole game this way with a host and several
  clients on one machine, each choosing its own orders (renames, fleet
  waypoints, a rejected order now and then). The headless runner's
  `--players N` runs it on any galaxy, the original's included. CI plays
  300 turns with four machines.
* A test makes one client change its own state after a turn and checks
  the host names that machine on the next turn.
* Playing "to the end" waits for victory conditions (5.7); until then the
  soak plays a set number of turns.

## Internet play (4.9)

Built in `moo3_net::relay`, with a `moo3-relay` program anyone can run on
a machine with a public address (port 25712 by default). Home routers
stop strangers connecting in but let anyone connect out, so everyone
connects out to the relay:

1. The host opens a room (`RelayRoom::open`) and gets a six-character
   code without easily misread characters. Its connection stays open as
   the room's control line, and the room closes with it.
2. A player joins with the code (`relay::join`). The relay tells the host
   on the control line that a ticket is waiting.
3. The host takes the ticket on a new connection
   (`RelayRoom::next_player`). The relay joins the two connections end to
   end, and the host runs the normal handshake with `Host::admit`.

From then on the relay only copies bytes. The handshake still checks
build and rules, and commit-reveal keeps the relay from seeing orders
early. A relay holds at most 1000 rooms and 32 waiting players a room.

## Transport and wire format (4.3)

* TCP with `TCP_NODELAY`, default port 25711 (same as the original, so
  existing firewall rules keep working). LAN discovery (4.4) by UDP
  broadcast on the same port number.
* Star topology through the host. Clients only talk to the host.
* Every message is a frame: `u32 length` (little-endian, limit 64 MiB for
  saves, 1 MiB for anything else), then `u16 message type`, then the body.
* Bodies use our own explicit little-endian encoding, written by hand like
  the data readers, with no general serialisation framework: integers
  fixed-width, strings as `u32 length + UTF-8`, lists as `u32 count +
  items`. A decoder never trusts a length beyond the frame.
* Saves sent in `Resync` are replays (see 4.6 below) with one compressed
  state of a few megabytes at most.

### Handshake

The first message on a new connection is
`Hello { protocol: u16, build: [u8; 32], data: [u8; 32], name }`:

* `protocol`: wire format version; must match.
* `build`: hash of the game build; must match, since the sim code is part
  of the protocol.
* `data`: hash of the rule files read from the player's own install
  (`Spreadsheets.mob`, ship designs, string tables that affect rules).
  Every player reads their own copy of the original game, so a modded or
  different version would desync on turn 1. A mismatch is refused with a
  message naming the file that differs.

### Messages

| Type | Direction | Body |
|---|---|---|
| `Hello` / `Welcome` / `Refused` | C→H / H→C | versions and hashes; assigned client id; reason |
| `LobbyState` | H→all | settings, slots, who is ready |
| `LobbyChoice` | C→H | empire, race, ready flag, empire name, flag and colour (0 and 255 for none) |
| `ChooseRace` | H→all | none: the host launched, choose a race (protocol 2) |
| `StartGame` | H→all | game settings, seed, each empire's name, controller, start, race, flag and colour (0 and 255 leave them to the game), player address list |
| `Commit` | C→H→all | turn, empire, SHA-256 hash |
| `RevealRequest` | H→all | turn |
| `Reveal` | C→H | turn, empire, command buffer, salt |
| `TurnOrders` | H→all | turn, every revealed buffer and salt |
| `StateHash` | C→H | turn, full hash, subsystem hashes |
| `TurnOk` | H→all | turn |
| `Desync` | H→all | turn, the empire whose machine differs (number 21) |
| `Resync` | H→C | turn, compressed save, committed orders |
| `PlayerLeft` / `PlayerJoined` | H→all; `PlayerLeft` for the sender's own empire, C→H or H→all: goodbye | empire |
| `PlayerAt` | H→all | empire, the address its player is at now (number 23) |
| `PlayerQuiet` | H→all others | empire, whether its player says nothing (1) or is heard again (0) (number 24, protocol 164) |
| `Chat` | C→H→recipients | recipients (all, allies, enemies, one empire), text |
| `Heartbeat` | both | sequence number, for latency display and drop detection |
| `BattleInput` | C→H | turn, the person's battle orders (a command buffer), and perhaps a step: commit to a battle, close it, done with the phase (4.8) |
| `BattleTick` | H→all | turn, one empire's battle orders stamped by the battle's clock, or news: someone committed, a battle started or is over, the phase is over (4.8) |
| `HostChange` | new H→all | new host's empire slot |

Chat is routed by the host to the listed recipients only. During a game
(`moo3_net::turn`) the host passes a line on as `Chat` with
`Recipients::One(sender)`, so the receiver knows who wrote it; allies are
those with a treaty in force with the sender and enemies those at war.
A line can come in the middle of a turn's messages: both sides set it
aside and go on with the turn. Between turns `host_listen` and
`client_listen` read the waiting lines, and a turn message that comes
early (a quick player's commit) is kept for the turn.

**Built (4.3).** The `moo3-net` crate has the frames, the message bodies
above with fixed type numbers (1 to 20 in table order), the handshake,
commit hashes and TCP connections:

* A frame's `u32` length counts the type and body. A frame claiming more
  than its type's limit is refused before its body is read, and every
  list count is checked against the bytes left.
* The battle messages (18 and 19) have their bodies since protocol 9
  (4.8).
* **Resume and resync (4.6)** are `moo3_net::save`. A `SaveGame` is a
  replay: the build and rule ids, the `StartGame` message, and each
  played turn's orders with the full state hash after it.
  * The turn is deterministic, so replaying the orders from the start
    rebuilds the exact state, from a few hundred bytes a turn.
  * `replay` checks each turn's hash and stops with `Diverged` at the
    first turn that comes out different (another build, other rules or a
    damaged save) instead of going on wrong.
  * `Resync` carries a `SaveGame`. The host sends it to resume a saved
    game and to repair a machine that desynced; the client replays it.
  * Replaying a long game costs every turn again, so since protocol 44 a
    save also holds the state before its last turn, and only that one is
    played ([save-format.md](../decisions/save-format.md), "Stored states").
* `Host::accept` runs the handshake: a client with another protocol,
  build or rule files gets `Refused` naming which, and the host moves on.
  A client has 10 seconds to say `Hello`.
* SHA-256 is written in the crate and checked against the FIPS 180-4
  vectors, and commit salts mix the standard library's OS-seeded hasher
  keys and the clock through it, so the workspace still has no outside
  dependencies. `getrandom` and `sha2` can replace them if wanted.
* **LAN discovery (4.4)** is `moo3_net::discovery`. A client broadcasts
  a 7-byte probe (`MOO3?` and its protocol) to UDP port 25711. Each
  host's `Beacon` answers with `MOO3!`, its protocol, TCP port, game
  name, seats taken and seats in all, and whether the game has started.
  An answer from another protocol is still listed, so the client can say
  why it cannot join. The answer is only a hint: the TCP handshake still
  checks the build and rule files. `parse_address` reads an address typed
  for a direct join (`host`, `host:port`, IPv4 or `[IPv6]:port`). It uses
  port 25711 when none is given.
* **The lobby (4.5)** is `moo3_net::lobby`. The host is client 0 and
  keeps a `Lobby`: the settings (galaxy shape and lane preset by key,
  star count, difficulty; since protocol 2 also the random events, the
  victories and the combat timer) and one slot per seat (open, closed, AI or a
  person, with race, starting area and ready flag).
  * A person sends `LobbyChoice` (a seat, or none to stand up, and race,
    start and ready). A taken seat is refused, and moving frees the old
    seat.
  * The host opens or closes seats or gives them to the AI. New settings
    clear everyone's ready flag. After each change the host sends
    `LobbyState` to everyone.
  * LAUNCH on the setup screen sends `ChooseRace`: as in the original,
    every player then picks a race and names the empire
    (`ChooseRaceMP_Screen`) and sends it as a `LobbyChoice`
    (`Lobby::choose_race`). The host goes on to START NEW GAME; its
    settings and computer players (`Lobby::seat_computers`, on the open
    seats) are used once everyone has chosen.
  * Nobody holds that up who is not in the game (4.22). After LAUNCH a
    newcomer gets `Refused` ("the game has been launched"). Both sides of a
    lobby send `Heartbeat` every 2 s, the guest from the host's first chat line
    on. A guest silent for 15 s (`LOBBY_SILENCE`) has left, a host silent for 60 s
    (`HOST_SILENCE`) is lost. That counts from the first `Heartbeat`, as an
    older build sends none in a lobby and skips those it gets, so `PROTOCOL`
    stays. A guest lost as `StartGame` is sent is seated all the same: the
    game finds them gone.
  * Once every seated person is ready, `StartGame` carries the settings,
    the seed, one empire setup per filled seat in seat order, and each
    person's empire and address. Each machine builds the game from it and
    its own rules.
  * `Lobby::route` sends a chat line to everyone, to one seat, or to
    allies or enemies by a relation the caller gives. Until treaties
    exist (5.3), that relation decides.
  * Turning the galaxy key into a `GalaxyConfig` from the install stays
    with the caller (the headless runner does it today; the client will,
    6.6).
* Who does what in a turn (collecting commits, timers, routing chat, the
  host's own commit) is the session logic built with the lobby (4.5) and
  drop handling (4.7).

## Dependencies this design needs

* `sha2` (SHA-256) for commits and state hashes. Small, widely used, pure
  Rust. Commit hashing needs a real cryptographic hash; using the same one
  for state hashes keeps one dependency.
* A random source for commit salts: `getrandom`, used only in the network
  layer, never in the sim.
* `serde`, `rmp-serde` and `flate2` (over `miniz_oxide`, pure Rust) for the state
  a save holds. The messages themselves stay hand-written.

## Later

* ~~Internet relay and NAT traversal (4.9).~~ Built: see "Internet play
  (4.9)" above. Room codes in the game, and invites through Discord or
  Steam: [internet-play.md](internet-play.md). UDP hole punching, so players behind
  NAT can connect directly without the relay copying their bytes, is
  left for later.
* Host-authoritative mode for anti-cheat (send each player only what they
  can see). Costs: the host must run the whole sim and send per-player
  views; desync detection becomes moot.
* Spectators.
