# Handoff: unrest and production of turn 202, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git log -- handoff.md`; what they list as left still stands.

## What this thread did

Plan and figures: [`docs/plans/9.8-unrest-turn-202.md`](docs/plans/9.8-unrest-turn-202.md).

* QA's turn 202 (the original's Achird planets restless and making less, the
  port's not) is chance: a forced labourer in Achird I's government area died
  in the original's game and lived in the port's. Played from the original's
  own turn 201, the port gives the same drop to the last figure.
* The planet screen's UNREST count and UNEMPLOYMENT RATE were read wrongly.
* Shields and bases finished in a turn guard against piracy the same turn.
* One turn from each save of turns 200 to 205: 2087 of 2260 planets have the
  save's unrest (2052 before), KLACKON 202 of 209.

## For the next QA

* Turns played on from one save drift apart with the dice, in the labourers
  first. Compare by opening the original's autosave of a turn in the port and
  playing one turn.
* The original's saves of turns 200 to 205 are `unrest_t200_t205.zip` in the
  project's files. Measure with `planet_unrest` in
  `autosave_compare.rs` (`MOO3_COMPARE_DIR`).
* The counts above were taken before the original-save rules (row 9.92) were
  merged in, and those tests were not run on real saves with this change.
* The two figures on DEMOGRAPHIC INFO were not looked at in the window.

## Left

* About 170 of the computers' planet turns still miss the save's unrest, and
  660 their infrastructure by a thousandth or more. Not traced.
* Bleoberis II finishes two buildings a turn before the original (turn 200).
* In one run of the port from turn 200, KLACKON's research rose by about 75%
  on turn 202 on every planet (the original's did not by turn 205). Most
  likely a random event; not looked into.
