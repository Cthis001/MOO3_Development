# Handoff: slider speed, the AU view and Production Points (row 9.24), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 3eb36678:handoff.md` (casus belli after a planet gift, #558) and the
ones it names; their "Left" and "For the next QA" still stand.

## What this thread did

Plan, trace and figures:
[`docs/plans/planet-slider-speed.md`](docs/plans/planet-slider-speed.md); the
original's rules are in `ui-layouts.md`, "The funding sliders".

* A held slider arrow or bar makes ten steps a second however slow the redraw.
* FUNDING LEVELS by AU reads `5k AU`, and that view stays chosen for other
  planets, on the screen opened again and after a load, until the program ends.
* Production and Research Points stand while the larger ECONOMICS is open and
  are worked out as it closes.

## Left

* A hold can end a step off either way: a press or release is known only when
  the program comes round to it.
* A full layout of the planet screen takes about 100 ms in a release build at
  1920 by 1200 (`App::lay_out`). Not looked into.
* A held research slider (`App::hold_arrow`) still makes one step a pass. Its
  layout's gap is 0, so the original's pace is its passes' too. Not looked at.

## For the next QA

* On the software-drawn copy: hold an arrow 2 and 4 s (+11, +31), and the
  military bar of Achird I at 235,353 for 1 s (44%) and 1.5 s (71%).
* Production Points of Achird I: 1583 while the slider moves, 4021 at 35% once
  ECONOMICS is folded.
