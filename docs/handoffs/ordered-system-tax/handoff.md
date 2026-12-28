# Handoff: Celox V's Tax Income (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).
Plan, figures and cause: [`docs/plans/ordered-system-tax.md`](../../plans/ordered-system-tax.md).
Client only: no turn rule, order, protocol or save change.

## What this thread did

* Just after loading, both games show 1172. The original's 1171 comes once FINANCE's TAX LEVELS has been
  opened, which orders the system rate as 5.9% for 5.919%. Seen in the running original.
* The port gave that order too, but a planet's Tax Income, INCOME and ENDING BANK did not count an ordered
  system rate until END TURN. They do at once now, on both ECONOMICS panels and the system screen.
* This also settles the +1 to +3 in the top bar of the Trilarian game
  ([new game screens](../new-game-screens/handoff.md), "Left").

## Left

* Nothing known of Tax Income.

## Traps

* A figure QA calls "just loaded" may follow a screen that gave an order as it opened. Before looking for a
  rounding, work out how far each part is from the next whole number: here none was near enough.
