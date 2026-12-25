# Handoff: Planets arrows, research sliders, calling a colony ship back (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (the
unchecked rule functions) is `git show 1464029:handoff.md`: its "Left" still
stands, and so do the older handoffs it names. The thread beside this one has
its own: [new task forces](../../handoffs/new-task-force-same-turn/handoff.md).

## What this thread did

Plan: [`docs/plans/planets-research-controls.md`](../../plans/planets-research-controls.md).
Items 6 to 9 of the controls audit (PR 568):

* The Planets tab's arrows on Economic, Classification and Military open that
  panel (`main_screen::PLANET_JUMPS`).
* Research locks work at once, through the new order `SetSchoolLock` (tag 135).
  The original sends no order for it, so a network game there would not know.
* Research thumbs drag and the track steps (`school_slider.rs`).
* CANCEL COLONY and CANCEL OUTPOST call a task force back, by the new order
  `CallBackSettlers` (tag 136; order 73 with mission -1). `ClearDuty` is not the
  same: it drops the route too.
* `main_screen::settles_at` says where a force is to settle after the turn's
  waiting orders. Use it rather than looking through the queue again.
* `PROTOCOL` is 25, for the new orders only: no rule of the turn changed.

Tried in the game's window on the KLACKON turn 200 save and a turn 1 save with a
colony task force. That found what the tests had not: the slider's track is a
rect without a name inside `FundLvlR`, 16 pixels in, so presses landed beside
the drawn thumb.

## Left

* Escape on a planet's screen opened from the Planets list goes to the map, not
  the list; what the original does was not read.
* Sending a task force to settle clears its route first in the original (order
  64 with -1). The port leaves the route.
* A second click on a picked free planet on the star system screen sends a
  colony ship there: easy to do by accident, and not checked with the original.
* Half the thumb lies under the arrow at 0 and 100 per cent; not compared with
  the original.
