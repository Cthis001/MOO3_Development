# Handoff: late turns and memory in big games (rows 7.3, 9.70), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/late-turns-and-memory.md). No turn rule, order, protocol or save change: 351 turns
of the long test's game (galaxy G, 17 computer empires) have the same hash and count of random numbers as main's
on every turn, and the same stored states.

* Turns 326 to 350 take 6.4 s of processor time instead of 15.1 s, and the whole game about half.
* The most memory asked for by turn 351 is 807 MB instead of 1428 MB. The computer players no longer each work on
  a full copy of the game, and ship designs are smaller.

## Left

* No single large cause is left. Area sites, battles, moving people and the planets' ledgers are each 5 to 13
  percent of a late turn.
* Lost ships stay in the list of ships for good (half of 128,000 by turn 350). Dropping them would change
  saves and the state hash, so it needs a protocol change.

## Traps

* The systems, ships and task forces are `Shared`: changing one through `&mut` copies the whole list when a copy
  of the game shares it. Look first, and take `&mut` only when something is to change.
* Memory has to be judged on a game played from turn 0; loading a late state asks for more than playing to it.
* `MOO3_RE/lateturns` has the program that plays the game and samples where time goes, main's run to compare
  with, and `top.py` and `lines.py` to read the samples.
