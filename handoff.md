# Handoff: Shipyards FLEETS screen (7.10 leftovers, 2026-12-19)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show 4daaa90:handoff.md` (7.11), `git show aeb72f9:handoff.md`
(7.10), `git show fbb33bd:handoff.md` and `git show bdad1b5:handoff.md`.

## What this thread did

QA (on build c1a8499) found the shipyards' FLEETS tab short of the
original's. Main had since gained the rows with icons (PR 423). I traced
the rest in Ghidra and made the tab work as the original's does. The
plan is in `docs/plans/fleets-screen.md`, and the write-up is in
`docs/reverse-engineering/ui-layouts.md`, "FLEETS list, sorting and task
force buttons".

* **Lines** (`0x513f70`). Reserves (ready reserve ships), Delay Box
  (reserve ships still waiting), a System line per star with system ships
  or orbitals, then each task force. Each has its own icon and middle
  part. The port used to have a reserve line per star.
* **Sort By** (`0x513a10`, `FLESO`). A real drop-down that opens a list.
  Reserves and Delay Box always come first. The ship list has its own
  drop-down (`SHISO`). Cost is now what the ships cost a turn, to a
  tenth.
* **Show boxes.** All three start ticked. Each keeps its own kind of
  line: Reserves keeps the reserve lines, Active Task Forces the task
  forces, and System the system lines. Before, System meant "only the
  picked line's star".
* **DISBAND / SCRAP TASK FORCE.** Both buttons show, and each turns into
  its Cancel ... Order once pressed. The row shows DISBAND or SCRAP over
  its location. New sim orders: `Command::ScrapTaskForce` (order 77,
  tag 93) and `Command::KeepTaskForce` (order 79 with 0, tag 92). At the
  turn, a scrapped task force's ships and troops are paid back into the
  treasury at `ScrapVal` (`force_cuts::scrap_task_force`), then it is
  gone. `TaskForce::scrapping` is hashed only when set, so golden hashes
  do not move.
* Tests: `force_cuts` (scrap refund), `systems.rs`
  `scrapping_a_task_force_pays_for_its_ships`, and two client tests (the
  list, marks and buttons on a real game; sort order).

## What is next

* **Row count on a loaded save** depends on the save import fix that
  another thread owns. QA report 13 shows the original's four task forces
  as one Reserves row in the port, so the import is folding them. This
  thread did not touch import, apart from reading the scrap flag
  (`+0x0a`) into the new field.
* Not done on the tab: the out-of-supply status, size names in the ship
  list (it shows the hull number), and the ship list's own SCRAP /
  OBSOLETE marks (`FleetList_ButtonsShips` for the reserve: Scrap Ship,
  Scrap Design, Scrap Obsolete; the empire's mark array `+0x2ac`).
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

## Notes for the next thread

* To screenshot FLEETS: `MOO3_INSTALL_DIR` set, then
  `moo3-client --play --galaxy D --click 974,770 --click 944,114
  --click 400,257 --screenshot f.bmp --mute --no-movies`. The shipyards
  open 29 pixels higher than the `--open` place, so click the bottom tab
  first. Without `--galaxy` the game has no fleets.
* No capture of the original's FLEETS tab is on this PC; the QA
  captures (`v12_orig_fleets_row.png`) are on the Linux PC.
* Decompiled functions from this thread: `MOO3_RE/out/fl13*.c`.
