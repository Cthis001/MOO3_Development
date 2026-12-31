# Handoff: numbers the original misreads in its tables (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/misread-tables.md). Protocol 132. The original takes every digit of a cell it reads as a whole number and passes over anything
else, so a fraction or an odd mark gives another number. Every such cell is found now, and the port uses what the original uses
([bugs 226 to 229](../../original-bugs.md)):

* **A despot is liked, not disliked, by five governments** (+2 to +5), when the despot is the earlier empire in the list. The port had 0.
* **New people settle regions of fertility 2 to 5, 7 or 8 before all others**, as those multipliers count a hundred times too much. The port cut them to 1 to 3.
* **Computer empires' mobilization centers** go by 10% more a jump and at most 10%, not the file's 5% and 40%: the game looks for these in the wrong place.
* The leaders' table with `(-2:2)` is read by nothing. The spies' table was done in PR 840.

## Checked

* The running original's memory for all three, and its saves for the first two: the figures are in the plan.
* A unit test for each table, and one on the real files. Whole test suite, parity, `planet_screen` tests and two old saves (PSILON turn 52, `dea_t201`): results are in the pull request.
* New lines in `past-battles.txt` and `past-ruins.txt`, and `rules-132.moo3save`.

## Left

* Mobilization centers were not counted in the original's saves; only the figures were read from its memory.
* What [the thread before](../spy-fates/handoff.md) and those before it list under "Left" stands, but for its lead on other tables, which this thread took.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A cell the original does not find gets a default from its code, and it finds a table only by the name spelled exactly as the file has it. So the file alone does not say what a rule uses.
* `MOO3_RE/misread133/hook2.py` starts a copy of the original and records every number read and every cell looked up, found or not; `mis.py` and `fails.py` list the misread and missing ones,
  `mem.py` reads the tables from its memory. They need a copy of the install in `orig/`.
* `MOO3_RE/misread133/tools/` has the two probes against saves. `spill_compare.rs` needs the logging `migration_logged.rs` next to it: the weights of a spill say far more than playing
  the turn with many dice, which showed no difference.
* The older reading is `PastRules::tables_by_file`, true for every build before 132. `RaceRules::read_tables` swaps the tables, so the rules themselves do not ask.
