# Handoff: orders of the turn auto-run starts in (row 9.100), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (panels
that can be dragged) is in
[`docs/handoffs/panel-dragging/`](../../handoffs/panel-dragging/handoff.md): its
"Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan, cause and outcome: [`docs/plans/auto-run-orders.md`](../../plans/auto-run-orders.md).
The original: "Auto-run's turns" in
[`ui-layouts.md`](../../reverse-engineering/ui-layouts.md).

* Orders given on turn 1 of a game with auto-run on were refused (`IssuerIsAi`),
  since #537. They count now, as in the original.
* The turn before the auto-run turn was played by nobody; the computer plays it now,
  and the player gets the task forces back without the computer's duties.
* A save made during auto-run left the player's orders without effect for good once
  loaded; the empire is the player's now. That mends such saves already made too.
* New system order `Command::HandOver` (hands over as the turn ends). Network
  games keep `SetController` (before the orders). `PROTOCOL` is 32; `PastRules` needs
  no entry, as old orders play as they did.

## Left

* On turn 1 and on the auto-run turn the original's computer gives its full orders
  beside the person's; in the port only the person's advisers do. To do it, the
  computer's orders must be in before the person sees the turn, as the design and
  queue numbers in the person's orders would move otherwise.
* Clicks made while auto-run runs are dropped; the original carries them out.
* Ctrl+2 while a turn is processed ends auto-run in the original (`0x4d22e0`); the
  port has no way to stop it.
