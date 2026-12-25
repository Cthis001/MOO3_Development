# Plan: Finance grants, net surplus and two planet figures (row 7.14)

**Goal:** three figures QA found beside the original's (KLACKON turn 200) come out the same.

| | Original | Port before |
|---|---|---|
| Grants to Planets, five clicks on the right arrow | 9,855 to 49,277 AU | 9,855 to 108,411 AU |
| Ledger's net surplus after them | -8,091 AU | +31,331 AU |
| DEA Productivity from Population | 148, 148, 134, 106, 141, 135, 157, 161 | 148, 147, 134, 105, 140, 135, 156, 161 |
| Tax Income after a click on the tax arrow | stays 3870 AU | 4006 AU at once |

## Tasks

1. **Trace** in `moo3.exe`: the budget arrows' step, what moves the other
   sliders, the ledger's source; how the colony factor is written; who writes
   Tax Income, and when.
2. **Tests first**, from QA's figures, then the client's fixes. No rule of the
   turn should change; if one does, follow `docs/decisions/save-format.md`.
3. **Check** on the KLACKON turn 200 save on the PC.
4. **Record**: `ui-layouts.md`, `original-bugs.md`, plan row, `handoff.md`; pull
   request, merge on Windows and Linux green.

## Result (2026-12-25)

No rule of the turn changed: the screens and what they order did.

* **Step.** The original's arrow moves the thumb one pixel, 4.1 thousandths of
  what can be spent, not 1%. All four sliders. The thumb now drags and steps
  as the original's, and past 1000 the others give way.
* **Net surplus.** It did not move the wrong way; it did not move. The port's
  ledger and top bar went by last turn's costs, the original's follow an order
  at once. After five clicks the port says -8,091: 31,331 less the 39,422 the
  clicks add. That is the original's figure too (first read as -8,891 by
  mistake).
* **DEA Productivity** adds a half before it rounds; all eight planets match.
* **Tax Income** follows the box only once the planet's screen is closed or
  goes to another planet.

Tested on the KLACKON turn 200 save on the PC, by the tests with `turn_200` in
their names, and in the game's window: the five clicks, the ledger, the top bar,
thumbs dragged from where they are drawn, and the tax arrow.
