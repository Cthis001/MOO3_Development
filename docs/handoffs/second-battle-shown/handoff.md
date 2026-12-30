# Handoff: a star's second battle is shown (row 8.1), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/8.1-second-battle-shown.md). Client, and one turn rule: protocol 109.

* **A star's second battle opens** with Watch and Control Combat, alone and in a network game, on any turn. The turn is played again with
  the player's part in it, and the port then took the star's first battle for the one on the screen. That one has nothing to
  show when it was called off, so the battle, the scheduler and the phases after it were gone; on the last turn the end film came at once.
* **An order counts in the battle it was given in.** The port also gave it to the star's other battles, so an order
  in the second could change how the first had come out (`PastRules::orders_in_every_battle`).
* **A battle the two sides' missions call off reads NO COMBAT** in its row, as in the original, not DRAW. That such a battle has no view
  with Watch is right: QA saw the same in the original (Pinell on Blockade Planet).

## For QA

QA's T210 save: cede the first battle at Pinell, then Watch, and in another try Control Combat, for the second (32 against 163): it opens.
On `kl206.gam` Tania against the Trghugu is now its star's first battle, so it no longer shows the fault; it plays to VICTORY!, Pinell on Blockade
Planet reads NO COMBAT, and Solocka on Assault Planet VICTORY at once, 7 / 7 against 1 / 1.

## Left

* What the [last thread](../../handoffs/colony-landing-turn/handoff.md), [bombing at Urna](../../handoffs/system-ships-bombard/handoff.md) and [the scheduler's rows](../../handoffs/scheduler-rows/handoff.md) list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A star is not a battle: tell battles apart by star and both empires (`View::is_battle`, `Meeting`).
* An order (`Command::BattleOrder`) names only its star. Its battle is the one its empire last took part in there (`Command::TakePart`),
  so the two must stay in the order they were given.
