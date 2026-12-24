# Handoff: Planets Economic details and the Space tab (rows 7.14, 9.24), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show f542b92:handoff.md` (five small drawing gaps) and the ones it names;
their "Not done", "Next" and "Left" still stand.

## What this thread did

Plan and outcome:
[`docs/plans/planets-economic-space-tab.md`](docs/plans/planets-economic-space-tab.md);
write-ups in `ui-layouts.md`: "Food and minerals colours", "Filters, details
and order buttons" (Economic) and "What the planet screen's figures are".

* Planets list, Economic: shares and tax rate are cut as the original's (the
  planet's own screen rounds the rate, original-bugs row 160), and the Econ AI
  box shows and switches the viceroy (order 72).
* Food and minerals are green for goods shared away, yellow for goods
  received, white when none moved, red when short with nothing shared.
* SPACE opens on the star's first task force, and a click on a picked row
  leaves it picked.
* MILITARY INFO's heading stands over its panel; PLANET CLASSIFICATIONS was a
  pixel low.

## Left

* The original can scrap one orbital or system ship picked in SPACE; the port
  has no order for it from there and greys the button. It also shows a picture
  for a picked "Orbital stations" or "System ships" row.
* A task force or ship already marked: the original's button takes the mark
  back, the port's is grey.
* Which force is first is the order of the port's task force list, not the
  star's own list as the original keeps it. They agree at Achird.

## For the next QA

* Click the Econ AI box in the list, end the turn, and look again.
* SPACE at a star with another empire's task force first in the list: the
  original picks that one.
