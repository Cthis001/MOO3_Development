# Handoff: coverage map of the original's rule functions (2.14), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 2.14). The previous
handoff (map stars and fleet moves, 7.14): `git show dd84eeb:handoff.md`.

## What this thread did

cthis asked whether the decompiled original's functions can be compared with
the port's to see what is left. Plan and results:
[`docs/plans/function-coverage.md`](docs/plans/function-coverage.md). One PR.

- `tools/re/coverage.py` finds the original's game-rule functions by
  evidence (spreadsheet names they read, game-class vtables, rule write-ups
  that cite them), sets aside engine code, third-party libraries and the
  save/network field copiers (callers of `0x6eb550`), then gives each rule
  function a status: cited (a Rust file names its address or Ghidra label),
  same data (the port's sim/data code reads its spreadsheet names), traced
  (a write-up only) or unseen.
- [`docs/parity/function-coverage.md`](docs/parity/function-coverage.md) is
  its output: totals, a table by subsystem, gap lists (functions of 150
  bytes or more) and where the port's citations sit. Generated; do not edit
  by hand, run the script again.
- Refreshed the Ghidra function index (read-only run):
  `MOO3_RE/out/functions_2026-12-20.tsv`. Full per-function TSV:
  `MOO3_RE/out/function_coverage.tsv`. Hand-check decompiles:
  `MOO3_RE/out/cov_sample.c`.
- Result: 2,519 rule functions (1.12 MB); by bytes 69% cited, 4% same data,
  15% traced only, 9% unseen (759 functions). 2,288 functions (390 KB) the
  method cannot place.

## What is next

- cthis approved the map (2026-12-21) and asked for the gaps as due-outs:
  plan section 8, rows 8.1 to 8.12. QA rows 8.1 to 8.8 (battles, ground
  combat, special stars, diplomacy, Senate, reports, ship designs, leaders
  and events) go to the visual QA to verify, fix and merge; Direct rows 8.9
  to 8.12 (economy class methods, AI, research and spy rolls, turn order and
  setup) go to their own thread. The checklist is
  [`docs/parity/function-cut-sheet.md`](docs/parity/function-cut-sheet.md)
  (`tools/re/cut_sheet.py`): each function ends Covered (cite its address in
  the port), Gap or N/A.
- First Direct candidates: `TechTables`/`SpeciesPrefs` (`0x556500`) never
  read by the port; spy slot 48 (`0x68acd0`).
- The classifier is rough: the subsystem keywords and the engine class list
  live at the top of `coverage.py`; tune them when a row looks misfiled.

## Notes for the next thread

- Run from the repo root:
  `python tools/re/coverage.py --functions C:/Users/c_thi/MOO3_RE/out/functions_2026-12-20.tsv --vtables C:/Users/c_thi/MOO3_RE/out/vtables.json --mob C:/Users/c_thi/MOO3_RE/out/Spreadsheets.mob --tsv C:/Users/c_thi/MOO3_RE/out/function_coverage.tsv --md docs/parity/function-coverage.md`
  then `python tools/re/cut_sheet.py C:/Users/c_thi/MOO3_RE/out/function_coverage.tsv docs/parity/function-cut-sheet.md`
  (under a second each). Refresh the index with
  `tools/re/ghidra/run_script.ps1 -Script FunctionIndex.java` when Ghidra
  labels change.
- `vtables.json` is from 2026-12-09; classes recovered since are missing.
