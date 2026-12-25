# Plan: Finance grants, net surplus and two planet figures (row 7.14)

**Goal:** three figures QA found beside the original's (KLACKON turn 200) come out the same.

| | Original | Port before |
|---|---|---|
| Grants to Planets, five clicks on the right arrow | 9,855 to 49,277 AU | 9,855 to 108,411 AU |
| Ledger's net surplus after them | -8,891 AU | +31,331 AU |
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
