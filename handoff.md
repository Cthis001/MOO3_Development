# Handoff: the planet screen beside the original's, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before:
`git show 6422592:handoff.md` (the Spies screen, row 9.90),
`git show 66ad965:handoff.md` (saved troops, row 8.1, with PRs 509 to 515) and
`git show 7375793:handoff.md` (section 9 discovery, PR 508, with its list of older ones).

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
* A game loaded from an original save shows the causes of unrest and the clean-up's price at
  once, before a turn is played.

## For the next QA

* Look over screens with middle or bottom text (drop-downs, Development Plans, the foreign
  matrix, the intelligence dossiers) beside the original's.
* Load the save afresh before comparing: Tax Income is lower until the first turn is played, in
  the original too ([`original-bugs.md`](docs/original-bugs.md), row 136).

## Not done

* A ground force the port forms itself keeps no type or level of its own, so its most common
  unit's show.
* The rest of row 9.24's "Left" list in the plan.
