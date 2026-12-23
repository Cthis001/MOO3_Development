# Plan: section 9 discovery pass (original against port)

Asked for by cthis on 2026-12-23: loop through the plan from row 9.2 on the
Windows PC and compare the original with the port, the way the QA on the Linux
PC does for section 8. This pass compares and logs. It changes no game code;
each gap is fixed later by its own row's thread.

| Step | What | Done when |
|---|---|---|
| A | For each row, read what it claims is missing, and check it against main (threads have closed parts of rows since) | the row says what is still open |
| B | Direct rows: load the original's own autosaves (`MOO3_RE\longrun`, 71 turns in a row) in the port, play 1 to 30 turns, compare with the original's save of that turn; trace the exe where a figure is far off | a verdict with numbers in [`../parity/verification-9.md`](../parity/verification-9.md) |
| C | Screen and Assets rows: both games side by side on this PC, same save, one screen at a time | verdict and screenshots (kept outside the repo) |
| D | Log each gap in its row of `project-plan.md`; a gap no row covers gets a new row | plan updated in the same PR |
| E | `handoff.md` replaced; push | branch pushed |

Order: 9.2, 9.3, 9.4, 9.10, 9.11, 9.6, 9.7, 9.35, 9.36, 9.38, then 9.12, 9.13,
9.17, 9.33, 9.34, 9.37, 9.43, 9.45 to 9.56, then the Screen and Assets rows.
Row 8.1's battles wait for cthis's play-through, so 9.12, 9.13 and 9.29 come
after it. The Linux QA has the 8.x rows.

The verdicts are the Linux QA's: Covered (the port matches), Gap (it differs),
N/A (not a game rule), BLOCKED (cannot be tested until something named exists).
