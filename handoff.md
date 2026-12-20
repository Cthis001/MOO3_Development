# Handoff: screenshot audit, steps A to E part 1 (7.14), 2026-12-20

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 7.14). The previous
handoff (QA v14, 7.13): `git show a9c3dda:handoff.md`.

## What this thread did

cthis played the port beside the original and wrote the findings in
`docs/Screenshot Audit` (a text file and, under `Project screenshots`,
the original's screens; the folder is cthis's and untracked). The thread
wrote the plan [`docs/plans/screenshot-audit.md`](docs/plans/screenshot-audit.md)
(steps A to I), added row 7.14 and merged one PR per step, each on green CI:

| PR | Step | What changed |
|---|---|---|
| 443 | A | Pictures blend in the right colour space (see-through panels and nebulae were too solid), texts take their layout colour (field 6), tabs and drop-downs have their pictures. |
| 444 | B | The player plays turn 1 before auto-run, version label, spin boxes, race picks list, race box raised, race picture and blurb with its scroll bar. |
| 445 | C1 | Top bar production points (`spending::production_points`), the unrest word and picture, green treasury; species ship pictures on the map; the fleet panel (`MainUI_Fleets_Panel`) with DISBAND and CLEAR AI ORDERS (new `ClearDuty` order, tag 94); stars placed again on every zoom. |
| 446 | C2 | The star's panel with its ring on the star; `ANIMBMP` animations play, so rings spin; the star's class line; a line for each empire there (flag, planets, ships); map pictures cut at the screen's edge. |
| 447 | D | `TRISTILE` tiles keep their corners (SitRep FILTERS notch and pinstripe); options from the game menu say BACK TO GAME. |
| 448 | E1 | System survey and economics panels in light text (`View::light`), planet title centred in its bar, specials on two lines; planet screen unrest picture, green food, AU amounts. |

RE notes for each step are in `docs/reverse-engineering/ui-layouts.md`
(sections marked plan 7.14). Screenshots of the port are in
`C:\Users\c_thi\MOO3_RE\audit1\port`.

The player zip was rebuilt from main after PR 448
(`tools/package/package.ps1`, `dist\MOO3-<version>-windows-x64.zip`).

## What is next

Row 7.14 goes on with what is left of the plan's steps:

- E: the specials' green burst on the system map, the system star picture,
  the economics popup's build queue icons, sliders and planetary AI box;
  the planet screen's spinning planet and row of planets, classification,
  environment, military and demographic blocks, the economics block's
  title bar and collapse, infrastructure icons and regions.
- F: Technology, Finance, Empire, Personnel, Foreign Office (the audit's
  lists).
- G: Planets, Shipyards, Victory. H: combat scheduler, ground forces.
- From C: the research estimate in brackets (`%estRPCount%`), the
  domination ring (`DomRingR`), the system panel title's two lines sit
  close together.

## Notes for the next thread

- Screenshots: `moo3-client.exe --mute --no-movies --load
  C:/Users/c_thi/MOO3_RE/longrun/AutoSave_00030.gam --click X,Y[,double]
  --screenshot f.bmp`; the window is 1280x800 with the 800x600 layout at
  x = 107 + 1.333 * layout x. Crop (107, 0, 1174, 800) and resize to
  800x600 to compare with the original's screenshots.
- The original's text colours are not always the layout's: some panels
  set them at run time (step E1). Sample cthis's screenshots before
  trusting field 6.
- A `ScreenContent` table can leave room at its top (`Table::gap`) for
  what is drawn there besides its rows.
