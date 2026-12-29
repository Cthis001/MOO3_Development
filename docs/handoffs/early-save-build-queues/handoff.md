# Handoff: build queues just after loading early saves (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/early-save-build-queues.md). Display only: turn rules, dice and network protocol are unchanged.

* **Evon and Ithkul turn 5 are chance.** The viceroy queues one more area as the loaded turn opens, by dice. With 20 of 60
  dice the port gives every one of the original's figures, a turn later too for the Evon.
* **A second area of the same kind in one region shows its own turns left** (Ithkul turn 4: 3, not 1).
* **The top bar cuts each planet's industry to a whole number** (Evon turn 1: 47, not 48). Food and minerals are still rounded.

## Left

* For QA: compare a loaded save's production, expenses and Colony Ship turns only where both games queued the same kind of
  area. Turns left on second areas can be checked again; where they still differ with the same queue, it is something new.

## Traps

* Equal figures on every reopening do not rule chance out: both games repeat their dice after a load.
