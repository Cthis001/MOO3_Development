# Plan of execution: Voross V's build queue after loading (row 9.24)

Source: QA on 40ec0b2, KLACKON turn-200 save, report section 133. The
original shows SysBcrLR412, Magazine, Marine and 941 production points; the
port shows Magazine, Marine, Marine and 240.

1. **What the save holds.** Read Voross V's military queue straight from the
   save, before any rule runs.
2. **Where the port parts from it.** The queue after the import
   (`original.rs`), then after the person's advisers and viceroys run as the
   turn opens (`GameState::open_turn_forming`).
3. **The original's rule** for the step that differs, from the exe.
4. **Fix** that step, with a test that needs no install and one on the save.
5. **Check.** Voross V and every other own planet's queue against the
   original's picture, the top bar's production, the save tests on the PC,
   fmt, clippy, all tests.
6. PR, merge once Windows and Linux pass, handoff.

## Outcome (2026-12-24): no gap, other dice

* **Nothing is lost in loading.** Voross V's three queues are empty in the
  save. All three entries, in either game, are orders the military's build step
  (`0x6297a0`) gives as turn 200 opens. The same goes for Tarsin II, whose
  save holds two entries.
* **The original does not agree with itself either.** 14 of its turn-201
  autosaves, all played from this save, show two fillings: 11 runs have
  SysBcrLR412, Magazine, Marine at Voross V, 3 have SysBcrLR412, Marine,
  Mobile. The first ship is the same in all of them, so they probably share
  their first rolls and count as about one sample.
* **How often places are filled agrees.** The port gave 12 orders on this save
  in the middle of 2,000 seeds, against 17 and 15 in the original's two
  fillings, which only 1.2% of seeds reach (15 or more). So the rule was
  measured on 82 pairs of saves a turn apart (KLACKON 196 to 200, the long
  game 30 to 100, early turns, LAN):

  | Orders added | Original | Port |
  |---|---|---|
  | KLACKON, turns 196 to 199 | 39 | 39.6 |
  | Its computer empires | 489 | 515.7 |
  | Long game, the person | 153 | 135.9 |
  | Long game, computers | 2,607 | 2,492.0 |

  Ground units are 18% against 20%, 10% against 9%, 35% against 34% and 20%
  against 21% of them.
* **The exe was read again** beside the port: the counts and who asks for
  them, the ground and warship weights, the fronts, the urgency table, the
  draw, the placing loop and the local defence. Nothing differs.

The 701 production points go with the queue: military points are limited by
what the queue still needs, so a queue of cheap units shows fewer. That is
also most of the top bar's 19.6k against 18.8k, by QA's figures.

Showing the very same entries would take the original's own random table and
the same number of rolls in every step before. The port has its own generator.

**Not explained, small:** in the long game the computers' queues gain 10% more
star ships and 21% more system ships than the port's, while the ships owned
and queued together agree. On turns 196 to 199 the computers gain 123 ground
units against 78, 16 of the difference at one empire (Kinokovi, turn 196).
No pair of turn 201 or later was measured.
