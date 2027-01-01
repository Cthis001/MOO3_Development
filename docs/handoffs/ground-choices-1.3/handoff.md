# Handoff: a person's ground battle choices are obeyed in 1.3 (row 10.14), 2026-12-31

## What this thread did

[Plan](../../plans/ground-choices-1.3.md). Network protocol 151 (149 is the called-off battles', 150 the planet values').

* In a game of 1.3 READY orders the battle intensity lit in the window (`Command::GroundIntensity`, tag 142). It counts where the plan
  fought leaves the intensity open; a plan that fixes its own keeps it. AI Control and computer sides go by their roll.
* The battle plan box opens on the plan the side drew, with its intensity lit, or Low where it leaves that open.
* A game of the original's refuses the order, and its window opens and orders as before.
* The kept 1.3 save has a ground battle on its first turn, ordered at high intensity. It is called "Kept with
  tribute, no combat and a landing", and only a game of that name begins with one.

## For the next 1.3 threads

* Orders that wait in the state within a turn (`Ground::intensities`) need `serde(default, skip_serializing_if)` and are hashed only when
  there are any. No `PastRules` entry is needed when an earlier build could never give the order.
* An order refused in a game of the original's leaves no trace in its state: simpler to prove than one that is ignored.
* `crates/moo3-sim/tests/ground_choices.rs` makes its galaxy once and changes only `GameState::seed` for other dice.
* In a network battle a new order must be let through by `battle_orders` and sifted after COMMIT, both in `moo3-net/src/battles.rs`.

## Left, as leads

* Nothing of this row. What the weapons stir up (original bug 68) is row 10.16.
