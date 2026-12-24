# Handoff: the galaxy map's drawing, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 8e7162c:handoff.md` (star system screen, 9.26). What it and the ones
it names list as left, next or for the next QA still stands.

## What this thread did

Plan and outcome: [`docs/plans/galaxy-map-drawing.md`](docs/plans/galaxy-map-drawing.md).
Rules: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "Turning the
map, and what cuts it off" and "Ship pictures and the fleet panel".

* PR 511: ship picture places and arrows, routes, the popup's and the map's
  edges, turning, tilting, held keys, Home.
* PR 519: task forces away on an Antaran expedition are off the map, out of
  the fleet panel and out of the fleet hot keys. That was the fleet at Voross
  on the turn-200 KLACKON save. The panel's details name the end of the lane a
  task force is on; they said "None" on its last lane.
* Checked on cthis's PC on that save: the Voross picture is gone and the rest
  of the map is the same pixel for pixel; "15 Trans Armad" reads
  "Destination: Pinell".

## Left

* The fleet panel's details box cuts the bottom of the "Destination" line, and
  no scroll bar shows to reach it. Not compared with the original.
* The turns to arrive by the star under the pointer are not drawn; the route is
  drawn under the ship pictures, where the original draws it over.
* Not measured: the wheel's zoom step, and the speed of the route's dashes on
  screen. The fleet hot keys were not tried in the running game.

## Gotcha

`Fleets::task_forces` holds expeditions too. Ask `active()`, not
`!disbanded`, for the ones on the map.
