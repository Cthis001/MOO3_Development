# Handoff: the game's buttons over GROUND FORCES and SHIP TASK FORCE (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before are
`git show 17b8b174:handoff.md` (goodwill for given planets) and the ones it
names; their "Left" and "For the next QA" still stand.
The thread before this one (Ship Design's lists, #555) keeps its own in
[`docs/handoffs/ship-design-list-rows/handoff.md`](../../handoffs/ship-design-list-rows/handoff.md).

## What this thread did

Plan and outcome:
[`docs/plans/ground-forces-menus.md`](../../plans/ground-forces-menus.md); the
original's rules are in `ui-layouts.md`, "The game's buttons over the ASSEMBLY
screens".

* The two screens took every click. Now the tabs, SITREP and ENCYCLOPEDIA
  close them as CANCEL does (picks are lost) and open their screens; TURN ends
  the turn with no order from them; GAME MENU and the time box leave them up
  with their picks. The hot keys follow the buttons.
* Read from the original's program. Only GAME MENU, SITREP and EMPIRE were
  seen in the running original, by QA, over GROUND FORCES.

## Left

* The planet screen is not there again when the SitRep or a tab's screen,
  opened over it, closes. In the original it is, if the planet was opened from
  the map or a system. The port holds one open screen.
* The original's next and previous planet keys and Tab still work the planet
  screen behind these two; the port ignores them.

## For the next QA

* In the original, press TURN with GROUND FORCES up: the program says the turn
  ends, the screen goes and no force is made.
* In the original, open one of the screen's lists and click a tab: the port
  only closes the list, which is a guess.
* Losing the picks to a tab or SITREP is the original's way, not a bug.
