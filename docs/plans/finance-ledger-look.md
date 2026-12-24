# Plan: the Finance ledger's look and the top bar's short numbers (2026-12-23)

Source: QA's ledger check on main 65d445e, the KLACKON game at turns 200 and
201, both games side by side.

| | Original | Port |
|---|---|---|
| Ledger figure | `47,237 AU`, right-aligned | `47237`, left-aligned in a column |
| Balances | `1,857,562 AU` | `1887299 AU` |
| Ledger rows | bigger text, income rows further apart than expense rows, total at the foot of its box | 18-pixel plain list, total straight after the last line |
| Top bar treasury | `1.9M`, `2.0M` | `1888893` (cut off) |
| Top bar estimate | `(+9.6k)`, `(+9.1k)` | `(+9587)` |

## Not here

The amounts themselves (gifts from planets, tax, maintenance, the last
ledger from the save): the "planet AU figures" work owns them. This work
changes how figures are written and placed, not `main_screen::ledger` or the
sim.

## What the trace found

* The top bar's treasury is the money the empire has now (`+0x9c`), not a
  ledger balance; both of its figures are rounded to one place, not cut.
* All of the bar's figures but the unrest word use the short writer.
* The writers, the row template and where the totals sit are written up in
  `ui-layouts.md`, "How the ledger is drawn" and "The short number
  writer". Step 3's list of other users is there too.
* The original's totals count lines below 0 that are left out; the port's
  do not. That is an amount, so it stays as it is here.

## Steps

1. Trace, before any code: the ledger tab (`0x422b30`, rows `0x420ff0` and
   `0x421070`, template `budLedIE`, totals `BUDGINCT` and `BUDGEXPT`) for row
   spacing, fonts, alignment and the total's place; the number writer with
   separators; the short number writer behind the top bar (`0x450220`,
   `0x4516b0`): thresholds, decimals, rounding or cutting, negatives, and
   which other top bar figures use it. The exe decides; pictures confirm.
2. Failing tests first for both number writers (0, 999, 1000, the
   thresholds, just below each, negatives) and for the ledger's rows.
3. Port both writers in one place and use them for the ledger, its balances
   and every top bar figure that the original writes that way. List the
   other screens that use them; do not change those here.
4. Draw the ledger from the original's row template, not the plain table.
5. Screenshots before and after of the same save; compare with the original.
6. Format, clippy and tests. Save tests against main's result (nine
   `tests/original.rs` tests already fail on main with the present saves).
7. `ui-layouts.md`, `project-plan.md` (7.14), a fresh `handoff.md`, one PR.
