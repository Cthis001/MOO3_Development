# Handoff: the Planets list's ticks and the bars of empty lists (row 7.14), 2027-01-01

## What this thread did

[Plan](../../plans/planets-filter-empty-lists.md). Screens only: no network protocol, no rule of play.

* **The Planets list's ticks belong to the program, not to a game or a save.** None is ticked as the original starts, and a
  tick stays over other loads and new games. The "Owned Planets" QA saw ticked had been ticked earlier in the same run. The port
  did the same but for a network game, which lost the ticks; it keeps them now.
* **A list with nothing to scroll has grey arrows, or no bar where its layout says so** (`0x40` in the thumb's flags), and an
  empty list is one of these. `screen.rs` does it for every such box now, also for one its screen says nothing of;
  `View::bare` and `View::greyed` are gone.

## Left, as leads

* What [the thread on classifications](../planet-classifications/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **When two pictures differ in a setting, ask what was done earlier in that run.** A loaded save does not reset the interface.
* Two bars of one layout can share a thumb's name (MULTI-PLAYER SETUP's games and messages). Give `View::thumbs` the name
  `box/thumb` there.
