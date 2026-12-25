# Handoff: seconding senate bills (row 8.5), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (SHIP
DESIGN) is in
[`docs/handoffs/ship-design-usable/`](../../handoffs/ship-design-usable/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/8.5-senate-seconding.md`](../../plans/8.5-senate-seconding.md).
Write-up: [`senate.md`](../../reverse-engineering/senate.md).

* The port decides who seconds a bill as the original does. The isolation of the
  Trghugu that passes only in the port (KLACKON turn 200 save) is chance: only
  the Kinokovi want it, and they second it 1 time in 5.
* A bill no one seconded now waits one more turn when an election is counted that
  turn, as in the original. Elections come about every 21 turns.
* `PROTOCOL` is 27. `PastRules::bills_lapse_in_elections` keeps the earlier rule
  for turns of older saves.

## Left

* The election rule is read from the code; no one has watched it in the original.
  All 37 real-save tests pass on the five sets, but none of the four election
  saves on the PC has a bill waiting for a second.
  To see it: a bill proposed on the turn "the senate convenes to elect" is still
  waiting for a second the turn after the vote for president.
* QA's count of how often bills are seconded in both games: expect 1 in 5 for each
  member that wants a proposal, less often when several bills wait at once.
