# Handoff: no ships lost on the turn auto-run is stopped (row 9.100), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before
(Shift+F4's picture, and the bars over the encyclopedia) is in
[`docs/handoffs/picture-key-encyclopedia-tabs/`](../../handoffs/picture-key-encyclopedia-tabs/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan, cause, and what the original does:
[`docs/plans/auto-run-stop-losses.md`](../../plans/auto-run-stop-losses.md).

* An empire that is a person's again by `SetController` has its advisers' orders that
  turn, so the maintenance budget is set and no forces are scrapped for want of it.
  This covers Ctrl+2, a loaded save made during auto-run, and a player who comes back
  to a network game.
* The player sees those orders before ending the turn (`Session::view`,
  `GameState::opened_for`). Read `view`, not `Session::state`, for anything shown.
* `PROTOCOL` is 34, with a kept save. `PastRules::back_without_advisers` keeps older
  saves loading.

## Left

* Read from the original's code, not watched in a running game.
* When a cut does come it takes far more than the shortfall (3 owed, 12 cut in the
  save this was found in). That is the original's own rule, in
  [`docs/original-bugs.md`](../../original-bugs.md), and is kept.
