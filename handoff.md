# Handoff: the original's functions checked against the port (8.9 to 8.12), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (rows 8.9 to 8.12). The
previous handoff (coverage map, 2.14): `git show 16707b6:handoff.md`.

## What this thread did

cthis asked for the coverage map's gaps as due-outs, the Direct rows done in
their own thread, and a verification cut sheet to work through. Plan and
results: [`docs/plans/function-due-outs-direct.md`](docs/plans/function-due-outs-direct.md).
Four stacked PRs, one per row: 458 (8.9), 459 (8.10), 460 (8.11), 461 (8.12).

- Every function the cut sheet lists for rows 8.9 to 8.12 (229) now has a
  verdict in [`docs/parity/function-verdicts.tsv`](docs/parity/function-verdicts.tsv)
  (columns: address, row, verdict, port file, note): Covered, Gap or N/A.
  Covered ones are cited by address in the port file, in a comment block
  under the file's `//!` header ("Original functions this module covers").
- New tool `tools/re/cite_verdicts.py` writes those comment blocks from the
  TSV. `tools/re/cut_sheet.py` takes the TSV as a third argument, ticks the
  decided functions and shows each verdict.
- Totals: 8.9 77 Covered, 19 N/A, 14 Gap; 8.10 43, 11, 13; 8.11 19, 10, 0;
  8.12 14, 7, 2. No rule changed anywhere: comments, docs and tools only.
- One original bug logged: row 90 of `docs/original-bugs.md` (leader
  modifier events never find a leader).
- Found unused in the original too: `SpeciesPrefs` (`0x556500`, loaded at
  tech handler `+0x128`, never read) and spy office slot 48 (`0x68acd0`,
  never called).

## What is next

- The 29 Gaps (`awk -F'\t' '$3=="Gap"' docs/parity/function-verdicts.tsv`),
  grouped by subject, one thread each:
  - Order equality and sorting: a re-issued order replaces the old one,
    queue orders sorted (`0x61d270`, `0x61cb90`, `0x61ca30`). Touches
    multiplayer determinism; keep the sort stable and issuer-ordered.
  - Planet governor: goal map starting values, factory efficiency, farm
    and mine scrapping (`0x6427e0`, `0x643af0`, `0x643050`, `0x643e30`).
  - A person's colony and outpost target list (galaxy map orders 66 and 68;
    `0x4cc0f0`, `0x626210`, `0x626980`, `0x626ad0`, `0x626fa0`).
  - Reserve ships and pool ground units (orders 56, 76, 84; empire slots
    234, 239, 240).
  - Designs deleted or made obsolete left in planet queues (planet slots
    68, 69).
  - Labourers in empire tallies (slots 19, 20); research share (slot 331).
  - Spy office orders 11 and 12 (slots 158, 163); tAICommerce order 21
    (`0x61b310`); foreign office leader jobs (`0x620530`).
  - Untraced empire slots 98, 221, 330, 333: trace use first.
  - The client's autosave every N turns (`0x4b1390`).
- QA rows 8.1 to 8.8 are with the visual QA, unchanged by this thread.
- cthis has not yet OK'd merging 458 to 461; merge in order, each on green.

## Notes for the next thread

- Regenerate after any verdict or citation change, from the repo root:
  `O=C:/Users/c_thi/MOO3_RE/out; python tools/re/coverage.py --functions $O/functions_2026-12-20.tsv --vtables $O/vtables.json --mob $O/Spreadsheets.mob --tsv $O/function_coverage.tsv --md docs/parity/function-coverage.md`
  then `python tools/re/cut_sheet.py $O/function_coverage.tsv docs/parity/function-cut-sheet.md docs/parity/function-verdicts.tsv`.
- A cited function drops out of the cut sheet's "listed" count, so the
  rows' listed numbers shrink as verdicts land; the TSV keeps every one.
- Decompiles of all 229 functions: `MOO3_RE/out/due8/<addr>.c`.
- The player build was not rebuilt (cthis wants the Linux 100-turn
  comparison first).
