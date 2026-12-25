# Plan: no ships lost on the turn auto-run is stopped

The first turn a player ended after Ctrl+2 could scrap their task forces ("maintenance
not paid") with money in the treasury: 3 of 5 in the save it was found in.

1. Play that save's turn on cthis's PC and print what is paid and owed.
2. Read in the original who sets the maintenance budget on that turn, after a load of
   a save made during auto-run, and for a network player who is back.
3. A failing test: an empire the computer had is a person's by `SetController`.
4. Fix it for all three at the one place they share. The player sees the result
   before ending the turn, and numbers in their orders mean what they saw.
5. The next `PROTOCOL`, a `PastRules` entry and a kept save.
6. Play the save again, then merge on green (Windows and Linux).

## Cause

A person's advisers set the budget as the turn opens, a computer's when the turn's
orders are collected. A turn that opened as the computer's and is a person's by
`SetController` had neither. The budget of the turn before stood: 12 AU paid of 15
owed, so the military scrapped forces. The spies' budget, the budget's amounts, the
build queues and the viceroys went without that turn too.

## In the original (read from the code)

* **Ctrl+2, or the auto-run turn:** the opening (`0x4d0140`, `0x4ac4b0`, `0x654780`)
  makes the computer's orders while the type is still 3, item 9 among them
  (`0x61e6d0`, `0x61e5a0`). Order 100 comes after (`0x4d0708`), both stay in the log,
  and the orders are carried out before the cut is worked out (`0x6777c0`).
* **A save made during auto-run:** `0x449690` clears the auto-run and `0x4ac6c0` makes
  the type a person's before the playing state opens the turn, so the person's own
  advisers set it.
* **A network player who is back:** only through a loaded game in the lobby, with the
  type set before the opening (`0x4a8ddb`, `0x4aa7db`), so again their advisers.
  Coming back to a running game is the port's own.

So the budget is always set. On the first of these the port runs the person's
advisers, not the whole computer player, as on the auto-run turn itself
([`auto-run-orders.md`](auto-run-orders.md)).

## In the port

* `SetController` to a person opens the turn for that empire if it has not been
  opened (`GameState::open_turn_for`), before any orders are collected.
* `Session::view` shows the turn so opened (`GameState::opened_for`), as the original's
  screens do, and the player's orders are counted from it.
