# Handoff: SHIP TASK FORCE finished, the star panel (rows 8.7, 8.3), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the first
part of the SHIP TASK FORCE screen) is `git show 17d3fdc:handoff.md`; the
older ones it names still stand for what they leave open.

## What this thread did

Branch `claude/project-thread-fr4s2z`. Plan:
[`docs/plans/8.7-task-force-finish.md`](docs/plans/8.7-task-force-finish.md);
write-ups: `docs/reverse-engineering/ui-layouts.md`, "SHIP TASK FORCE
(ASSEMBLY)" and "The selected star's panel".

* SHIP TASK FORCE: every item of the plan. `Fleets::places` (the length of an
  empire's list) is new state, in the state hash. No golden hash changed, and
  neither did the save version (13) or the protocol (15).
* The star panel shows what the original's does, for every star.
* **The orders its planet lines gave moved** (settle, land troops, bombard,
  migration, open a ground battle) to the planets of the star system screen: a
  right click marks for migration or bombards, a second left click (not a
  double click) settles or lands troops.
* `--drag X,Y,X,Y` drags before a screenshot, and `--battle-time` also turns
  the ship models.

## Checks

fmt and clippy are clean. All tests pass with `MOO3_INSTALL_DIR` set but nine
of `moo3-sim/tests/original.rs`, which fail the same way without this change.
Row 9.55 says those tests read `MOO3_COMPARE_DIR`; they fail with it set to
`MOO3_RE\longrun` too.

## Left

* Ships of one speed: the original's order depends on every sort since it was
  started, so it can only be matched for a known start (bug 116).
* Checked in the program only, not on the original's screen: dragging, the
  dropdowns' sounds, the list's thumb, the model's turning, the grey buttons'
  rule, the order of empires on the panel.
* Other full screens keep their plain backing where the original dims the
  game.

## For the next QA

In the original on the turn-200 save: drag a ship between two rings (what is
drawn meanwhile), and the panel at a star with four or more empires.
