# Handoff: ships and banners on the star map (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(unrest in new games) is in
[`docs/handoffs/early-unrest/`](docs/handoffs/early-unrest/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan and causes:
[`docs/plans/map-fleets-and-banners.md`](docs/plans/map-fleets-and-banners.md). The
rules: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "What the map draws
over what, and pictures in a colour". Client only.

* Ship pictures, their arrows and the banners go in `Hud::stars`, the layer under the
  nebulae, so the clouds' light falls on them. Names stay over it. That was the whole
  difference at Achird and Tania; no state of a task force matters.
* `system_screen::coloured` follows the original's drawer to the step, and also colours
  the flags, the grey frames and the stars with Borders on.
* `scene::star_mark`: a capital counts as having a Mobilization Center, so capitals have
  the `_baseseat` frame, grey for other empires'.

## Left

* `tinted`, a plain multiply, is still used for the star system screen's rings and marks,
  the picked star's panel flags and the PLANETS list. Whether the original draws those
  with `0x747280` too was not read.
* The turns written beside a star (ETA) and the picked star's marker lie over everything
  in the port; their place in the original's order was not read.
