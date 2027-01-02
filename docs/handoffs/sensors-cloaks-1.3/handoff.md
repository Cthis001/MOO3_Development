# Handoff: sensors, ECM and cloaks count in 1.3 (row 10.8), 2027-01-02

## What this thread did

[Plan, with the rules and the figures](../../plans/sensors-cloaks-1.3.md). Network protocol 180.

* In a game of 1.3 sensors and ECCM (`OffTgtRg`), ECM and cloaks (`DefTgtRg`) weigh the chance to see and to hit in a space battle.
  A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::range_parts_idle`.
* By the original's own figures every cloak wins an even fight for certain. So a part counts by the eighth root of its figure, and only the best
  sensor and the best ECM or cloak of a design count. Both are in `Design::range_parts`; `RANGE_PARTS_HALVED` is the one number to turn.
* The Ghost Device now wins 74 to 92 even fights in a hundred against no sensor, and 56 to 65 against a Sensor V.
* cthis picked an eighth on 2027-01-02, over a quarter and the original's figures.
* Computers weigh these parts when they judge a battle (`battle::damage_of`, `battle::hiding`), since row 10.11 made that judgment right.
* Sensors help to hit as well, which goes beyond the original's mistake: without that nothing answers a cloak in a battle nobody watches.

## Left

* The long checks (older saves, the kept 1.3 saves, `driver.sh parity`) have not been run. They come before the merge, after the protocols before this one.
* The balance of space battles is tested once, with rows 10.6, 10.11 and 10.35.
* Computers fit these parts as before. The distance their ships keep, whom a hiding task force hides from and whether a task force counts as unarmed
  still go by guns alone, without these parts.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## What QA can check

* In a new game of 1.3, play a battle with ECM or a cloak on one side: its ships stay unseen for longer, and shots from afar miss them more often.
* A ship with two ECM is no better off than with the better one alone.
* In a game of the original's nothing changes.

## Traps

* `part_by_part` in `crates/moo3-sim/tests/recharge_battles.rs` compares parts in even fights. Fights of the long game say little of cloaks: 12 of 514 had one.
* A gun at short range gains nothing more once every shot in reach hits at its best, so a stronger sensor then looks like no gain.
* Missile ships and carriers hardly ask for these parts unless someone watches.
