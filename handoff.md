<<<<<<< HEAD
# Handoff: computer empires' offers as often as the original's (row 8.4), 2026-12-24
=======
# Handoff: the Planets tab's filters, details and order buttons (row 7.14), 2026-12-24
>>>>>>> origin/main

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
<<<<<<< HEAD
`git show 940d67d:handoff.md`. What it and the ones it names list as left, next
or for the next QA still stands.

## What this thread did

Plan and numbers: [`docs/plans/computer-offer-rate.md`](docs/plans/computer-offer-rate.md).
Rules: [`diplomacy.md`](docs/reverse-engineering/diplomacy.md), "What a turn
forgets".

* `Diplomacy::start_turn`, after the computers choose and before any order:
  the last kind sent is forgotten, and flags above the low four go. So the
  penalty for declaring war is charged once, not every turn.
* A new relation's four waits start at 5. A demand reads two turns' losses.
* Computers send exchanges: the blank weight is listed as 1. That the original
  reads leftover memory there is inferred, not proven (original-bugs 145).
* Turns 31 to 100, messages per pair in contact a turn: original 0.098, port
  0.075 before, 0.114 now. Played one turn from each original save: 0.102.
* `offer_rates` (`crates/moo3-sim/tests/`) measures this again from any save.

State hashes from before this do not hold, and port saves made by older builds
stop at their first turn.

## For the next QA

* Computers now offer exchanges to the player, and write again a turn after
  their last message. QA's 6 of 7 turns against 3 of 7 is worth a recount.
* A war the player declares no longer drags the relation down every turn.

## What is next

* Over 70 turns wars run high (0.017 a peaceful pair a turn against 0.0123, 14
  wars in the original), though not from one turn. Relations drift: at turn 60
  the port's average is 12.8, the original's -0.6; level by turn 100.
* A failed war roll's relation penalty (`FailMods`) is not ported.
=======
`git show 940d67d:handoff.md` (research shares, row 7.14);
what it and the ones it names list as left, next or for the next QA still stands.

## What this thread did

Plan and outcome:
[`docs/plans/planets-filters-details.md`](docs/plans/planets-filters-details.md).
Rules: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "Filters,
details and order buttons", traced in the exe and watched in the original on the
turn-200 KLACKON save.

* Revolt and Unrest list the same planets, anyone's, as the original does. It is
  kept as a fault, row 145 of `docs/original-bugs.md`.
* Uncontrolled and Owned Planets go by the holder as it is now.
* Classification shows both classes; Military shows the bases, the orbitals and
  the ground units.
* Each order button is grey or active by the picked planet
  (`main_screen::planet_order_active`), and a grey one gives no order.

## Left

* The colony and outpost target lists (orders 66 to 71). `planet_order` still
  sends the first idle ship, so an active ship button may do nothing.
* A button is not drawn pressed when its planet is already picked for it.
* The Economic details: tax rate 18 against 19, the Mil and Research shares, and
  the Econ AI box.

## For the next QA

Only traced, not watched: a planet in revolt (state 4) and a subjugated one
(state 5) under the two filters, the bases of a planet with such a region, and
the ship buttons on the Guardian's planet.
>>>>>>> origin/main
