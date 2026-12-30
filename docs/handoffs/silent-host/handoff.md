# Handoff: a host that stops answering is named, and soon (row 4.21), 2026-12-30

## What this thread did

[Plan](../../plans/silent-host.md); the rules are in [multiplayer-protocol.md](../../design/multiplayer-protocol.md) ("What the players
are told"). No turn rule and no message changed, `PROTOCOL` stays.

* **A guest hears after 10 seconds that the host is not answering**: a line in the chat panel, and "(not answering)" beside the host's
  name on "Empire Turn Commands". It hears too when the host answers again. The minute before the game goes on without the host stays.
* **"This computer did not answer" is said only to a computer that stood still.** The guest took a stopped host for one that plays on,
  since Windows takes a connection for a stopped program too. Now the game has to answer (`ask_at_port`).
* So a guest with a stopped host takes the game over, as when the host has left. With three players the two who are left play on
  together; before, each was told that the others played on, and stopped.
* A computer that was cut off but not asleep, and finds the others playing, is told that it lost touch with the host.

## Checked

* In two windows on one PC, the host's process stopped for 82 seconds while the guest waited in a turn: the notice is there at 13 seconds;
  at 75 the guest has turn 2 and the box "Network connection lost."; the woken host is told that the others play on without it.
* All tests of the client, clippy and formatting pass. New tests: a silent host with one guest and with two, between turns and in one; a host
  that answers again; a guest that was cut off; the chat panel stays open under the box.
* The chat panel shut as the turn came, with the words about the lost host in it: it stays open now while the box is up.

## Left

* Between two PCs, and with three windows, it was not played; three players only in a test.
* On one PC a stopped host keeps the port, so with three players there the first in line cannot take over and is told so.
* The notice is not shown over a network battle: there only the chat tab blinks.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `MOO3_RE/silent_host/sh.py SECONDS TAG` plays it with two windows of a test build on port 25811 (`DEFAULT_PORT` changed for the build only,
  never committed).
* A connection that is taken says nothing about the game behind it, only an answer does.
