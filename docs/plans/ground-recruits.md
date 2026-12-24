# Plan: GROUND FORCES' recruits, type menu and list order (row 7.14)

QA items 113, 113b and 113c on the GROUND FORCES (ASSEMBLY) screen, and a
second look at 112:

* 113: the reserves never show recruits made since the save was loaded.
* 113b: the reserves' type menu lists Militia; the original's goes from
  Battleoids to Psy-Ops.
* 113c: AUTO-BUILD lists a Command Center before the Infantry; the original
  lists Infantry, Infantry, Command Center.
* 112: TURN with the screen open (fixed by PR 556).

## Causes in the port

* 113: a new unit trained as it joined the pool, and again with the pool later
  in the same step. 5 and 5 points make a regular at once.
* 113b: the menu listed every unit type.
* 113c: the screen sorted each list by the units' places in the pool.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Read the original: the lists, AUTO-BUILD, ADD, REMOVE, CLEAR, the type menu, who trains the pool | each rule has its address |
| B | Tests that fail first, without the install; one more over the saves | they fail for the reasons above |
| C | Fix; the original-save tests before and after | none gets worse |
| D | Play turns 200 to 208 from a copy of the KLACKON save, with pictures; TURN again | recruits show on turns with new units |
| E | fmt, clippy, tests, docs, handoff | clean |

## What the program shows

All of it is read from the program (details in `ui-layouts.md`, "The lists'
order", and `ground-combat.md`, "Learning"):

* Pool units are trained by one call a turn (`0x6738fb`).
* The force lists its units in the order they joined it. This is what QA saw.
* The reserves are in the pool's order only until a unit is taken out of the
  force: REMOVE puts it last (`0x5910e0`). AUTO-BUILD and CLEAR read the pool
  again.
* The militia's line is left out of the menu, each other line keeps its own
  type, and All Reserves and the Delay Box leave militia out as well.

Seen in the running original, by QA: the menu without Militia, and the order
after AUTO-BUILD. The order after REMOVE was not tried there.

## Outcome (2026-12-24)

Done. Three new tests, which need no install, failed before the change and
pass after it: `a_new_unit_trains_once_the_turn_it_is_made`,
`the_reserves_menu_has_no_militia`, `the_lists_keep_the_order_units_moved_in`.
`saved_events_rates_and_labourers_carry_on` now also asks that each unit made
in the turn between two saves has 5 points and is a recruit, in the save and in
the port: it failed on all three sets it was tried on before the change.

* Original-save tests: 35 of 35 before and after on each of five sets (early,
  the install's, the long game, turns 196 to 198, turn 200), with 372 new units
  checked after. In the autosave comparison the one-turn figures are the same;
  only the ten-turn plays with dice moved a little.
* No golden hash changed.
* Recruits free in the KLACKON reserves (with the old build, none on any turn
  after 200):

| Turn | 200 | 201 | 202 | 203 | 204 | 205 | 206 | 207 | 208 |
|---|---|---|---|---|---|---|---|---|---|
| In the client's pictures | 3 | 6 | 0 | 1 | 2 | 1 | 4 | 6 | 2 |
| Played with no client | 3 | 6 | 0 | 2 | 1 | 1 | 6 | 4 | 2 |

The two rows are two different plays, which part after turn 202, probably
because the client cedes each battle in the scheduler.

* TURN with the screen open ends the turn; no code was needed.

## Left

Read in the program, not ported and not tried in the running original:

* The species menu lists the species of the reserves left as the screen opens;
  the port's lists those of the whole pool.
* While the Delay Box is shown, the force's list should not follow AUTO-BUILD
  until another type is picked.
