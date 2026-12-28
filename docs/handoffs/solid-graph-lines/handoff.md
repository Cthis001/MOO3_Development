# Handoff: solid lines on the HISTORY graph (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).
Plan and causes: [`docs/plans/solid-graph-lines.md`](../../plans/solid-graph-lines.md).
Rules: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "The HISTORY graph" and "Lists that
scroll by pixels". Client only: no turn rule, order, protocol or save change.

## What this thread did

* **The graph's lines** are solid in a window of any size. PR 714 drew them a column of the original's
  pixels at a time and rounded the width by itself, which left gaps wherever the window is not a whole
  number of times the original's 800 by 600. Its grid is as it was.
* **A text or list set into its box** is cut at the box's foot. A leader's description showed the tops
  of a sixth line below its box; set beside the running original on a turn 100 save.
* **PLANETARY INFRASTRUCTURE** shows the original's empty picture, black with a white edge, while
  nothing is picked.

## Left

* **Celox V's Tax Income** (Trilarian, turn 41): 1171 in the original, 1172 in the port. QA's save is on
  the Linux PC and was not opened here. Whether it is rounding or the dice of a just loaded save is open.

## Traps

* A thing drawn pixel by pixel into a `battle_canvas::Canvas` must round both its edges, not its
  place and its size. At 800 by 600 the two agree, so look at 1280 by 800 as well.
* The original can load any `.gam` put into the `SaveGameFiles` of its scratch copy; take it out after.
