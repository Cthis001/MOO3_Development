# Handoff: Ctrl+2 takes the computer's duties off task forces (row 9.100), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(Master's notes and stopping auto-run) is in
[`docs/handoffs/notes-and-auto-run-stop/`](docs/handoffs/notes-and-auto-run-stop/handoff.md):
its "Left" still stands but for its first point, settled here, and so do the older
handoffs it names.

## What this thread did

Plan, and what the original does:
[`docs/plans/auto-run-stop-duties.md`](docs/plans/auto-run-stop-duties.md).

* After Ctrl+2 the player's task forces have none of the computer's duties, at once.
  Their routes stay, and those sent to settle go on.
* New order `Command::EndDuties`, the first of the turn that opens after the stop.
  `PROTOCOL` is 33, with a kept save; older saves need no `PastRules` entry.

## Left

* A save made during auto-run keeps the duties once loaded, as the original's code
  says; CLEAR AI ORDERS takes them off one by one.
* Clicks made while auto-run runs are dropped; the original carries them out.
* On turn 1 and on the auto-run turn the original's computer gives its full orders
  beside the person's; in the port only the person's advisers do
  ([`docs/handoffs/auto-run-orders/`](docs/handoffs/auto-run-orders/handoff.md)).
