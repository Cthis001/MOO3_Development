# Handoff: a player just back stays when the host leaves (row 4.18), 2026-12-31

## What this thread did

[Plan and what was seen](../../plans/rejoined-player-new-host.md). `PROTOCOL` is 142; no turn rule changed, older saves load.

* **The fault was real.** A player who had come back, with the host gone before the next turn was over, was turned away by the new
  host: "Network connection lost." in both windows, each in a game of their own. The same with two players just back, and on the first
  turn of a saved game in which a player had been away.
* **Now all who are at the table go on together**, and the next turn gives the returned player their empire, as if the
  host had stayed. Every machine keeps who is away (`Successor::away`); one who comes back is told who is, before the game
  comes (`Door::admit`), and does not wait for them.
* The original has no rule for it: its game ends with the host.
* Seen with three windows on this PC, old build and new, and in tests (`just_back` and those after it in `net.rs`).

## Left, as leads

* Not covered: the others know a returned player's old address only. If they came back from another machine or address, and
  are the one to host next, the others do not find them. Read in the code, not played.
* Not played: three PCs.
* The waiting screen counts a player just back among the computers on a saved game's first turn (from the thread on who hosts).
* What [the thread on a big fleet's bombardment](../big-fleet-bombardment/handoff.md), [the one on who hosts](../new-host-noticed/handoff.md), the threads before them and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* All machines must come to the same list of who goes on (`Successor::goes_on`), in the same order; else two of them host. Change it only with `PROTOCOL`.
* `NetTurns::news` empties the list: a test that waits for two lines must look for both at once.
* `MOO3_RE/rejoined_left/rl.py TAG [turn]` (WHICH=old or new) plays it in three windows, about 2 minutes, on port 25811. Look at the
  `3back` picture before believing a run.
* Do not copy the source for a second build while a test change is in it: one run here failed for that alone.
