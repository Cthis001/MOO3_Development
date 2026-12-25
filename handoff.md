# Handoff: build queues that differ after loading (row 9.24), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show ed1af93:handoff.md` (small screen gaps, #562) and the ones it
names; their "Left" and "For the next QA" still stand.

## What this thread did

No code changed. Plan, measurements and outcome:
[`docs/plans/voross-build-queue.md`](docs/plans/voross-build-queue.md).

* Voross V's queue is empty in the KLACKON turn-200 save. Both games' planet
  AI fills free places by dice as the turn opens, so the two show different
  entries. No entry of a save is lost.
* Over 82 pairs of the original's saves the port adds as many orders, of the
  same kinds, as the original.

## Left

* Computers on turns 196 to 199 gain more ground units in the original (123
  against 78), 16 of the difference at Kinokovi on turn 196. Not looked into.
* No pair of saves from turn 201 or later was measured.

## For the next QA

* A planet with fewer than three military entries in the save may show other
  ones in the port right after loading, and with them other production points
  and another total in the top bar. Do not report it.
* Do report an entry that is in the save and missing in the port. QA compared
  all 43 own planets and found none.
* On this save the planets with room are Voross V, Solocka I and III, Tania I
  to III, Achird II, Tarsin II to IV, Que II and III, Jobe I, Tegmine I to IV,
  Bleoberis II, Enzu I and V.
