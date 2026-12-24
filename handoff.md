# Handoff: the Senate's PROPOSE NEW BILL, slides and first screen after a load (8.5), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 04dbc9c:handoff.md` (upcoming possibilities),
`git show df74a18:handoff.md` (Ship Design's item panels),
`git show f0c4a698:handoff.md` (new games' seeds, autosaves; its "after a load"
item is done here),
`git show f0f155c:handoff.md` (task forces away on expeditions),
`git show 8e7162c:handoff.md` (star system screen),
`git show a49804a:handoff.md` (drop-down lists),
`git show 6422592:handoff.md` (spies' names and figures),
`git show 66ad965:handoff.md` (computer fleets that stayed home),
`git show b883b68:handoff.md` (SitRep technology links) and
`git show 7375793:handoff.md` (section 9 discovery: what is next, its probes and
leads); what they left still stands.

## What this thread did

Branch `claude/project-thread-rm1g9p`, on main after PR 508. Plan:
[`docs/plans/8.5-senate-propose-and-load.md`](docs/plans/8.5-senate-propose-and-load.md);
what the original does: `docs/reverse-engineering/ui-layouts.md`, "Foreign
office: Orion Senate".

* PROPOSE NEW BILL is `senate_screen/propose.rs`; the tab's pixel scroll bars
  are `senate_screen/bar.rs`; the slides are `Tab::step`.
* A text's height is its lines times its points, plus a line when it has more
  than one (`screen::asked_height`). Only the senate uses it so far: the other
  stacked rows (`screen::stack_rows`) still add the font's drop, and probably
  should not.
* A loaded game shows its SitRep first (`Hud::galaxy_opens`), as after a turn.
  So `--load SAVE --screenshot` with no `--open` now shows the SitRep, not the
  bare map.
* `MOO3_SCREEN_AT=SECONDS` makes a screenshot show a slide or the SITREP
  button's blink that long after the last click.

## Not done

* A scroll bar's thumb cannot be dragged, and what a press on its track does
  was not traced.
* How PROPOSE NEW BILL's parts go while it shuts was not traced.
* None of this has been watched beside the original in motion.
