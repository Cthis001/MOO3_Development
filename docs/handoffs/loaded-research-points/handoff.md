# Handoff: the home planet's research points as a save opens (row 7.14), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and figures](../../plans/loaded-research-points.md). No code changed.

* **61 against 69 research points at turn 52 is chance.** The viceroy queues improvements by dice as the loaded turn opens, and
  the research share follows from the queue. With 56 of 300 dice the port gives the original's 61 and its expenses, 1068;
  with other dice the original itself gives the port's 69 and 1084.
* Turn 59 agrees in both games: 111 points and 438 AU.

## Left

* Turn 58 (61 against 76) was not checked, for want of its save. With it, `MOO3_RE/research89` answers in a few minutes.
* The ordered list of what comes next is still section 5 of [the plan](../../project-plan.md).

## Traps

* For QA: compare a loaded save's Research Points and expenses only where both games queued the same item. PLANETARY
  INFRASTRUCTURE shows it. Test Tubes do not depend on the dice and can always be compared.
* `many.py SAVE SEEDS` in `MOO3_RE/research89` loads a save in a copy of the original with other dice and pictures the home
  planet, some 35 seconds each. The copy (`orig/`) was deleted: copy the install again, with `showCinematics=0`.
