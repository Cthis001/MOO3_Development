# Handoff: unrest in new games is chance (row 9.8), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(no ships lost on the turn auto-run is stopped) is in
[`docs/handoffs/auto-run-stop-losses/`](docs/handoffs/auto-run-stop-losses/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan, figures and evidence: [`docs/plans/early-unrest.md`](docs/plans/early-unrest.md).

* New games are calm. The unrest QA saw came from raising the homeworld's tax by
  4 points on turn 1. The original's own save has the same unrest from it; that
  most of its regions stayed calm was the dice. How the raised tax comes down again
  (turns 5 to 11) matches to the last bit. No rule changed.
* `crates/moo3-sim/tests/early_unrest.rs` measures it again: new games over
  seeds, with or without the orders, or an original save played on.
* PR 596: START NEW GAME opens with the original's own defaults (no limit on turns
  or combats, ten-minute combats, auto-run 0).
* The missing Master's note was the setting switched off on QA's PC.

## Left

* The plan's "Found on the way": original saves lose the person's kept tax and
  share orders on load, and shares the person did not move are kept as theirs.
  Both change how turns come out, so read
  [`docs/decisions/save-format.md`](docs/decisions/save-format.md) first.
