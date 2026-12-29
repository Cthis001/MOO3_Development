# Handoff: planets bombed empty (row 9.99), 2026-12-29

Moved here from the root when the next thread replaced it.

## What this thread did

[Plan and figures](../../plans/empty-planets.md).

* **Achird I is lost in the original too.** In QA's `qaB70_empty_planet_t221.gam` it is not empty: 0.16 people are left,
  shown as 0. Played on in the original it was gone on the very next turn in 19 games of 19; in the port in 82% of 60. The
  rule already matched, and QA's report could not be reproduced.
* **A planet nobody owns stays struck** (original bug 219, kept). Migrants never choose it from another planet again. The port
  let the count run down after five turns.
* **Forces that got away from a battle no longer keep colony ships from landing** there that turn. One turn from each of the
  original's saves, the port now settles 58 of the 99 bombed planets the original settles; it was 9.
* Protocol 98, `rules-98.moo3save`; earlier games keep the old rules (`PastRules::nobodys_planets_calm`,
  `retreated_keep_away`).

## For QA

* **Achird I from that save:** expect it gone at turn 222 in both games. If the original keeps it again, send its save of
  turn 222 and every click after LOAD, battles included.
* **A planet bombed empty:** nobody's, and migrants do not come back. A colony ship settles it, also on the turn an enemy
  fleet there retreats.
* A save from before this build still loads.

## Left

* **The order in which computers bomb a system's planets.** At Achird the original's go I, IV, III, then II and VI, nearly the
  same in every game; the port's I, VI, III, II, IV. Not looked into: how a computer picks its target.
* 41 of the 99 colony landings above that the port does not make. Not traced.

## Traps

* "0 / 64" people on screen can hide a fraction (0.16 here). Read the save.
* Planets nobody owns have no turn of their own: whatever an empire's turn counts down stands still there.
* `MOO3_RE/empty98`: `zz_achird.rs` (the probe), `res/` (the original's turns 222 to 228 from that save), `batch2.sh`
  (plays four copies at once; start them all before any loads).
