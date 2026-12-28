# Handoff: a fleet without orders at Pinell (part of row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan and findings](../../plans/held-fleet-at-pinell.md). Notes only: no code, rule, protocol or save change.

* **QA saw our ships stand idle under Control Combat without orders** (build 1be81305). They fight as in the original:
  they hold their place, fire at what comes near, and their fighters go on to the planet. The original does not send them
  at the enemy either.
* **The times are chance.** 96 battles over two builds are all won, decided after 31 to 56 seconds; the original's 41 fits
  a start from a side. The port plays a save's battle the same way every time, and by 1be81305's rules QA's save gives the
  slowest of 48 dice: VICTORY! comes at about 61 seconds, after QA's film ended.

## Left

* On a computer that needs more than a quarter of a second for a picture a battle would run in slow motion:
  `App::play_battle` counts at most 0.25 seconds a picture (read in the code, not tried). The original's battle clock takes
  all the time gone by (`0x76c140`, called from `0x461d70`). QA's computer is fast enough, so this is not what QA saw.

## Traps

* Read a battle's times off its countdown, not the film's clock: after COMMIT the picture stands at 10:00 while the turn is
  played again, 1 second here and about 4 on QA's computer.
* One save gives one battle per build. To compare with the original use many dice: `MOO3_RE/sw83/first90.py` sums up first
  shots and ends from the probe's output, and `MOO3_RE/battlectl/live/film90.py` films a battle beside its countdown.
