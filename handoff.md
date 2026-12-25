# Handoff: Master's notes and stopping auto-run (rows 9.30 and 9.100), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(gaps from QA copy B's controls pass) is in
[`docs/handoffs/controls-pass-b/`](docs/handoffs/controls-pass-b/handoff.md):
its "Left" still stands, and so do the older handoffs it names. The "Left" of the hot
keys ([`docs/handoffs/hot-keys/`](docs/handoffs/hot-keys/handoff.md)) is carried over
below.

## What this thread did

Plan, with what the original does and where:
[`docs/plans/notes-and-auto-run-stop.md`](docs/plans/notes-and-auto-run-stop.md).
Client only: no turn rule, order, protocol or save change.

* `m` after the SitRep has closed shows the SitRep's note, after a load and at each
  new turn. The port let the map ask a second time.
* The screen behind a Master's note, its bars too, is at half its light.
* Ctrl+2 while auto-run plays stops it at the next turn, which is the player's.
* The first turn after a stop, or after loading a save made during auto-run, lets the
  player command its battles; it was taken for one of the computer's.

## Left

* Stopped with Ctrl+2, the player's task forces keep the duties the computer gave
  them. The original clears them (`0x624460`) but not their routes. `ClearDuty`
  clears the routes too, and `HandOver` can no longer join the turn being played, so
  it takes a new turn rule.
* QA could check in the running original: how dark it is behind a note (half, where
  the question to quit leaves a quarter), and Ctrl+2.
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
