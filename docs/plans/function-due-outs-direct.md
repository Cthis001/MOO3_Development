# Plan: function coverage due-outs, Direct rows 8.9 to 8.12

Thread started 2026-12-21 from cthis's ask to split the coverage map's gaps
(row 2.14) into QA rows (8.1 to 8.8, the visual QA) and Direct rows (8.9 to
8.12, this thread). The checklist is each row's section of
[`function-cut-sheet.md`](../parity/function-cut-sheet.md).

## Rules for this work

* Keep the sim deterministic (fixed-point, seeded RNG drawn in the same
  order on every machine). Any new dice must come from the same stream the
  original uses, at the same point in the turn.
* Keep the original's broken behaviour; log each one in
  [`original-bugs.md`](../original-bugs.md).
* Do not rebuild the player build (cthis wants the 100-turn comparison
  first). Do not touch the Linux QA PC.
* One PR per row. Ask cthis before merging.

## How each function gets its verdict

1. Decompile every listed function of the row (Ghidra `Decomp.java`, output
   `MOO3_RE/out/due8_direct.c`, not committed).
2. Read it with the write-up that already traces it (the cut sheet's
   "Write-ups" column) and find the port code that does the same job (the
   "Look in" column is the first guess).
3. Verdict:
   * **Covered**: the port does it. Add a comment naming the address and
     what the original does there (`// Original: 0x6c2aa0 tSector slot 78 ...`)
     at the port code, so `coverage.py` marks it cited and it leaves the sheet.
   * **Gap**: the port does not do it, or does it differently. Fix it in the
     row's PR when it is contained (a formula, a missing table read, a roll);
     otherwise record it with what differs, for a later PR.
   * **N/A**: not a game rule (drawing, a debug or test screen, a getter only
     the user interface reads, save/network copying).
4. Gaps and N/As are recorded in `docs/parity/function-verdicts.tsv`
   (address, row, verdict, note). `cut_sheet.py` reads it and fills the
   Verdict column, so a regenerated sheet keeps them.
5. Rerun `tools/re/coverage.py` and `tools/re/cut_sheet.py`; update the row's
   status in `docs/project-plan.md`.
6. `cargo test` for the crates touched, `cargo clippy`, and a one-turn compare
   against the autosaves (run-moo3 skill) when a rule changes.

## Order

1. Tooling: `cut_sheet.py` reads the verdicts file (in the 8.9 PR).
2. **8.9** economy: `tEmpire`, `tSector`, `tPlanet`, DEA methods, colony
   requests (110 listed).
3. **8.10** computer players: AI ministries, planet governor, AI commands
   (67 listed).
4. **8.11** research and espionage rolls: `TechTables`/`SpeciesPrefs`
   (`0x556500`) and spy slot 48 (`0x68acd0`) first (29 listed).
5. **8.12** turn order, orders, new game setup and rule tables (23 listed).
6. `handoff.md` rewritten at the end.

Functions under 150 bytes (in the workspace TSV) are checked only where a
listed caller leads to them.

## Results

Filled in per row as each PR lands.

* **8.9** (first PR): 110 listed, 77 Covered, 19 N/A, 14 Gap. Tooling: `cut_sheet.py` reads
  the verdicts file; `tools/re/cite_verdicts.py` writes each Covered verdict as a comment block
  at the top of its port module. No rule changed: every gap needs more tracing (who calls the
  slot, what the order does) before it can be ported, so they are listed in the plan row.
* **8.10**: 67 listed, 43 Covered, 11 N/A, 13 Gap (listed in the plan row). No rule changed.
* **8.11**: 29 listed, 19 Covered, 10 N/A, 0 Gap. `SpeciesPrefs` and spy slot 48 are both never used by the original. No rule changed.
* **8.12**: 23 listed, 14 Covered, 7 N/A, 2 Gap (the order type table, the autosave). No rule changed.
