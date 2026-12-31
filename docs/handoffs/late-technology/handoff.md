# Handoff: technology levels and the Antaran field (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/late-technology.md). Protocol 136.

* **The original has no Antaran field of study.** Its table lists one, but the code that reads the table skips that row (`0x555690`), so no empire ever has it.
  The port opened it to every empire, new games included, and it took about half of the Energy school's points. Energy came out one to two levels behind, and the Antaran
  field's own levels, which give nothing, made the sum look 3 to 4% ahead.
* **Now nobody researches it** (`ResearchRules::opens`), and the computers' research ministry leaves it out. From turns 100, 150 and 200 to 50 turns on, and from turn 1 to 50 and 100, the levels agree to 0.5%.
* Older saves keep the old rule for the turns they were played by (`PastRules::antaran_field_opens`). A game carried on keeps the levels the field had; nothing reads or shows them.
* `technology_compare` (`crates/moo3-sim/tests/`) prints every field, project and research figure of the original's saves and of the port played on from them.

## Left

* A little of Energy may be left from turn 200 to 250 (-0.33 levels, z -2.7, 12 empires); from the earlier turns nothing is.
* What [the thread on the end screen's History](../end-screen-history/handoff.md), the threads before it and those they name list under "Left" stands, but for the lead on technology.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A sum can hide two faults that cancel. Compare field by field before calling a total alike: whole games looked alike at turn 100 for that reason.
* A row in the original's tables is no proof that the game uses it. Look at what reads the table.
* The kept test games of `past-battles.txt` have no Antaran field, so their hashes do not tell this rule from the one before.
* `MOO3_RE/tech136` has the tables (`on*.tsv` before, `new*.tsv` after), `cmp.py` and the scripts.
