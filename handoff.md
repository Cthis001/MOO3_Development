# Handoff: the SHIP TASK FORCE screen (row 8.7), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
Antaran portrait and name) is `git show 47c2699:handoff.md`: its "Left" still
stands. So do "For the next QA" in `git show dcc64b0:handoff.md` (staged
invasion), "What is next", "Leads" and "For the next QA" in
`git show 7327b75:handoff.md` (section 9 discovery), and the "Not done" list
in `git show 5a93319:handoff.md` (bombardment phase).

## What this thread did

Branch `claude/project-thread-0t6cmb`. Plan:
[`docs/plans/8.7-task-force-assembly.md`](docs/plans/8.7-task-force-assembly.md);
write-up: `docs/reverse-engineering/ui-layouts.md`, "SHIP TASK FORCE
(ASSEMBLY)".

* `task_force_window.rs`: the original's ASSEMBLY screen, opened by DEPLOY
  TASK FORCE, GO TO TASK FORCE CREATION and the Ground Forces screen's ACCEPT
  for a transport.
* `Command::FormChosenTaskForce`: one order with the size, mission, name,
  ships ring by ring and the army, checked as a whole in the sim. Network
  protocol 15, save version 13. No golden hash changed.
* The five dropdowns of the Ground Forces screen open as lists
  (`dropdown.rs`, shared with the planet screen).
* Four faults of the original recorded, bugs 111 to 114.

**Why DEPLOY did nothing for QA:** it queued an order at once and showed
nothing until the turn ended; at a star without a Mobilization Center (or the
capital) it gave no order at all. Both look the same on the screen.

## Left

* Dragging ships between the rings (the client has no dragging there).
* Assumed, not traced: Ctrl and Shift in the ship list, and the number in the
  suggested name (the count of active task forces; the original's list may
  have empty places).
* A transport formed here waits at its star. The old CREATE GROUND TRANSPORT
  gave it a duty to defend the star; the original's order gives none.

## For the next QA

On the turn-200 KLACKON save, at Voross: compare the ship list's order and
the suggested number with the original's, and try Ctrl and Shift clicks in the
original's list.
