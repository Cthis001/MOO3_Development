# Handoff: computers weigh a space battle rightly in 1.3 (row 10.11), 2027-01-01

## What this thread did

[Plan, with the rules and the figures](../../plans/weigh-battles-1.3.md). Network protocol 174.

* In a game of 1.3 computers count missile racks and fighter bays when they estimate what a fleet can do, see that a task force has no
  guns left, ask every ally's relations before a retreat, and scale strengths for a mission by technology ahead of the enemy's.
  `GameState::weighs_battles` says which way a game weighs.
* The film of a battle shows the same figure by the same function, `battle::damage_of`.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::battles_weighed_wrongly`.
* Measured on the long game's battles (24 dice) and 96 whole games each way. Fleets with missiles or fighters stay where they ran
  before; attackers lose about 2 ships in 100 more, defenders about 4. Over whole games no figure can be told from chance. Nothing was changed for balance.

## Leads, not fixed

* **Sensors, ECM and cloaks** do not count in computers' estimates, nor in the distance they keep. Found by row 10.8's thread. The
  place for it is marked in `battle::damage_of`.
* The same question about a fleet's damage is asked in four more places, by guns only as before: whom a hiding task force hides from, how far
  apart a battle starts, the distance a task force keeps, and that one without guns hides.
* A person's task force that only holds keeps its opening figure in the battle's box, as in the original.
* Bug 32 (every ally's relations) is shown by its test alone. It changed none of the measured battles.

## For rows 10.8 and 10.35

* `MOO3_RULE=weigh` in `crates/moo3-sim/tests/recharge_battles.rs` measures this rule, single battles and whole games.
* `without_guns_v13` in `crates/moo3-net/tests/saves.rs` is a 1.3 game in which the two ways of weighing end differently.

## Checks

CHECKS
