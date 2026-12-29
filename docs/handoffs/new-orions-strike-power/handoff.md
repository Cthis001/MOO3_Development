# Handoff: the power of the New Orions' strike (rows 7.4 and 9.13), 2026-12-29

## What this thread did

[Plan and figures](../../plans/strike-power.md).

The three strikes the original's saves hold (turns 46, 60 and 68 of the long game) now leave the people the original's
do, to the last digit of the food they need. The old note (26,897 against 44,000) had compared two different sets of ships,
which are dice. Three rules did differ, all behind protocol 94 (`rules-94.moo3save`); saves of earlier builds load by the old ones:

* **A planet's caves make no room on its moons.** The moon's share of the most people reads the empire's lists only
  (`0x6b1e30`). Planets with caves and a moon hold a little fewer people than before.
* **The New Orions' strike bombards once** with the power of all its task forces, and is told once (`0x637080`).
* **A missile rack fired empty in the battle adds nothing** to the bombardment after it (`0x525c70`), for every empire.

A task force marked `+0x75` has no ships left, so it never counted when battles are found: nothing to port.

## For QA

* **Most people** on planets with caves and a moon, in the Planets list and in SURVEY, against the original with the same save.
* **A New Orions strike** (they answer a declaration of war after some turns): one SitRep line for the bombardment of a planet, not
  one for each task force. How many people die is partly dice.
* **A bombardment after a battle** with missile ships whose racks ran empty in it: it does less than one by the same ships
  where nobody fought them. In a played battle, watch that the racks have fired all they have first.
* A save from before this build still loads, with the same turn and empire figures.

## Left

* How long the planet at Tania lasts (8.1): more recordings of the original.
* Technology levels come out about 4% higher than the original's 50 turns on from its saves of turns 150 and 200.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Which ships the New Orions send is dice: compare a strike by many dice and look for the original's figure among them, not
  by one turn. `bio_food_needed` of the struck planet the turn after is a figure without dice.
* The ships that struck at turn 46 are worked out from the losses; the save does not say which went.
* The measuring tests of this thread are in `MOO3_RE/strike93/tests` (copy one into `crates/moo3-sim/tests` to use it).
