# Handoff: the main game's hot keys, and stars in their owners' colours (row 9.22), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(orders of the turn auto-run starts in) is in
[`docs/handoffs/auto-run-orders/`](docs/handoffs/auto-run-orders/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan, with the table of every key and what was wrong:
[`docs/plans/hot-keys.md`](docs/plans/hot-keys.md). What the original does:
[`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "The main game's hot
keys". Client only: no turn rule, order, protocol or save change.

* Every key of the main game's own table does what the original's does, and only
  on the screens where it does. `Hud::press_key` has them all in one place, where
  tests can press them.
* Escape leaves the picked star's box, the fleet panel and GAME MENU alone and
  asks whether to end the game. Enter now confirms that question; the hot key
  for Enter used to take it first.
* `n` for the nebulae was the port's own and is gone.
* With the borders on, stars are drawn in their main owner's colour.

## Left

* The space combat keys, a task of their own. The original's table is `SCKeyMap`
  (`0x41b2b5` to `0x41b69c`), done by `0x4d9070`: Tab, `f`, `F` the next task
  force; `a`, `A` attack; `m`, `M` move; `p`, `P` patrol; `e`, `E` `0x534940` (not
  read further); `h`, `H` halt; `r`, `R` retreat; `v` and `V`, `x` and `X`, `g` and
  `G`, `t` and `T` turn displays on and off (`0x915d0c`, `0x905d90`, `0x915d08`,
  `+0x28`); Enter sets the camera as it was; digits pick a group, Ctrl and a digit
  makes one; Space presses a button; the held keys are the map's. `s`, `c`, `d`,
  `z`, `j` and the pad's 1 to 6 do nothing. The port has Tab, `m`, `a`, `p`, `h` and
  `r`; its `g` (all retreat), Space (pause) and Home (restart) are its own.
* Shift+F4 saves a picture of the screen in the original; the port does not.
* QA could check in the running original what was only read in its code: Escape
  with GAME MENU down; whether keys act behind a question; the order `f` takes;
  `.` on the star system screen; Ctrl+S and Ctrl+O.
* A held Shift+Enter ends one turn here and turn after turn in the original. Kept
  so on purpose.
* A click on a department's tab while the encyclopedia is open does nothing in
  the port. The keys do switch.
