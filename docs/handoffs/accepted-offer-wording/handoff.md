# Handoff: which sentence says that an empire accepted an offer (row 8.6), 2026-12-30

## What this thread did

[Plan and figures](../../plans/accepted-offer-wording.md). Only the client's drawing of a report changed. No turn rule did, so the protocol stays at 132,
old saves are untouched, and 134 and 135 are free as far as this thread goes.

* **The original draws the sentence by chance**, `rand() % 3` for every report with three texts (`0x5cc4c0`), refusals (DIPLO007 to 009) and counter-offers too.
  Its saves show it: 17,096, 17,159 and 17,452 lines with the first, second and third text; accepted offers 112, 111 and 133.
* **The port did not**: it counted the turn plus the report's place in the turn's list. One place on one turn always gave the same sentence whatever the dice,
  which is why QA saw DIPLO006 four times, and two lines in a row never had the same one.
* **Now it is chance in the port too**, for every report with several texts. The draw comes from the seed, the turn, the count of numbers the turn drew and
  the report's place. It takes none of the turn's dice.

## Checked

* A test over 900 seeds: each text comes a third of the time, two neighbours are alike a third of the time, and a list made again reads the same.
* The whole test suite and clippy: results are in the pull request.

## Left

* For QA, no hurry: the same offer from `qaB_mid_t100` with other dice (`save_dice.py`, before the save loads) should now show all three sentences.
* What [the thread before](../auto-run-people/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The same save, dice and orders still give the same sentences in the port, as they give the same turn. In the original they differ from run to run.
* A line's last byte in `SITREPSV` is its drawn text (4, 5, 6; 255 is not drawn yet), so chance in wordings can be counted from saves without playing.
