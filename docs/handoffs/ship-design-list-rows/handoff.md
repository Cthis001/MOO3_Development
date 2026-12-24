# Handoff: Ship Design's list rows (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan: [`docs/plans/ship-design-list-rows.md`](../../plans/ship-design-list-rows.md).
Figures: `ui-layouts.md`, "SHIP DESIGN: the rows of its two lists".

* The designs stand 17 apart and the parts 15, each drawn from the original's own row
  template (`moo3_client::design_lists`), not from the shared 18-pixel table.
* CURRENT DESIGNS shows five designs and the top of a sixth on the KLACKON turn-200 save.
* The parts are in the original's wide font. The picked design is pale grey, not light blue.
* Both lists scroll by pixels: arrows, track, thumb and wheel.

## For the next QA

* KLACKON turn 200, Ship Design: compare both lists with the original on Linux, at the top
  and scrolled to the end, and the wheel's step.
* Click rows after scrolling: the row under the pointer must be the one picked.

## Left

* A changed filter or Hide Obsolete puts the designs back to the top in the port. What the
  original does then is not traced.
* With Hide Obsolete off the original adds a mark after obsolete designs' names; the port's
  list does not.
* SELECTED ITEM INFORMATION's scroll bar is greyed when everything fits; the original's
  turn-26 pictures show none.
