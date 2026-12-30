# Handoff: a trade partner's planet and a ceded battle (rows 7.4 and 8.1), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/treaty-partners-ceded-battles.md). Protocol 125 (124 is kept for other work). QA's bombarded trade partner was a fault of ours.

* A non-aggression pact, an alliance or enforced peace means no battle at all, in both games. A trade agreement alone does not stop the two from
  meeting, but in the original it makes the person's border policy a quiet front, on which the computer picks no assault.
* The original sets a person's border policy by the stance as each turn opens: defensive with a stranger, quiet with a partner, total war in a war. Ours
  left it at defensive for good. It does so now (`stance_policies` in `crates/moo3-sim/src/ai.rs`).
* So a person's fleets left to the computer are also bolder in a war than they were: total war lets them assault an enemy's planet
  in a system where the person has none, which a defensive front did not.
* The policy a person picks under Rules of Engagement stands until the stance changes next, as in the original.

## Checked

* New test `a_ceded_battle_spares_a_trade_partners_planet` (`crates/moo3-sim/tests/systems.rs`), by today's rules and by the old one.
* QA's game, turn 93, played on: from the second turn after loading the battle at Phoelix is called off and nothing is bombarded.
* `driver.sh parity`: no figure under its floor.
* 137 older saves on this PC load, PSILON 52, dea_t201 and turns 87 to 89 of the revolt game among them; none refused.

## Left

* Nothing of this question. What [the thread before](../planets-from-turn-100/handoff.md) lists under "Left" stands; its order is the one to
  go by.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A new game takes these opening orders too, so its start changed. `a_game_carried_on_by_a_newer_build_loads` lists an old build's rules by hand:
  a rule that changes the start needs its flag there as well.
* A trade agreement makes the stance `Treaty` with no treaty in force. Ask `Diplomacy::hostile` who fights and the stance what the front is; they are two
  different questions.
* In a save of the original's the policy is a turn behind the stance: it is written before the turn's orders.
* A game under auto-run draws its policies like a computer's, so its saves say nothing about a person's.
* A save made by an older build keeps the old policy for the first turn after loading, then follows the stance.
* Probes and QA's gift saves of the original are in `MOO3_RE/treaty125`.
