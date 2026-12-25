# Handoff: SHIP DESIGN usable from the client (row 8.7), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
structure chart) is `git show d1347ad:handoff.md`: its "Left" still stands,
and so do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/ship-design-usable.md`](docs/plans/ship-design-usable.md).
What the original does: `docs/reverse-engineering/ui-layouts.md`, "Ship Design:
naming, confirming and marking (8.7)".

* The original does an order at once on the player's own game; the port keeps
  it for the turn. `Session::view()` is the game with this turn's design orders
  done, and every screen and click reads it. `Session::state` is the true game:
  only it is saved, hashed, sent or played.
* To make another order show at once, add it to `Session::show_designs` (and
  to `is_design_order` if it is about designs). Planet queues do not go
  through it: `main_screen::ordered_planet` applies this turn's orders to one
  planet, in order.
* NAME, CONFIRM DESIGN, MARK OBSOLETE, CLEAR QUEUED and DISCARD CHANGES? work
  as the original's. No order changed its form or its effect, so the protocol
  number stays.

## Left

* The Stealth box and filter; + and - held down.
* The letters marked with a drag in a text box, in every text box of the port.
* A game saved in the middle of a turn keeps none of that turn's orders, new
  designs among them. That is so for every order: the save holds the orders of
  the turns played.
* The names `Shostakovich` and `Tannenbaum` (`0x517900`).

## To run the original beside it

A copy of the install in its own folder, without the saves, runs in a window
and takes posted mouse and key messages; its saves go to that copy. Shift has
to be set in its thread's key state (`AttachThreadInput`,
`SetKeyboardState`) while the click is taken.
