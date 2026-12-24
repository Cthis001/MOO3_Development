# Handoff: the Planets tab's filters, details and order buttons (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show d360771:handoff.md` (Escape and the right button on drop-down lists);
what it and the ones it names list as left, next or for the next QA still stands.

## What this thread did

Plan and outcome:
[`docs/plans/planets-filters-details.md`](docs/plans/planets-filters-details.md).
Rules: [`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "Filters,
details and order buttons", traced in the exe and watched in the original on the
turn-200 KLACKON save.

* Revolt and Unrest list the same planets, anyone's, as the original does. It is
  kept as a fault, row 144 of `docs/original-bugs.md`.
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
