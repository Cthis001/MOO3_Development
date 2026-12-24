# Handoff: the galaxy map's drawing (row 9.27), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (section 9) is
`git show 7375793:handoff.md`; its lists of what is left and what to check still
stand, as do the older ones it names.

## What this thread did

Plan and outcome: [`docs/plans/galaxy-map-drawing.md`](docs/plans/galaxy-map-drawing.md).
Rules, with addresses: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md),
"Turning the map, and what cuts it off" and "Ship pictures and the fleet panel".

* PR 508 had already matched the lanes, dust, nebulae, star sizes, names and zoom
  limits QA found on build 345925b.
* Ship pictures stand where the original's do, one for each empire, with the
  arrow in the owner's colour. The player's own with orders to leave are up and
  left of the star.
* A route shows only for task forces picked in the open fleet panel, or towards
  the star under the pointer. It is dashed and moves.
* The map and the star's panel stop at the menu bar and the tabs. The panel goes
  over the empire's figures.
* The map turns (`[` `]`, Insert, Page Up) and tilts (`;` `'`, Home, End); Enter
  sets it straight. Keys work while held. The wheel zooms about the middle.
* Home no longer shows the whole galaxy: the original has no such key.
* `--turn TURN,TILT` (degrees) turns the map in a screenshot.

## For the next QA

* Compare with the original on copy B: the map at turn 200 (`qaB_3_map.png`), the
  popups (`qaB_2_star_popups_a.png`), other zoom levels, and a turned and tilted map.
* How fast the wheel zooms: the original's step hangs on its frame rate, which
  nobody has measured; the port takes 60 frames a second.

## Left

* The number of turns the original writes beside the star under the pointer.
* The port draws a route under ship pictures and names, the original over them.
