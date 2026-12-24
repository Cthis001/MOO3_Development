# Handoff: lost and new task forces in the FLEETS list (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan: [`docs/plans/lost-and-new-task-forces.md`](../../plans/lost-and-new-task-forces.md).
Rules: [`ships-and-task-forces.md`](../../reverse-engineering/ships-and-task-forces.md),
"Names and empty task forces", read in the original's code.

* A task force with no ship left goes at the end of the turn it was lost in
  (`GameState::clear_lost_task_forces`), whatever took its ships. Its place in
  the empire's list is free for the next one.
* Task forces the computer or the viceroy forms are named as the original's:
  "15  Col Det" (`fleet::made_name`). The number is the length of the empire's
  list, so several can share it.
* No original bug was found or kept. The save version and the network protocol
  are unchanged.

## Checked

On the real saves: `tests/original.rs` passes on every set. Seven turns from the
KLACKON turn-200 save without orders leave no empty task force in any empire
(main had 20), and none of the 105 new ones is called "Task Force N". Not seen:
a new colony task force of the person's own, and the FLEETS tab on screen.

## Left

* After a space battle the original also ends a task force that lost its last
  colony ship, outpost ship or transport: the other ships go to the reserve and
  living troops to the pool. The port leaves the escorts on the map and loses
  the troops.

## For the next QA

Play the KLACKON turn-200 save on to 207. The FLEETS tab should have no row
with 0 ships, and new colony ships should read "15 Col Det". A game saved by an
older build keeps its "Task Force N" names; its empty rows go with the next
turn.
