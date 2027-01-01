# Players who freeze for a while in a network game

Goal: a player whose computer stalls for a short time keeps their seat, and everyone, at every screen, can
see who is not answering. No turn rule changes. Network protocol 164 (one new message).

## What the original does

See [`turn-and-multiplayer.md`](../reverse-engineering/turn-and-multiplayer.md). It waits for a silent
player without limit and says nothing; only a closed connection ends their part. So the minute and the notices
are the port's own, as the host's minute is already (plan row 4.21).

## Decisions

1. **In the game: 60 s for everyone** (`DROP_AFTER`, was 15 s). A closed connection still counts at once.
2. **In the lobby: 15 s stay** (`LOBBY_SILENCE`). Nobody has anything to lose there: who is dropped joins again
   in a moment, while everybody else would wait a minute to start.
3. **A machine that stood still for 11 s still looks for the others first** (`GIVEN_UP`) when its
   connection is lost: looking costs nothing, and a PC that slept often finds its connections broken sooner.
4. **The host tells the others** with `PlayerQuiet { empire, quiet }` once it has heard nothing for 10 s
   (`HOST_QUIET`) and again when it does. Guests notice a silent host by themselves, as before.
5. **The host listens to all its players at once** wherever it waits: for commits, reveals, state hashes, and in
   the battles. Two frozen players cost one minute, not two.
6. **Who is lost in a turn is told at once**, also in the battles (`PlayerLeft`), not after the turn.
7. **Who comes back while their old seat is still silent** (their PC crashed without a word) gets it: the old
   connection is closed when somebody of the same name is at the door.
8. **The door says Welcome at once**, also in the middle of a turn, and seats the player when the turn is
   over, as now. Welcomed and then left waiting for 3 s, their window says why.
9. **The window** shows a line over the scheduler, bombardment, ground and battle screens, which have no chat, and
   marks the player in the list of who has ended the turn. The lines on how to rejoin go into the "Network
   connection lost." box.

## Steps

1. `moo3-net`: constants, message, `listen_seat` and the loops that use it, tests over loopback.
2. `moo3-client` `net.rs`: lobby, door, join. Tests.
3. `moo3-client` window: notices and the box. Tests and pictures.
4. QA's battle that stayed open (GAME1686, turn 40, Eridani): look for what kept it open.
5. Two and three windows with a paused process. Pictures, also at 800x600.
6. Checks, notes on the original, plan row, handoff.
