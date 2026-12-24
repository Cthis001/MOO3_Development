# Handoff: drop-down lists open like the original's (row 7.14), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 6422592:handoff.md` (the Spies screen),
`git show 66ad965:handoff.md` (Pinell's Enemy Strength, five failing save tests),
`git show b883b68:handoff.md` (SitRep technology links and save lists),
`git show acfa810:handoff.md` (FLEETS tab counts),
`git show a80fba9:handoff.md` (the galaxy map's drawing) and
`git show 7375793:handoff.md` (section 9, PR 508); what they list as next still
stands.

## What this thread did

Plan: [`docs/plans/dropdown-lists.md`](docs/plans/dropdown-lists.md). How the
original's list works: `docs/reverse-engineering/ui-layouts.md`, the DDMENUTX
part of the widget notes.

* No drop-down box steps any more. A click opens its list, a line picks, any
  other click closes it. The boxes this thread moved ignore a right click.
* `dropdown.rs` draws every list from its box's own picture and type, ten lines
  at most, then a scroll bar (thumb, track, wheel).
* `open_list.rs` (client binary) holds the one open list of the department
  screens, the chat panel, the HISTORY graph, PROPOSE NEW BILL, the ground
  battle's plan and the lobby's empire boxes: `ListBox` names the box,
  `Hud::list_lines` its lines and `Hud::list_pick` what a line does. A new box
  needs a `ListBox` entry and those two arms.
* START NEW GAME's five lists open too (`new_game::Screen::open`).
* DEVELOPMENT POLICY's entries go in the original's order (`dev_plans::plan_ids`).

## What is next

* Escape with a list open on the planet window, the foreign matrix or the
  diplomacy exchange closes the whole screen; a right click still opens the lists
  of those and of PERSONNEL and the formation window.
* NEW DESIGN's boxes pick through `main_screen::pick_design_box`, which still
  drops the design made. `new_design_click` keeps its old stepping for its first
  three targets, which nothing calls now but a test: take it out with the
  thread that keeps the design (`set_design_box`).
* Not matched: the original scrolls a long list while the pointer rests within 9
  pixels of its top or bottom edge, and by pixels; the port by whole lines.
* Not compared side by side with the original: QA should look at the lists on the
  next build, and at the ground battle plan's box, which no picture shows yet.
* Nine tests of `crates/moo3-sim/tests/original.rs` fail with the autosaves 196 to
  198 now in the install; they fail on main without this work too.
* The planets screen's PRIMARY and SECONDARY entries are still the port's own.
* CURRENT DESIGNS' Stealth filter lists ALL, ON and OFF, but no design carries a
  stealth mark in the port, so ON shows none.
