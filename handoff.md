# Handoff: intelligence and open-border agreements (plan 9.44), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (five
parallel threads: 9.5, 9.1, 8.2, 9.9, 9.8) is `git show a8edde1:handoff.md`;
its open points still stand.

## What this thread did

Item 5 of U-10 only, following
[`docs/plans/9.44-intelligence-open-border.md`](docs/plans/9.44-intelligence-open-border.md).
Branch `claude/project-thread-woyf38`, PR #477, not merged (merging needs
cthis's yes). No player build.

1. **Intelligence (27)** shares exploration: each turn every star one of the
   two has explored is explored for the other, with no report (`0x5ca6f0`,
   `0x403f80`). It draws no dice and its value never moves. Ported:
   `diplomacy::ongoing`, `Diplomacy::sharing`, `Fog::share`.
2. **Open border (28)** is only a 1.3 trade multiplier. Agreements run in
   the order made, so it raises only an economic agreement made after it,
   and the computer never makes them that way round. It gives no passage.
   The port already did this; a test pins it (`original-bugs.md` 98).
3. **The trade multiplier is back at 1 before the orders** (`0x5bebf0`), so
   sanctions, embargoes and open borders never reach the planets' port
   trade. The port let last turn's through. Ported:
   `Diplomacy::reset_trade` (`original-bugs.md` 99).

Write-ups: `diplomacy.md` ("What intelligence and open borders do"),
`economy-turn.md` ("Trade").

## For the next thread

- **U-10's row** in `docs/parity/re-audit-unresolvable.md` is not edited
  here, because PR 475 (open) changes the same line. Once both are merged,
  take item 5 out of that row and point it at plan 9.44.
- Bug rows 98 and 99 sit above row 95 so that this PR and PR 475 (rows 96
  and 97) merge without a conflict; put them in order once both are in.
- The other U-10 items are untouched.

## Gotchas

- The main Ghidra project was locked by another thread; the copy at
  `C:\Users\c_thi\MOO3_RE\w98` was used (`run_script.ps1 -Work`), so keep
  it for now. This thread's output is in `C:\Users\c_thi\MOO3_RE\u10_5`:
  `d1_annot.c`, `d2.c`, and the scans `scan.py`, `scan2.py`, `callers.py`
  (direct callers of an address, in seconds).
