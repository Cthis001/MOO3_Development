# Plan: the last lists act when the mouse button is let go

Row 7.14 of [`project-plan.md`](../project-plan.md), what
[rows of lists](list-rows-let-go.md) left. Client only: no turn rule, order, protocol or save change.

## Steps

1. Read in the original's code what each list's hook does with a press and a release, and set it beside what
   QA saw (race cards, SPECIALS and parts, SHIP INVENTORY and the rings on the release; FLEETS at the press).
2. Note the rows where each list is drawn: flags and colours, picks, SPECIALS, the lines and rings of both
   ASSEMBLY screens, the games of MULTI-PLAYER SETUP, the ground battle's DETAILS.
3. The rings: the press may start a drag, the release picks. A drag does not pick.
4. The same script on the port before and after, with double clicks, drags from row to row and held arrows.
5. Tests, `ui-layouts.md`, the plan row, the handoff.

## What came out

All of them wait for the release; FLEETS' rows act at the press, as they did. The tables are in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "Rows of lists".

* Since buttons began to wait ([held buttons](held-buttons.md)) a ship in the rings could not be dragged: the
  drag began in the click, which by then came as the button was let go.
* The arrows of the list of games did nothing, before that too: the click went to the arrow as a button.
