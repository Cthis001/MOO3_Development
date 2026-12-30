# Handoff: five battles of the long game (row 9.99), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/long-game-battles.md). One turn rule: protocol 112.

* **The New Orions' punishment strike bombards the planet of any battle it wins** while they are at war with the empire it is for, on its way
  too, and its ships go home at once when it has reached its planet (`bombardment::Place::strike`,
  `PastRules::strikes_at_target_only`). Two of the five, Barnard on turn 59 and Proxima on turn 46, were this.
* **The other three are chance**, and no battles: Sol and Werawaug on turn 37 and Ladon on turn 95 are random events such as earthquakes.
* No planet had another owner; what differed was whether a planet was struck.

## For QA

Nothing to click. An empire that declares war on the New Orions may now lose people on a planet between Orion and the one they punish.

## Left

* **At Ching on turns 92 and 93 of the long game** empires 6 and 7 fight with even forces away from the planets, and the port has the other
  winner than the original, with 60 of 60 dice; the winner then bombards Ching II. Not looked into: the ships are in the plan above.
* What the notes on [unspent Unrest money](../unspent-unrest-money/handoff.md) and [Ching](../ching-revolts/handoff.md)
  list under "Left" stands, but for the five battles.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A planet marked struck with 4 is not always a battle: earthquakes and other random events mark it too. Look whether an enemy is there first.
* `0x49c460` disbands a task force at once; order 79 (`0x49c1a0`) only marks it for its sector's next turn.
