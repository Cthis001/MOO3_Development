# Handoff: hand-set taxes and spending are kept as the original keeps them (row 9.8), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(ships and banners on the star map) is in
[`docs/handoffs/map-fleets-and-banners/`](docs/handoffs/map-fleets-and-banners/handoff.md):
its "Left" still stands. That of
[`docs/handoffs/early-unrest/`](docs/handoffs/early-unrest/handoff.md) is done here. The
older handoffs they name still stand.

## What this thread did

Plan, trace and figures: [`docs/plans/kept-orders.md`](docs/plans/kept-orders.md).

* An original save's kept tax and spending orders are read (`original::kept_orders`).
* Only the slider the person moved is their order; the ones it pushed go out as
  `PushSpendingShare`. A tax rate put back gives no order.
* Kept orders age after the turn's orders, before the next turn opens. Before, a
  hand-set tax held the viceroy one turn too long.
* `PROTOCOL` is 35, with a kept save. `PastRules::before_kept_orders` keeps older saves
  loading; for a game begun from an original save, load through
  `SaveGame::replay_started`, which can also start it as the older builds did.
* A planet's screen opened again the same turn forgets which sliders were moved, as in the
  original (QA saw it there): `Hud::planet_loads` and `Session::planet_loaded`. The tax is
  not forgotten; no other order is, but for the Technology screen's, which nothing reads.
* `crates/moo3-sim/tests/kept_orders.rs` prints a save's kept orders and the bank.
* QA's lower food and tax on KLACKON turn 202 is the dice, not these orders: over 400
  seeds the original's figures lie inside the port's spread
  ([`docs/plans/food-turn-202.md`](docs/plans/food-turn-202.md)).

## Left

* The spending shares after the turn 5 save were not held against later saves of the
  original; the tax rates were, and match on six turns.
* For QA: on KLACKON turn 200 move Achird I's military slider, close the planet, open it
  again, close it, END TURN. Both games should be back at 4% on turn 201, and stay at the
  new share without the second visit.
