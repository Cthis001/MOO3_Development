# Handoff: the last turn's battles before the game ends (rows 5.7, 9.20), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/last-turn-battles.md). Client only: no turn rule and no `PROTOCOL` change.

* **On the turn the game ends, the player now goes through its battles first**, as in the original: the space combat, bombardment
  and ground phases, then the film, then the end game screen. The port worked the turn out in the right order, but opened the end
  over the scheduler.
* It holds for **every end**: revolt, bankruptcy, no people left, conquest, resigning, the Senate, the Antaran technologies, the last
  rival gone. The Senate's and the Antaran X film of a turn waits for its battles too.
* **What the player does in those battles counts.** The end is read off the turn as their orders leave it.
* **A network game** had the right order already, and stays in step when a player falls (new test).

## For QA

* `scheduler\kl206.gam`, END TURN: the panel, SPACE COMBAT PHASE, BOMBARDMENT PHASE, the film, "Your empire has fallen: Revolt".
* A turn with a Senate film and a battle of the player's: the film comes after the battle.

## Left

* Seen in the same save beside QA's pictures, not looked into: Enemy Strength at Solocka is 0 where the original shows 1; Tania's
  two rows stand the other way round (known, from the battles thread); three planets are left to bombard where the original has at
  least four, others among them. Chance or a rule: check over many dice first.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `App` cannot be made in a test; what a turn shows when belongs in `Hud` (`end_of_turn`, `turn_ends`), which can.
* A person's orders in a battle play the turn again (`Session::replay_turn`): read nothing off a turn before the phases are over.
