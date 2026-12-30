# Handoff: the Combat Scheduler's rows against the original's (row 8.1), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and outcome](../../plans/8.1-scheduler-rows.md). On QA's `kl206.gam` (KLACKON T206) all ten rows of SPACE COMBAT PHASE (who
fights, their order, both strengths, both missions, the planet to assault) and all five of BOMBARDMENT PHASE, with their
building counts, are now the original's.

* **A planet's orbital ships** count for its defences, not for the fleet.
* **A battle needs a fleet** on one side, which is then listed first: no row for Tarsin.
* **Ships away on an Antaran expedition** do not fight at the star they left.
* **Buildings and areas destroyed the turn before** are gone when a save of the original's is loaded.
* **An empire never met** is attacked by a draw with squared weights (9 against 4 for KLACKON).

Protocol 107, `rules-107.moo3save`; earlier games keep the old rules (`PastRules::older_scheduler_rows`,
`loads_destroyed_buildings`).

## For QA

`scheduler\kl206.gam`, END TURN: the ten rows in the plan's table, then the five planets to bombard (Solocka II, Voross III,
Achird VI, Tegmine IV, Enzu II).

QA's comparison of `582bcf55` (`main73_checks`) is covered: Tania's battle with Trghugu now comes before the one with Choralax, and
the bombardment rows are those of its picture of the original (its third row reads Achird VI, 17 buildings, not Achird II).

## Left

* The rules were set against one save. Another late save with many battles would be a good second check.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A probe that loads a save of the original's must call `state.fleets.relist()` as the client does (bug 104). Without it
  computer fleets stay home and the rows are wrong: Pinell had 60 enemy ships instead of 6.
* The original's draws with the lists of `0x4201c0` mode 2 square the weights. "Plain list" in older notes may be wrong too.
