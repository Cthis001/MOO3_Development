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
* The FLEETS list shows 10 rows 37 apart, and names alike stand as the
  original's sort leaves them ([`ui-layouts.md`](../../reverse-engineering/ui-layouts.md),
  "FLEETS: row spacing and the order of equal names"). "15 Short Pack" was
  never an extra task force: one row too many fitted.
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

* The port keeps no place for a task force in its empire's list, so among names
  alike a new one is sorted after the others where the original has it in the
  empty place it took.

A smoke test on seed 7 showed fewer ships on the map after the first part. All
five task forces that went in 20 turns had lost their last ship in battle; the
older build let the empty ones fly on and explore.

## For the next QA

On the KLACKON turn-200 save, right after the program starts, the FLEETS list
should end its first page at "15 Col Det" and have Drakka's "10 I.F. Det"
before Achird's. Opening the tab again can swap those two, in the original too.

Play the KLACKON turn-200 save on to 207. The FLEETS tab should have no row
with 0 ships, and new colony ships should read "15 Col Det". A game saved by an
older build keeps its "Task Force N" names; its empty rows go with the next
turn.
