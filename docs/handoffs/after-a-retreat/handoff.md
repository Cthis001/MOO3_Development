# Handoff: what follows a retreat from an assault (parts of rows 8.1 and 8.2), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/8.1-after-a-retreat.md). Network protocol 86, for QA's landing save of turn 202 (Pinell IV, 57 ships).

* **Fighters stay when their carrier gets away.** They fight on and can still win the battle, so GENERAL RETREAT there is
  VICTORY 0 / 57 as in the original, not DEFEAT.
* **Ships that got away still bombard and land** after a battle their side won, so the troops take the planet and the
  bombardment page lists all 57 ships.
* Turns played before keep the old way (`PastRules::retreats_take_all`).

## Left

* The rule is read from the original's code and QA's saves; a battle in the running original was not recorded for it.
* QA has not yet played the save again in a build with this.
* From the thread before: our fleet at Tania lasts 3 to 6 seconds longer than recorded from three sides
  ([its handoff](../../handoffs/tania-battle-length/handoff.md)).

## Traps

* With only some ships told to go, a battle with nobody in reach stands still until its time runs out, in the original too.
* `MOO3_RE/retreat85/zz_pinell.rs` plays the save with a retreat at a chosen time and many dice: put it into
  `crates/moo3-sim/tests/`, and take it out before committing.
* A task force's fighters are task forces of their own in the original (kind 3). Rules that name "task forces" often mean kind 1 only.
