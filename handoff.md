# Handoff: GROUND FORCES' recruits, type menu and list order (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 337b034f:handoff.md` (the game's buttons over GROUND FORCES) and the
ones it names; their "Left" and "For the next QA" still stand.

## What this thread did

Plan and outcome: [`docs/plans/ground-recruits.md`](docs/plans/ground-recruits.md).

* New ground units trained twice on the turn they were made, so none was ever a
  recruit. They train once now, with the pool (QA 113).
* The reserves' type menu has no Militia, and each line picks its own type
  (113b).
* The force lists its units in the order they joined it; a unit taken out goes
  to the end of the reserves until AUTO-BUILD or CLEAR (113c).
* TURN with the screen open ends the turn (112, fixed by PR 556): seen again.
* The original-save tests now check every unit made between two saves.

## Left

* The species menu lists the whole pool's species; the original's lists only
  those of the reserves left as the screen opens.
* By the program, the original's force list does not follow AUTO-BUILD while
  the Delay Box is shown. Not ported, and not tried in the running original.

## For the next QA

* On the KLACKON turn-200 save, end turns and open GROUND FORCES: a Recruit
  heading shows on turns whose SitRep tells of new ground units, and is gone
  the turn after if no more were made.
* In the original, take a unit out of the force by hand: the program says it
  goes last in its quality, not back to its old place.
* In the original, show the Delay Box and press AUTO-BUILD: does the force's
  list stay as it was?
