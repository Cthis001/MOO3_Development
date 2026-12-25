# Handoff: keys behind questions, panels and notes (row 9.22), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../../docs/project-plan.md). The handoff before
(hand-set taxes and spending) is in
[`docs/handoffs/kept-orders/`](../../../docs/handoffs/kept-orders/handoff.md): its "Left"
still stands, as do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/keys-behind-questions.md`](../../../docs/plans/keys-behind-questions.md). The
table of every key behind every kind of panel is in
[`ui-layouts.md`](../../../docs/reverse-engineering/ui-layouts.md), "Keys behind panels, notes and
questions".

* Panels lie over each other: the one on top keeps its field in `Hud`, those it covers
  wait in `Hud::under`. Open a panel with `Hud::cover` first; `Hud::settle` brings the
  one below back.
* Ctrl+S and Ctrl+O open over anything in the game. `b` and the keys that move the map
  work behind a Master's note.
* No key ends the program: Escape on the main menu does nothing.
* Escape follows the original's order, with its dead cases
  ([`docs/original-bugs.md`](../../../docs/original-bugs.md)).
* Client only: no turn rule, state hash or `PROTOCOL` changed.

## Left

* Only QA's three points were watched in the original; the rest of the table is read.
  Worth a look there: Escape with SAVE GAME over LOAD GAME, `c` behind a question, and
  Escape on Race Picks from GAME MENU.
* Not traced: Enter on the question about saving over a save, and which keys act behind
  the questions of SHIP DESIGN and the task force screen.
* Space combat's own key table (row 9.22).
