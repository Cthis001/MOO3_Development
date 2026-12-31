# Plan: network messages in plain words (row 4.15)

From the handoff of PR 850: when the host quits while a guest chooses a race, the reason reads "the host left: connection: failed to
fill whole buffer".

## What a player can see today

The client shows the texts of `moo3-net`, the operating system and the relay as they are. Where, in `moo3_client::net` and `main.rs`:

| When | Shown today |
|---|---|
| Joining by address, or a game on the list | "cannot reach 10.0.0.2:25711: connection: ... (os error 10061)" |
| Joining or opening a relay's room | "cannot reach room K7Q2MX: refused: relay: no room with that code" |
| Another version, other rule files | "refused: protocol 135 here, 134 there", with here and there as the host sees them |
| The host goes, in the lobby or while a race is chosen | "the host left: connection: failed to fill whole buffer" |
| A caller the host turns away | "A player could not join: unexpected message ..." |
| CREATE with the port in use | "Cannot host on 0.0.0.0:25711: Only one usage of each socket address ... (os error 10048)" |
| The search's port in use | "LAN players cannot find this game yet: ..." with the same |
| RESUME GAME, a save that cannot be read or played again | the file's path and "turn 5 came out 0f3a...", "bad save: ..." |
| A game that cannot start | the same |
| A game that stops: out of step, orders that do not match, a host that cannot be replaced | "The network game stopped (empire 3 desynced on turn 7: [...])." |

## The original's own sentences

* `MMNDISCN` "Network connection lost.", for a host that is lost. Its box stays; the lobby's line starts with it too.
* " Version Mismatch", on the line of a player with another version (`0x4f0d30`).
* It has no others: a join that fails is not told there.

## Steps

1. `moo3_client::net_words`: one function for each occasion, from the error to a short sentence, and what the player can do where there is
   something. The technical text goes to the log (standard error) in the same place.
2. Use it at every place in the table. What the host sends stays as it is, so an older host's reasons are put into words too, and
   `PROTOCOL` stays.
3. The lines about a lost connection (`GIVEN_UP_LINES`, `CUT_OFF_LINES`, `ALONE_LINES`, `HOST_SILENT`) stay. The chat panel shows three
   lines, so a game that stops says why, what helps, and that it goes on alone.
4. Tests: every error on every occasion gives plain text; real sockets for the main cases, the host's quitting during the race choice first.
5. Pictures of the set-up screen and the chat panel, to see that the longest lines fit. Plan row, handoff, pull request.

`--host` and `--join` on the command line print to the console, which is the log: they keep the technical text.
