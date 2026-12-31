# Handoff: players notice who hosts now (row 4.15), 2026-12-31

## What this thread did

[Plan](../../plans/new-host-noticed.md). No turn rule and no network message changed; `PROTOCOL` was left alone.

* **When the host goes and another player takes over, the chat panel opens by itself** in the windows of all who stay
  and says who hosts now. Before, only its tab blinked, which QA missed. If the turn is out, or the player is typing in a
  box, it opens with the turn; it shuts with the turn after. The original has no such case (its game ends with the host);
  for all other lines its rule stays: the tab blinks and the panel stays shut.
* **"Has rejoined the game" comes only when somebody came in by the host's door.** It also came after the first turn of a saved game
  in which that player had been away when it was saved, though all had sat down together.
* Played with three windows, old build and new, the host leaving between turns and during one.

## Left, as leads

* **Not played, only read in the code:** a player whose empire is the computer's until the next turn (just back, or in a saved
  game as above) is not counted among those who go on if the host is lost before that turn is played
  (`Successor::take_over`, `others_playing`). With two or more others the next host does not wait for them, and may turn them away.
* The waiting screen counts such a player among the computers on a saved game's first turn.
* A host whose empire fell is said to have "disconnected", in the original's words for any player who goes.
* What [the thread on infrastructure](../../handoffs/late-infrastructure/handoff.md), the threads before it and those they name
  list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* An open chat panel takes the keys, also from a text box. Do not open it by itself while `focused_field` has one.
* `turn_done` shuts the panel. The window reads a turn's result before the news that came with it.
* `MOO3_RE/new_host`: `p1.py` makes the save, `p2.py TAG [turn]` (WHICH=old or new) plays the host leaving in three windows. The
  builds in `bin` use port 25811, so other games on the PC are not in the way.
