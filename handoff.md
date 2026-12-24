# Handoff: casus belli after a planet gift (row 9.65), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The thread before this one
(the game's buttons over GROUND FORCES, #556) keeps its own in
[`docs/handoffs/ground-forces-menus/handoff.md`](docs/handoffs/ground-forces-menus/handoff.md).

## What this thread did

Plan and outcome: [`docs/plans/gift-casus-belli.md`](docs/plans/gift-casus-belli.md);
the rule is in `diplomacy.md` ("A gift, read") and "Lasting goodwill".

* A large gift costs the **taker's** casus belli, at once; the port took it off
  the giver's, a turn late. Read in the original's program and in its saves.
* What a planet is worth to an empire counts the lanes to a system it has lost,
  too, and a given planet's worth is worked out when the gift is read.
* The goodwill of #554 (`BaseCore` -6 to 3) is confirmed by the original's saves.
* A port save in which a gift was sent stops at that turn ("another build").

## Left

* The giver's worth of Voross IV in a message is 160,344 in the port, 79,080 in
  the original's save: the port adds the owner's bonus (3 times the value,
  doubled) when it lists the item, the original only when it reads slot 7
  (`0x5b9960`). A gift does not use it. Not checked for exchanges and demands.
* Trade agreements' size reads the same star slot 29 through
  `trade_stars::systems_of`, which leaves lost systems out. Not checked.
* A given technology's worth is still the one from when it was sent.
* The Devin's gross product is 258,297 on turn 201, the original's 258,879.

## For the next QA

* KLACKON turn 200, Voross IV to the Devin, Foreign Matrix: the second Casus
  Belli value goes to -200 on turn 201 and stays, the first stays above 0, and
  the Devin turn hostile in a few turns. Which turn is dice.
* The original's saves hold more than the screen shows: `Save::small_sections`
  gives each relation with both sides and the turn's log of modifiers.
