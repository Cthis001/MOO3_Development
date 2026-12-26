# Handoff: parity that guards itself (row 7.4), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md).
Plan and outcome: [`docs/plans/parity-floors.md`](../../plans/parity-floors.md).

## What this thread did

* `moo3-sim/tests/parity_floors.rs` fails when the port matches less of the
  original's saves than it did: four games, 80 turns, about 35 figures each.
  How to run it and raise a floor: [`floors.md`](../../parity/floors.md).
* `autosave_compare`, `battle_compare` and `landing_compare` still print the
  misses. They count with the same code now (`tests/common/`).
* `every_section_reads_exactly` no longer expects a relation for each player:
  on one map's turn 1 only two empires have met. It reads `MOO3_COMPARE_DIR`.
* `original.rs` needed nothing: row 9.92 had fixed it. All 38 tests pass on
  seven sets, with the turn-200 save alone among them.

## For every thread that changes a turn rule

Run `driver.sh parity` on cthis's PC before the merge. CI has no saves, so
there the floors are skipped.

## Left

* The computer opponents' wars and spies against the long game, and the other
  gaps at the end of row 7.4.
* The floors cover one turn from each save. Nothing guards how far a game
  drifts over many turns.
* Battles have only the probes' three counts (row 8.1 is set aside). A battle
  the port wrongly fights without loss counts as a match, so mending that can
  lower a count: then lower the floor by hand and say why.
