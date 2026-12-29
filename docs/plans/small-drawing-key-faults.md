# Plan: small faults of drawing and keys (rows 7.14 and 8.1), 2026-12-29

One PR, client only: no turn rule, state hash, save version or protocol changes.
Each item is checked in the original first (its code, and its running copy on this
PC where a picture tells more). One that resists is left with the reason.

| | Item | Where to look |
|---|---|---|
| 1 | LOAD GAME and LOAD DEV PLAN: header line, black tick at y 389 | pictures of both games |
| 2 | Edges of the UNREST and POPULATION CHANGES tabs | pictures of both games |
| 3 | Victory: grey headings for a victory that is off; forced labour | `0x45ea10`, `0x45d2c0` |
| 4 | A click on the PLANETARY heading | the structures list's click |
| 5 | FIND IT lights its row | `0x4b7890`, `0x4b7ee0` |
| 6 | Drop-downs scroll near their edges | `0x934d58` |
| 7 | The bar of a star panel's list | the star panel's layout |
| 8 | A department's open panel slides shut as it is left | the frames' close |
| 9 | The divider at AGENT INSERTION | the spy list's layout |
| 10 | Up and Down in End Game's and the Combat Scheduler's lists | `0x7075a0`, `0x705590` |

1. Check all ten; note what the original does.
2. Fix with a test each; picture before and after on the KLACKON turn-200 save.
3. fmt, clippy, all tests; `ui-layouts.md`, `original-bugs.md`, the plan's rows, `handoff.md`.
4. One PR, merged once Windows and Linux pass; then this thread's build output goes.

## Outcome (2026-12-29)

Compared with the running original on this PC, KLACKON turn 200, unless it says otherwise.

| # | Found | Done |
|---|---|---|
| 1 | The lines are the same in both, and neither has a black tick (LOAD GAME; the original's LOAD DEV PLAN is the same panel) | Nothing to do |
| 2 | With UNREST open the original's POPULATION CHANGES is grey and under the box's edge; the port had it white and over the edge | Fixed |
| 3 | `0x45ea10` greys `VctSenHT` and `VctAntHT`, but no layout has a rect of either name, so no heading is ever grey. Forced labour was done in PR 768 | Nothing to do |
| 4 | The click lets the picked line go, lights the planet's block and greys REMOVE THIS ITEM; all else stays | Fixed |
| 5 | FIND IT lets the lit row go, and it stays so in the table of contents | Fixed |
| 6 | A pixel of the thumb for each picture drawn, within 9 pixels of the top or foot | Fixed, at 60 a second |
| 7 | A bar from the fifth empire on (read in the layout, not seen: no save at hand has such a star) | Fixed; the wheel there is left |
| 8 | Filmed: AGENT INSERTION slides shut, then PERSONNEL does. A quarter of a second | Left: every way out of a department would have to wait for it |
| 9 | The strut lies over the box's edge, so no line parts the tab from the box | Fixed |
| 10 | End Game's list never has a picked line, so scrolling is right. The Combat Scheduler's outline moves (read in the code, not watched) | Fixed in the Combat Scheduler |
