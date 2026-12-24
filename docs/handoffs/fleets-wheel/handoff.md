# Handoff: the wheel on heavy screens (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan, cause and measurements: [`docs/plans/fleets-wheel.md`](../../plans/fleets-wheel.md).

* The FLEETS list always scrolled; the window stopped drawing while fast notches piled up.
* `App::refresh_soon` marks the screen out of date and the drawing lays it out once
  (`frame.rs`). The wheel, on every screen, and the animations (`turn_models`) use it.
  `App::refresh` still lays out at once, for what goes by the new layout straight after.
* Pictures go to the graphics card only as the window is drawn, the last ones only.

New code that answers fast input or a timer should call `refresh_soon`.

## For the next QA

* Linux: FLEETS, 40 notches 30 ms apart (`xdotool click --repeat 40 --delay 30 5`), and ten
  clicks on the arrow at the foot of the bar. Both must end on the last page (top row Achird
  on KLACKON turn 200). Only Windows was measured with the fix.
* Not tried with the fix: battles, multiplayer, a real mouse's wheel.

## Left

* Clicks still lay the screen out each time, so 40 clicks in a second show only at their end.
* FLEETS uses about half a core when idle: something on it or behind it asks for a new
  layout every 66 ms (`Assets::turning`) though nothing seen moves.
