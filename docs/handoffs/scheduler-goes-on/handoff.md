# Handoff: the Combat Scheduler goes on by itself (rows 8.1, 8.2), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/scheduler-goes-on.md). How the original does it: "How the last two phases go on" in
[`ground-combat.md`](../../reverse-engineering/ground-combat.md). Client only: no turn rule, order, protocol or
save change.

* A planet bombarded, or a ground battle fought, greys its AI Control and Control Combat buttons, and CEDE ALL once
  every one is done.
* When the last ground battle's report is closed with DONE, or COMMIT leaves it to the computer, the turn goes on
  by itself. NEXT PHASE there only ever asks whether to cede what is left.
* After DONE the other rows show AI Control again, whatever was picked. That is the original's own fault (bug 206).
* QA's third difference, the battle plan a ground battle opens on, is chance: both games draw evenly from the same 15.
  The original draws from a table by the planet's number, so one save always gives it the same plan.

## Left

* In a network game a player whose ground battles are all over gets the "Resolving" panel. In the original the
  page stays while battles between others go on.

## Traps

* The space and bombardment phases do wait for NEXT PHASE in the original; only the ground phase does not.
