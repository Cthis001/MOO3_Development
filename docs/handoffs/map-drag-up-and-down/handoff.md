# Handoff: dragging the star map up and down (row 7.14), 2026-12-27

Status lives in [`docs/project-plan.md`](../../project-plan.md). This follows
[the star map's place and presses](../map-place-and-presses/handoff.md), whose list
under "Left" still stands.

## What this thread did

[Plan and outcome](../../plans/map-drag-up-and-down.md); the rule is in
[ui-layouts.md](../../reverse-engineering/ui-layouts.md), "Where the map is centred,
and what a press on it does". Only the client changed (`Camera::drag`).

* A right-button drag moves the map as far up and down as in the original. The
  original cuts each picture's drag to whole steps, but rounds the way down
  before it cuts and the way across not, so the map goes farther up and down than
  across for the same drag (bug 204, kept).
* QA's drag now moves the view 207 across and 112 down, in the port's window too.
* It shows at the closest and the farthest zoom. In between the two ways are alike,
  in both games.

## Left

* Nothing of this. How far a drag goes hangs on how many pictures it is spread over,
  in both games, so compare drags with the same number of steps and the same time
  between them. A debug build draws too few pictures for 50 ms between steps, so
  give it 220.
* Scripts, outside the repository: `MOO3_RE/mapdrag` (`orig.py`, `mem.py`, `d2.py` to
  `d4.py` measure the original against the rule; `live.py` with `pd2.py` the port's
  window). The copy of the game was deleted: copy the install to `orig/` again.
