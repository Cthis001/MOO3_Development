# Handoff: nothing of a network game stays once it is over for a player (row 4.15), 2026-12-31

## What this thread did

[Plan](../../plans/network-game-left.md). No message and no turn rule changed, so the protocol stays as it is.

* **The fault.** On the end screen the network game still runs, unless the player's empire fell. When the host left then, the box "Network connection
  lost." and the chat lines were set behind the end screen, and no way out cleared them.
* **One place forgets it all** (`Hud::leave_network`, `App::leave_network` in `moo3-client/src/main.rs`): the box, the chat, who left or came back, the
  battles, and the host's scheduler time, which went on in the next game too. It is called from the end screen's OK, QUIT, New Game..., a new game, a loaded
  save, and where the window lets go of the network game. A game that goes on alone does not pass there, so its box and chat stay as they were.
* **The box over a menu screen** is drawn there, takes the clicks before that screen, and closes by OK, Enter and Escape.
* **A lost lobby.** A guest who was choosing a race as the host quit stayed there, and could start a game for one player under the set-up screen. Now the
  set-up screen comes back with the reason; also when a game cannot start.

## Checked

* Tests for each in `main.rs`, and all the client's tests; results are in the pull request.
* QA's save (`qaB_r107_connection_lost`) in two windows on one PC. The old build showed the fault as QA told it. The new one: no box on the Multi-player screen
  and no chat in the new game after it. The host leaving in mid-game: box and chat as before, and a clean menu after New Game.... The host leaving
  while the guest chose a race: back on the set-up screen.
* The box itself over the main menu, with `--menu --open NetworkDisconnected_Error`.

## Left

* The set-up screen's reason reads "the host left: connection: failed to fill whole buffer". The last part means nothing to a player.
* In a running game Enter still does not close the box, only OK does, as asked.
* What [the thread on the computers' planets](../planets-more-games/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Something new that a network game keeps in `Hud` or `App` must be added to `leave_network`.
* `MOO3_RE/net_left` has `nl.py` (steps on stdin, `WHICH=old` or `new` for `bin/*.exe`): `r1.py` and `r2.py` play QA's save to the end screens.
