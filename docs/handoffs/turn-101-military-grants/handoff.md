# Handoff: who the military grants help on turn 101 (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/turn-101-military-grants.md). No rule changed and protocol 113 was not used.

* On turn 101 of QA's `qaB_mid_t100.gam` game the grants finish a space base at Urna III in the port and a building at Urna V in the original.
  That is chance. The original, played 13 times from that turn, finishes the base in 7 and the building at Urna V in 2; the port in 30 and 12 of 60.
* The original's code for sharing out the grants was read again beside the port: the same step by step.

## For QA

Nothing to test. Which planet the military grants help can differ on any turn.

## Left

* What the [last thread](../../handoffs/long-game-battles/handoff.md) lists under "Left" stands, but for the military grants, which are settled.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **Change the dice before a save is loaded, not after.** The viceroys queue by dice while it loads, so a new `seed` on the loaded state
  gives the same queues every time and chance looks like a rule.
