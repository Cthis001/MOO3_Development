# Plan: the computer's own orders on turn 1 and on the auto-run turn (row 9.100)

With auto-run on, the original's whole computer player gives orders for the person's
empire on turn 1 and on the turn the person is back for; the person's orders go on
top. In the port only their advisers did.

1. Read in the original's code: when the empire's type becomes the computer's, what
   that changes while the game is made, which steps of the AI run on both turns.
2. See it in the original running on cthis's PC: read the orders it logs on turn 1 and
   on the auto-run turn out of its memory, beside a game without auto-run.
3. Failing tests for both turns, then the port does the same. The orders must be in
   before the player sees the turn, so that design and queue numbers hold.
4. Old saves keep their rule: the next `PROTOCOL` and a kept save. No `PastRules` entry
   is needed: a new order (`ShareTurn`) carries the new rule, and the old ones stay.
5. `driver.sh parity`, all tests, the running client; notes, plan row, handoff; merge on
   green (Windows and Linux).

## Outcome

All as planned. What the original does, order by order, and how the port does it is in
[ui-layouts.md](../reverse-engineering/ui-layouts.md), "Auto-run's turns". Besides the
orders, the player's empire now also starts as the computer's (its ship designs, no
starting task forces). The recordings and scripts are in `MOO3_RE/autorun2`.
