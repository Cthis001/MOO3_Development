# Handoff: the unchecked rule functions (row 9.94), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (saves from
the build before load again) is `git show 081bbff:handoff.md`: its notes still
stand, and so do the older handoffs it names. Of the structure chart's "Left"
(`git show d1347ad:handoff.md`) the first item is done by this row.

## What this thread did

Plan: [`docs/plans/unchecked-rule-functions.md`](docs/plans/unchecked-rule-functions.md).
Findings: [`docs/parity/unchecked-rule-functions.md`](docs/parity/unchecked-rule-functions.md).
No game code changed.

* 387 functions of the original got a verdict in
  `docs/parity/function-verdicts.tsv` (row column `9.94`): 239 Covered, 125 N/A,
  23 Gap. The structure chart reads that file, so its daily sync shows them:
  no rule function is unchecked any more, and 25 are missing.
* 146 were read from Ghidra on cthis's PC
  ([`unchecked-rule-functions-from-code.md`](docs/parity/unchecked-rule-functions-from-code.md));
  the decompiler output is in `C:\Users\c_thi\MOO3_RE\unchecked377`. 241 were
  judged from their write-ups and the port's code.
* Four slips in the write-ups were corrected (`economy-turn.md`, `ai.md`,
  `ships-and-task-forces.md`, `planet-governor.md`).

## Left

* The gaps are not ported: cthis asked for the check, not the fixes. Rows 9.95
  (seats of government lost with their region or main planet), 9.96 (queued
  areas past the fourth, to confirm in the original first), 9.97 (a dead
  empire's regions) and 9.98 (small ones). The 14 battle gaps wait with row
  8.1.
* The Covered rows have no comment in the port's code yet.
  `tools/re/cite_verdicts.py docs/parity/function-verdicts.tsv` writes them; it
  touches many files, so run it when no other thread has code open.
* `command.rs`, the comment on `ScrapShips`: it gives order 75 for an orbital;
  the original uses 74 (`0x6ac880`).
* A possible original bug is not in `original-bugs.md` yet: a player who drops
  out of a network game has their planets bombarded again (`0x4b6c80`).
* The chart marks a cited function partial when a comment near its address
  says "the port has no"; `0x61e6d0` and `0x47f840` were such false alarms
  (`NEGATIVE` in `tools/re/structure_chart.py`).
* 3,629 functions still have no class in the chart; it does not read
  `docs/parity/function-links.tsv`.
