# Handoff: Race Picks, the save list's turn, the chosen race's name, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 7375793:handoff.md` (section 9, PR 508); its leads, probes and "For the
next QA" still stand, as do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/qa-race-picks-save-list.md`](docs/plans/qa-race-picks-save-list.md),
from QA copy B's round 5 (tested on main 345925b, before PR 508).

* The save list counted only the turns played in the port, so a game begun from the
  original's turn 200 save and saved again was listed as turn 1. `saves::list` now
  starts from the original save's own turn (`gam::Save::turn`). RESUME GAME's list in
  Multi-player Setup uses the same count.
* Race Picks from GAME MENU (view only, CLOSE) and the chosen race's name on its card
  were already in PR 508; nothing was changed for them.

## Left, from the same QA round (recheck on a build with PR 508 first)

* CHOOSE PLAYER RACE: a species button picks its first race, where the original only
  shows the cards and keeps the race; connecting lines go to all species; the colour
  palette opens too far right.
* Load and Save: no race for the original's saves, capitals for the port's; SAVE and
  DELETE GAME are not greyed with no name or nothing picked; no darkening behind.
