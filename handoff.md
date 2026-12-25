# Handoff: the structure chart (row 2.15), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (a new
colony sends nobody away) is `git show c88841e:handoff.md`: its "Left" and "For
the next QA" still stand, and so do the older handoffs it names.

## What this thread did

Plan and findings: [`docs/plans/structure-chart.md`](docs/plans/structure-chart.md).
No game code changed.

* An interactive chart of the original against the port: flowchart, areas, every
  function, work left. Script `tools/re/structure_chart.py`; flowchart steps in
  `tools/re/structure_chart/flow.json`.
* `tools/re/recover_functions.py` adds 2,603 functions the Ghidra index lacked.
  `function-coverage.md` is made again from the full list.

## To make it again

`recover_functions.py` (once per function index), `coverage.py`, then
`structure_chart.py`; commands in `tools/re/README.md`. The full index, method
lists and coverage TSV are in the project files, `structure-chart/data/`. Use those
in place of `functions_2026-12-20.tsv` and `vtables.json` from now on. A daily
task makes the page again from main; its steps are in the project files,
`structure-chart/sync.sh`.

## Left

* 377 rule functions have no port code and no verdict. 127 of them
  are among the functions new to the list, which rows 9.39 and 9.40 did not have.
* 3,629 functions have no class in the chart; it does not read
  `docs/parity/function-links.tsv` (row 9.42) yet.
* The comment at `crates/moo3-sim/src/ground.rs:635` still says `0x5978a0` is not
  ported; line 1008 ports it.
