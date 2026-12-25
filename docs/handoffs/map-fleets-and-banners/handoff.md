# Handoff: ships and banners on the star map (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before
(unrest in new games) is in
[`docs/handoffs/early-unrest/`](../early-unrest/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan and causes:
[`docs/plans/map-fleets-and-banners.md`](../../plans/map-fleets-and-banners.md). The
rules: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "What the map draws
over what, and pictures in a colour". Client only.

* Ship pictures, their arrows and the banners go in `Hud::stars`, the layer under the
  nebulae, so the clouds' light falls on them. Names stay over it. That was the whole
  difference at Achird and Tania; no state of a task force matters.
* `system_screen::coloured` follows the original's drawer to the step, and also colours
  the flags, the grey frames and the stars with Borders on.
* `scene::star_mark`: a capital counts as having a Mobilization Center, so capitals have
  the `_baseseat` frame, grey for other empires'.

## Follow-up the same day: every other coloured picture

* `tinted` is gone. The original draws all of them with `0x747280`; `system_screen::in_colour`
  and `View::tints` now do too. The table of places is in `ui-layouts.md`, same section.
* The mark once noted here as the PLANETS list's is the planet screen's row of planets. It
  rings every empire's planets now, not only the player's.
* The star system screen's rings go by the true holder or settler, scanned or not, as the
  original's; the Guardian's is white.
* A colour under a rect's own name in `View::tints` is for its `BINFODSP` picture only, so
  the frames round the flags stay white.

## Left

* The ballot's flags and the ring of a planet with only a settler were not seen in the
  running client. The planet screen's row and the Guardian's white ring were seen only with
  Voross's planets given to others in a scratch build: on the turn 200 KLACKON save the
  player shares no system. There is no picture of the original for those.
* The black over HISTORY's rows that are not picked is the port's own; how the original
  dims them, if it does, was not found.
* The turns written beside a star (ETA) and the picked star's marker lie over everything
  in the port; their place in the original's order was not read.
