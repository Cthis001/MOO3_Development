# Plan: rows of lists act when the mouse button is let go

Row 7.14 of [`project-plan.md`](../project-plan.md), left open by
[held buttons](held-buttons.md). Client only: no turn rule, order, protocol or save change.

## Steps

1. Hold each kind of row in the running original: at rest, lit, down, dragged off, back, let go off it,
   let go on it. Some may work at the press.
2. `screen.rs`: a row the pointer finds, which gives way to the buttons on it and ends at its list's box.
3. Note the rows that wait where each list is drawn. Leave the others at the press.
4. AGENT INSERTION counts as an open tab while its box is open.
5. The battle panel and the GAME MENU beside the original's.
6. The same script on both games, before and after. Tests, `ui-layouts.md`, the plan row, the handoff.

## What came out

The two tables are in [`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "Rows of lists".
