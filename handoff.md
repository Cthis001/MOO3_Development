# Handoff: the planet screen beside the original's, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before:
`git show 7e5f1bd:handoff.md` (the original-save tests, 9.92, with how to run them),
`git show 940d67d:handoff.md` (the Planets tab's filters and details, 7.14, which names the ones
between it and 04dbc9c),
`git show 04dbc9c:handoff.md` (upcoming possibilities, 7.14),
`git show df74a181:handoff.md` (Ship Design's item panels, 8.7),
`git show e7e80f9:handoff.md` (the planet's build list, 9.24),
`git show f0c4a698:handoff.md` (fresh galaxies and autosaves, 8.12),
`git show 8e7162c:handoff.md` (the star system screen, 9.26),
`git show a49804a:handoff.md` (drop-down lists, 7.14),
`git show 6422592:handoff.md` (the Spies screen, row 9.90),
`git show 66ad965:handoff.md` (saved troops, row 8.1, with PRs 509 to 515) and
`git show 7375793:handoff.md` (section 9 discovery, PR 508, with its list of older ones).
What they list as left, next or for the next QA still stands, but for the star system
screen's ending bank and the Planets tab's pressed order buttons, which are done here.

## What this thread did

Row 9.24's QA gaps. Plan, causes and results:
[`docs/plans/planet-screen-qa.md`](docs/plans/planet-screen-qa.md). Every figure QA read
on the original's planet screen (KLACKON, turn 200, Achird I) is now the port's.

Changes that reach further than that screen:

* **Text placing, every screen.** Text set in the middle or at the bottom of its rect now sits
  2 to 4 pixels lower, as the original's (`screen::draw_lines`, `0x72d700`). A single line
  taller than its rect is no longer shrunk.
* **What government areas give** is rounded in the original's order (`0x66bdce`), so taxes can
  differ by 1 AU from earlier builds. A game saved by an earlier build may stop at its first
  turn as "another build or other rules".
* A game loaded from an original save has the causes of unrest and the clean-up's price at
  once. Computer players weigh the price when they rank planets for garrisons and a new
  capital, so the first turn after loading can differ from earlier builds.
* The star system screen's economics come from the same functions, so its ending bank follows;
  both screens count orbitals with `system_screen::orbitals_at`.
* Back... after the hot key for the last planet returns to the map.

## For the next QA

* Look over screens with middle or bottom text (drop-downs, Development Plans, the foreign
  matrix, the intelligence dossiers) beside the original's.
* Load the save afresh before comparing: Tax Income is lower until the first turn is played, in
  the original too ([`original-bugs.md`](docs/original-bugs.md), row 147).
* Not checked: text of several lines at the bottom of a box, shrunk text, and whether working
  out Tax Income at every redraw slows the planet and star system screens late in a game.

## Not done

* A ground force the port forms itself keeps no type or level of its own, so its most common
  unit's show.
* The rest of row 9.24's "Left" list in the plan.
