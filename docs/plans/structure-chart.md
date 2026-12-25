# Plan: a structure chart of the original's functions against the port

cthis asked (2026-12-23) for a program flowchart / structure chart of every
function and relation found in the original, showing what the port has and what
it still needs. This is reading and documenting only: no game code changes.

## Goal

One interactive page with four views, made by a script so it can be made again:

1. **Flowchart**: the program from start-up through the turn's steps to the end
   of the game, each step with the original functions that do it.
2. **Structure chart**: the areas of the game, their classes and groups, and
   which area calls which.
3. **Functions**: every function Ghidra found, with its callers, callees, the
   spreadsheets it reads, our notes, and the port code that covers it.
4. **Work left**: the open rows of [`project-plan.md`](../project-plan.md).

## Steps

1. Rerun `tools/re/coverage.py` on current main; commit the refreshed map.
2. `tools/re/structure_chart.py`: join the function index (names, callees), the
   coverage TSV, `function-verdicts.tsv`, the write-ups, the Rust comments that
   cite addresses, `original-bugs.md` and the plan rows into JSON.
3. The page itself (`tools/re/structure_chart/index.html`) reads that JSON.
4. Check: totals equal the coverage map's, samples against the sources, every
   view on a wide screen and a phone, no script errors.
5. Publish privately, write `handoff.md`, open the PR.

## Status of a function

| Status | Rule |
|---|---|
| Implemented | A Rust file cites its address, or its verdict is Covered |
| Partial | Cited, but the citing comment says part is not ported; or not cited while the port reads the same spreadsheet data |
| Missing | Verdict Gap: checked, and the port does not do it |
| Unchecked, explained | A write-up explains it; nothing in the port points at it |
| Unchecked | Nothing points at it |
| Not needed | Verdict N/A |

Helpers, small class methods, engine code and third-party code get no status of
their own unless the port cites them. "Implemented" means port code was written
against the function, not that a side-by-side test passed.

## Limits

* The call graph holds direct calls only. Calls through a class's method table
  are not in Ghidra's index, so a function with no callers here is usually a
  class method, not dead code.
* The JSON and TSV stay outside the repo, as `function-coverage.md` says. The
  repo holds the scripts, the page's code and the summary.

## What was found (2026-12-23)

* **The function index had holes.** `moo3.exe` carries its own sorted list of
  16,161 functions, CodeWarrior's exception table at `0x8d0000`. The Ghidra index
  lacked 2,603 of them (498 KB), among them planet methods the write-ups already
  cite (`0x69c8b0`, `0x6a9780`). `vtables.json` also stopped at the first empty
  slot or second base of a class: `tPlanet` has 375 slots, not 74. Both are fixed
  by `recover_functions.py`; the slot numbers in our notes agree with the new lists
  (planet slots 44, 45, 321 and 360 checked).
* **Totals** (main at `c88841e`): 3,039 rule functions. 1,963 implemented, 10
  partial, 2 missing, 245 explained but unchecked, 132 unchecked, 687 not needed.
  The implemented ones hold 84% of the rule code by size. The page itself is made
  again from main once a day (cthis asked, 2026-12-23), so it is newer than this.
* **Three verdicts were out of date** (`0x6427e0`, `0x643af0`, `0x659fd0`): the port
  has had them since PR 488.
* 3,629 functions have no class of their own in the chart. Row 9.42 links 2,267 of
  the old index's to the code they serve (`function-links.tsv`); the chart does not
  read that file yet.

Not done: the cut sheet (`function-cut-sheet.md`) was not made again, since QA is
working from it; the class of region and economy area methods, whose method tables
have no name next to them.
