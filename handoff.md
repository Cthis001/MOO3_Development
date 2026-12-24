# Handoff: Race Picks, the save list's turn, the chosen race's name, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show acfa810:handoff.md` (the FLEETS tab, 7.14), before it
`git show a80fba9:handoff.md` (the galaxy map's drawing, 9.27) and
`git show 7375793:handoff.md` (section 9, PR 508); what they list as left and for the
next QA still stands, as do the older handoffs they name.

## What this thread did

Plan: [`docs/plans/qa-race-picks-save-list.md`](docs/plans/qa-race-picks-save-list.md),
from QA copy B's round 5 (tested on main 345925b, before PR 508).

* The save list counted only the turns played in the port, so a game begun from the
  original's turn 200 save and saved again was listed as turn 1. `saves::list` now
  starts from the original save's own turn (`gam::Save::turn`). RESUME GAME's list in
  Multi-player Setup uses the same count.
* The save lists scroll (bar, thumb, wheel), so saves past the ninth load. Their rows are
  the original's (`LoadSave_SaveGameEntry`, 30 high, five whole ones; the picked row is
  lit, not marked `>`). The development plans' lists share this.
* Race Picks from GAME MENU (view only, CLOSE) and the chosen race's name on its card
  were already in PR 508; nothing was changed for them.
* Checked with the real install on the KLACKON turn 200 save: all three are right.

## For the next QA

* Race Picks over a game: the race's option is marked only by a faint dot on its greyed
  button; compare it with the original (`qaB_22_game_menu_and_race_picks.png`).
* The list for a save made some turns after an original save was loaded has only a test,
  no picture.

## Left, from the same QA round (recheck on a build with PR 508 first)

* CHOOSE PLAYER RACE: a species button picks its first race, where the original only
  shows the cards and keeps the race; connecting lines go to all species; the colour
  palette opens too far right.
* Load and Save: no race for the original's saves, capitals for the port's; SAVE and
  DELETE GAME are not greyed with no name or nothing picked; no darkening behind.
