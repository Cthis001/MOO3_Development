# Handoff: GENERAL RETREAT at Tania (part of row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and findings](../../plans/8.1-general-retreat-at-tania.md). Notes only: no rule, protocol or save changed.

* **QA saw a ship left at Tania after GENERAL RETREAT that flew home in the original.** There is no such ship in either game.
  All ten of our ships there are system ships, which cannot retreat, so the button does nothing there; all ten are lost. The 1 left of
  11 in the scheduler is the planet.
* **The "15 Col Det" is a new colony ship**, formed that turn. Both games have two after the turn: one settles at
  Tania, one is bound for Persea. FLEETS shows both in the port too, the second as `Tania -> Persea (7)`, just below the first page of the list.
* Read again in the code: a task force that does retreat goes back to the star it last left, as in the port.

## Left

* **A watched battle at Tania may be over too soon.** With the enemy starting at +x, where QA's film seems to have it, the port decides
  after 34 to 39 seconds (10 of 10 dice); QA's one film of the original at about 60. From the corners beside it the port
  needs 51 to 64, and a film does not say for sure where the enemy started. Next: record several watched battles of the running
  original with their starting places, and set them beside the port's by side.
* **While watched, our fleet stops for one to three seconds** on its way in 59 of 96 dice, and never in 40 battles nobody
  watched. The original's film shows no stop. Not traced; look at this first.
* A retreat ordered by a person flies away from the enemy in the port and straight ahead in the original. That was chosen in PR 330.

## Traps

* The scheduler's strength counts a planet as 1. Do not read what is left as a ship.
* Compare task forces after a turn by their orders in the save, not by the first line with the same name.
* `MOO3_RE/retreat81`: `zz_retreat.rs` (put it in `crates/moo3-sim/tests`) plays the save with orders and prints both games' task
  forces and the fleet's steps; `watched96.txt` has the 96 dice.
