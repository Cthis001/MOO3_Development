# Handoff: the hints that were still missing (row 9.21), 2026-12-31

## What this thread did

[Plan and findings](../../plans/remaining-hints.md). Display only: no rule of
the turn, no `PROTOCOL`.

* **New hints**: the kinds of a message and the answers to one, a Senate bill's
  vote, a planet's specials, the ships of a task force (the design's full name), a
  planet's picture, and both maps of its ENVIRONMENT.
* **Each control waits for itself**, as in the original. This is why HISTORY's
  list sometimes shows its own hint over a tick box.
* **No hint over the LOCATION map**, nor over the planet while a side panel is open.
* **Box heights** match 26 boxes measured in the running original; three were a
  line too tall.

How it works is in [ui-layouts.md](../../reverse-engineering/ui-layouts.md), "Help text".

## Not seen in the original

* The hints of a bill that is up for a vote, and of the answers to a message: read
  in the code and held by tests, not set beside a picture.
* Why a box's lines are counted with 3 to 7 pixels more width than they are drawn in.

## Traps

* To ask for a hint in the original, let the right button go on it: no wait, and
  it works with the option Off.
* Hints depend on the pointer's way. Move both across and down between two spots,
  or the next control may show the hint of the list it is in.
* A rect in `View::hide` has no help. If the screen draws it by itself, name it in
  `View::drawn` too.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).
