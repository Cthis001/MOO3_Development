# Celox V's Tax Income, 1171 and 1172 (row 7.14)

2026-12-28. QA: in a Trilarian game's turn 41 save the original shows 1171 AU for
Celox V and the port 1172, just after loading. Client only: no turn rule, protocol or save change.

## Plan

1. Work both figures out from the save's own numbers.
2. Follow the original's code for the shown figure (`0x69d930`) and find what gives 1171.
3. Prove it in the running original, then fix the port or say why it can't be settled.
4. KLACKON's turn 200 planets must still match; checks, PR, merge on green.

## Found

The save has Celox V's product 4136, its rate 14155 / 65536 (21.6%), the system rate 3879 / 65536
(5.919%) and collection x 1.03. Own tax 920.13, system tax 252.15: 1172, which is also what the save
says was collected. No rounding on the original's way gives 1171. A system rate of 5.9% does: 251.30.

FINANCE's TAX LEVELS orders both rates in whole thousandths as it opens (`0x421430`), and an order
counts at once in the original. The running original, from this save:

| | Tax Income | INCOME | EXPENSES | ENDING BANK | Planets list |
|---|---|---|---|---|---|
| Just loaded | 1172 | 1469 | 1503 | 2047 | 1172 |
| TAX LEVELS opened | 1171 | 1468 | 1503 | 2046 | 1172 |
| System pressed up five times | 1384 | 1681 | 1503 | 2259 | 1172 |

So the two games agree just after loading; QA must have opened TAX LEVELS first
(its report does not say). The top bar goes from +1 to
+3 as it opens, which is what QA saw in the Trilarian game before
([new game screens](../handoffs/new-game-screens/handoff.md)).

The port was wrong all the same: it gives the order too, but its planet screens took the system rate
from before the turn's orders, so Tax Income, INCOME and ENDING BANK moved only after END TURN. At
System 10% it was 212 AU short here.

## Outcome

`main_screen::revenue` takes the turn's orders and goes by the last `SetSystemTax` among them
(`homeworld::tax_income_at`). It feeds both ECONOMICS panels and the system screen's.
