# Handoff: the SitRep after giving a planet away (rows 8.8, 9.65), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 16d8caf:handoff.md` (Planets Economic details and the Space tab) and
the ones it names; their "Not done", "Next" and "Left" still stand.

## What this thread did

Plan and outcome:
[`docs/plans/gifted-planet-sitrep.md`](docs/plans/gifted-planet-sitrep.md);
write-ups in `breakaway.md` ("The forces there"), `sitreps.md` and
`diplomacy.md` ("Handing one over").

* A planet that leaves its owner, whatever the way, breaks up every ground
  force on it but the heir's or conqueror's (`0x6a2c40`). The units go back to
  their pools to wait, and their empires are told. Before, a giver's forces
  stayed on the taker's planet.
* The SitRep no longer says "X has been lost", "X is now ours" or "<task
  force> arrived at X", which the original never does.
* On the KLACKON save the three disband lines for Voross IV match the
  original's, in order and in units.

## Left

* Giving a planet or a technology should also warm the taker's view of the
  giver for good (`BaseCore`, `0x5b5200`, `0x5b5320`). The notes used to call
  that a bug of the original that does nothing; it was misread. The port does
  not do it. Traced but for what a planet's `+0x60` object counts and what
  else writes the side's `+8` and `+0xa`.
* Two install tests fail, on main before this change too: `real_empires_meet`
  (the install's emphasis table reads as zeros), and
  `saved_events_rates_and_labourers_carry_on` on the turn 196 to 198
  autosaves (its count of matching minerals is under 95%).

## For the next QA

* Give a planet with ground forces away again and compare the SitRep of the
  turn it changes hands, then the forces on it and the reserve.
* Land on a planet where a third empire has forces and take it: theirs should
  leave.
