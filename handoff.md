# Handoff: the star map and a new task force (row 8.7), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (SitRep
reports in the original's order) is in
[`docs/handoffs/sitrep-order/`](docs/handoffs/sitrep-order/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Client only: no turn rule, order, protocol or save change. The whole story of
new task forces is in
[`docs/handoffs/new-task-force-same-turn/`](docs/handoffs/new-task-force-same-turn/handoff.md).

* QA found that the original's star map does not show a task force put together
  this turn. Its map keeps a list of ship pictures, made again only at a new
  turn, a load and the `b` key (`0x566fd0`). The port's does the same now
  (`Hud::list_fleets`), for the pictures, the fleet panel, the `f` key and the
  right click that sends a star's task forces.
* The fleet panel's picking was right already: it opens with every line picked,
  and a click on the only one takes the pick off.

## Left

* Tried in the running client on the turn-200 KLACKON save, but not with keys: QA
  could press `b`, `f` and Shift+`f` in the port with a new task force waiting.
* QA, in the original: ACCEPT a task force, close the screen, press `b`. Its
  picture should appear and it can be sent that turn. This was only read in the
  code.
* The original also sends a task force whose ship picture is dragged onto a star
  (`0x49de40`, from `0x568777`; read, not watched). The port has no such drag.
