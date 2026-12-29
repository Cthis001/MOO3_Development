# Handoff: the Battle Intensity buttons of a ground battle (row 8.2), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/8.2-battle-intensity-buttons.md). Client only: no turn rule and no `PROTOCOL` change.

* **High and Low answer a click** on GROUND COMBAT: PHASE 2, at once and with every battle plan, for attacker and defender, as in
  the original. The port never passed a click on to them; "High works after another plan" was the plan lighting High itself.
* A picked plan that fixes its intensity still sets the light back, and the choice still changes nothing in the battle
  (original bug 67).
* **After READY** the intensity, weapons and collateral damage go on answering, and change nothing, as in the original.

## Checked in both games

In the original's window (KLACKON turn 202, Pinell IV) as attacker, and as defender with the player's number changed in a private
copy's memory. In the port by a test that clicks through the real layout with every plan of both sides.

## For QA

`qaB_landing_orig_t202.gam`, or the save and clicks of `VERIFICATION_B-20261229T221431Z.md`: High lights at the first click, and Low after it.

## Left

* After READY the original also still opens the battle plan list, which changes nothing; the port does not. Not worth a thread.
* **Unit numbers** on the ground screen: "434 Mobile" in the original, "1 Mobile" in the port. The original's is the empire's own
  count of units built (`0x59e5c0`), which the port does not keep; it would need a new figure in the state and in loaded saves.
* **The battle plan the screen opens on** (QA: Limited Resistance against Single Line) is no fault. Both games draw it evenly from 15
  plans; the original draws from its own table of seeds, so one save always gives the same plan there and another one here
  ([how](../../plans/scheduler-goes-on.md)). It has no say in which intensity can be clicked.
* Not looked into, from QA's `VERIFICATION_B-20261229T222940Z.md`: Lesath IV's production and spending differ on a just loaded
  turn 5 save (141 against 127 Production Points).
* What the [last thread](../../handoffs/planet-value-ring/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The intensity's group has no name in the layout, and its buttons share `RBtnR001` and `RBtnR002` with the weapons and the
  collateral damage: tell them apart by `ground_window::group_at`.
