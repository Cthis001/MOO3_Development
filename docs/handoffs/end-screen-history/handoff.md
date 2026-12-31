# Handoff: the end screen's History opens as the original's (row 8.6), 2026-12-31

## What this thread did

[Plan](../../plans/end-screen-history.md). Drawing and clicks only: no turn rule and no message changed, so the protocol stays as it is.

* **The original's box sets no turn and no empire.** It opens on what the Victory screen last showed in that run of the program, by whatever the game ended:
  a win, a fall or another's win. Opening Victory sets both, to that turn and the player's empire. Where Victory was never opened they are still 0, which is turn 1
  and the New Orions; that is what QA saw. The port does the same now (`Hud::victory_opens`, `HistoryView::analysed`, `shown_turn`).
* **What is graphed, the Y scale and Show Grid stay** too, from the Victory screen to the end and on to the next game.
* **The graph starts at turn 1, with its bars at the far ends**, no numbers, no grid and the turn's line at the left edge, until a control puts each right
  (`main_screen::EndBox`; the rules are in [victory.md](../../reverse-engineering/victory.md)). An original fault, kept and listed.
* **The screen behind the box is darkened**, as in the original.

## Checked

* The original run on this PC with `kl206.gam` to its end by a revolt: Victory never opened, opened before, and a second game in one run. The port with the same
  clicks: the pictures agree control by control. Two new tests hold the rules.
* Not seen in the original: a win of our own. The same code opens the box then.

## Left

* What [the thread on what a network game leaves behind](../network-game-left/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A QA picture of this box says little without knowing whether Victory was opened before in that run.
* The debug client answers clicks a second or two late, so pictures after a click show the step before. Use a release build.
* `MOO3_RE/endhist` has `orig.py` (its own copy of the original) and `live.py` with the same step scripts for both games; `mem.py` prints and sets the
  original's kept values.
