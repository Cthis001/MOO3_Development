# Handoff: the lost-assault and new-spy SitRep lines (row 8.2, G3), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
bombardment phase) is `git show 5a93319:handoff.md`; its "Not done" list
still stands, as rows 9.16, 9.59, 9.60 and 9.61 and the MILITARY INFO overlap.

## What this thread did

Branch `claude/project-thread-x1gdv0`. Plan:
[`docs/plans/8.2-lost-assault-and-spy-lines.md`](docs/plans/8.2-lost-assault-and-spy-lines.md).

* No code changed: the port was right. Each report has three texts and the
  original picks one with `rand()`. The rows were read from the install:
  * lost assault: the port's line is `SBATTL07` and the original's "unable to
    smash the defenses" is `SBATTL09`, both texts of `SBAttackLost`;
  * "overwhelmed and have lost the battle" is `SBATTL02` of `SBDefendLost`,
    told when our own planet's defence fails, not our attack;
  * new spy: the port's line is `NEWSPY03` and the original's `NEWSPY01`,
    both texts of `SpyBuilt`.
* `sitreps.md`, "Telling an alternate from a difference", lists these rows
  for QA.

## For the next QA

* Before logging a SitRep wording gap, run `cargo run -p moo3-data --example
  sitrep_ls -- INSTALL_DIR WORD` with a word of each line. Same row: no gap.
* The original's pick cannot be matched, so one run never shows all three.

## Checked

* The rows were printed by `sitrep_ls` at 5a93319 with the original install.
* Documents only, so no tests were run here and neither game was played.
