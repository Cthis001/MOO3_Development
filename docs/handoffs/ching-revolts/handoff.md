# Handoff: revolts at Ching (row 9.99), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/ching-revolts.md). One turn rule: protocol 111 (110 was kept free for other work).

* **Warships away on an Antaran expedition guard nothing.** The original keeps them on their empire's own list, off the map. The port went on
  counting them against piracy at the star they had left, so unrest there was too low, turn after turn, and fewer planets revolted
  (`piracy::ships`, `PastRules::expeditions_guard`).
* Not chance: no dice go into the unrest score, and the original's saves keep the security figure itself.

## For QA

Nothing to click. In a long game with an expedition out, the star it left may now show Piracy among a planet's unrest causes.

## Left

* The five battles that come out otherwise in the long game's saves (Sol and Werawaug on turn 37, Proxima 46, Barnard 59, Ladon 95), and one the port adds at Ching II
  on turns 92 and 93. They have nothing to do with this rule; not looked into.
* What the [last thread](../two-player-messages/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* An expedition's ships keep the star they left (`Ship::star`) and their task force has no `travel`. Whoever asks which ships are at a star must
  leave out `TaskForce::expedition` too (`Fleets::away`).
* The state a region ends the turn in is a throw of dice, so compare the unrest score, which has none, before counting revolts.
