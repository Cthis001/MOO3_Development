# Handoff: whether computer empires hold fewer planets at turn 100 (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/planets-more-games.md). Protocol 135.

* **The gap is at most 2 planets of 96, not 5 of 103.** 28 new Easy games of the original, never compared before, have 96.4 planets for the eight computers
  together at turn 100; played on in the port from their own turn 1 they have 94.3 (z 1.9, so 28 games do not tell it from chance). At turn 80 they are equal, 77.2 and 76.9.
* **One rule was late.** People of its own that a task force finds on a planet (a splinter colony) make it the empire's colony the same turn in the original,
  because task forces explore before people migrate and before the ownership check. In the port it came a turn later. It does not move the count at turn 100.
  Single turns of 50 games (4,533 turns) now gain 4,829 planets against 4,823.
* `planet_compare` changes the dice in the save before it loads (`common::load_with_dice`), and `MOO3_IDLE=1` plays a person who gives no orders.

## Left

* **The 2 planets.** The older Easy and Hard games lean the same way, so a small rule may still be behind it. It builds up in turns 81 to 100 (22.4 gained against
  24.4), all in planets where an empire's people grow into a colony; played on from the original's own turn 80 the two are equal (100.9 and 100.2, 22 games).
* Planets that change owner without a war or a revolt: about one in ten games in the port, none in these 28 of the original. Not looked into.
* Of 1,786 planets a lone system colony ship drew, 12 fall below half of what the port rates best, as if the best planet were not there. Too few to matter for the count.
* A system colony ship that waits because others' ships are at its star draws again in the port after a load: the order in the save is not read.
* The computers make 0.07% less on single turns of the Hard games (z 5), mostly turns 41 to 80. Not looked into. Nor is `h2_1` turn 120 empire 5.
* What [the thread on refused saves](../refused-older-saves/handoff.md), [the one on computer empires' product](../computer-product/handoff.md) and those before it list under "Left" stands, but for the planets.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Ten games are too few for a figure that was picked because it stood out. Play new ones before looking for a cause.
* A case where every die of the port agrees and the original differs may still be chance: an empire's choices are drawn before most dice matter. Count such cases both ways.
* `MOO3_RE/planets135` has the 28 games (`games/`), tables and scripts: `batch.sh` plays rounds of six, `new.sh` and `on135.sh` play them on, `cmp.py`, `kinds.py`, `flow1.py` and `cases.py` compare, `probes/zz_case.rs` lists picks and saved requests.
