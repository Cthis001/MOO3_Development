# Handoff: the planet screen beside the original's, 2026-12-24

Row 9.24. Status lives in [`docs/project-plan.md`](../../project-plan.md). Done here from
older handoffs' lists: the star system screen's ending bank, and the Planets tab's order
buttons drawn pressed.

## What this thread did

Row 9.24's QA gaps. Plan, causes and results:
[`docs/plans/planet-screen-qa.md`](../../plans/planet-screen-qa.md). Every figure QA read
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
  the original too ([`original-bugs.md`](../../original-bugs.md), row 148).
* Not checked: text of several lines at the bottom of a box, shrunk text, and whether working
  out Tax Income at every redraw slows the planet and star system screens late in a game.

## Not done

* A ground force the port forms itself keeps no type or level of its own, so its most common
  unit's show.
* The rest of row 9.24's "Left" list in the plan.
