# Handoff: the star system screen beside the original at Achird (9.26), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md).

The handoff before is `git show a49804a:handoff.md` (drop-down lists, 7.14),
before it `git show 6422592:handoff.md` (the Spies screen) and
`git show 66ad965:handoff.md` (saved troops aboard their task forces, 8.1). What they and the ones they name
list as left, next or for the next QA still stands.

## What this thread did

Checked the star system screen against the 21 rows of
[`docs/plans/9.26-star-system-screen.md`](docs/plans/9.26-star-system-screen.md)
on cthis's turn-200 save at Achird. Most were done by PR #508 already. Fixed:

* The green mark and the Specials line leave out a special that has lost its
  name (Achird V's splinter colony), and name a region's special before the
  planet's own (`system_screen::named_specials`).
* The FORCES list shows every system ship, two to a row, and scrolls by its
  bar and the wheel (`system_screen::ForceRows`). A planet's orbitals are no
  longer in it.
* The mission's badge has its own size (32 by 32); an entry has a backing only
  when it is picked.
* Buttons that cannot be pressed show the original's greyed picture.
* The bar of the empire's figures is off the screen in the original too, on
  both tabs (`0x4516b0`); the port already did that.

What was traced is in
[`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "Star system
screen", and [`planet-specials.md`](docs/reverse-engineering/planet-specials.md).

## Left

* The `SystemOperational_*` battle-time panels (with 8.1), and the rest of row
  9.26's "Left".
* The original goes on naming a ruin after it is gone, since the planet keeps
  its name in `+0x138`. The port does not read those two slots (row 136 of
  [`original-bugs.md`](docs/original-bugs.md)).
* A planet's name still gets `(Battle)`, `(Invade)`, `(Bomb)` or `(Destroy)`.
  The original adds no word; no other sign of those orders was found in its view.
* The list's thumb cannot be dragged, only pressed beside.
* With row 9.24's thread: Average Fertility, and the ending bank (109.2k here,
  108.4k in the original).
* `saved_troops_are_aboard_their_own_task_force` (PR #516) fails on the backup saves,
  which have no troops aboard; it passes on the install's saves. It should skip there.
