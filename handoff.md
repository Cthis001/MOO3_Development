# Handoff: screenshot audit, steps E to H (7.14), 2026-12-20

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 7.14). The previous
handoff (steps A to E part 1): `git show 2dd18ac:handoff.md`.

## What this thread did

Went on with cthis's play-through audit (`docs/Screenshot Audit`, the
plan [`docs/plans/screenshot-audit.md`](docs/plans/screenshot-audit.md)),
checking each screen against the original's screenshots. One PR per step,
each merged on green CI:

| PR | Step | What changed |
|---|---|---|
| 449 | E1 rest | Planet screen first fixes (earlier in the thread). |
| 450 | F1 | Technology (school names, L levels, research figures, highlight not arrow), Finance, Empire (zoning, labour radio), tab words keep their colour, one-line texts (flag 0x400). |
| 451 | F2 | Personnel lists in dark text, Foreign Matrix relation colours, greyed buttons. |
| 452 | G1 | Planets order buttons greyed until a planet is picked, LOCATION map fits the galaxy, Victory analyses your own empire first. |
| 453 | G2 | Shipyards FLEETS rows clipped to their cells, ship list columns, ship buttons greyed for reserves (`View::clip`, `View::unlit` for tiles). |
| 454 | E2 | Planet screen: turning planet, panel heading bars (`LSACRBTN`), classifications, demographic bar, size and population as the original writes them. |
| 455 | H | Combat scheduler player lists on their first line; ground force assembly placed as the original's and its rules numbered. |

RE notes for each are in `docs/reverse-engineering/ui-layouts.md`
(sections marked "Screenshot audit"). Port screenshots are in
`C:\Users\c_thi\MOO3_RE\audit1\port`. The player zip was rebuilt from main
after PR 455.

## What is next (all in row 7.14)

- F: the DIPLOMACY tab's Initiate New Diplomatic Exchange opens a full
  panel in the original (offer tree, race picture, EMPHASIS drop-down,
  RETURN TO PREVIOUS, SEND OFFER); the port lists offers in the in-box.
  The biggest piece left. Also the matrix cells' race marks.
- E: ENVIRONMENT panel, RENAME, the population ring round the big planet,
  the system's planets along the top of the planet screen, regions and
  structure icons in PLANETARY INFRASTRUCTURE.
- G: SHIP DESIGN tab opening on CURRENT DESIGNS, the ship buttons' orders,
  planet list sort order (looked alphabetical in the original, unchecked),
  Victory power rank and interest rate (original 0.06% against port 8%).
- H: computer empires are named "Empire N" in a new game (how the original
  names them is not traced); the assembly screen's force name box and
  quality badge, and the top bar and tabs left showing over it;
  SYSTEM VIEW for SELECTED BATTLE.

## Notes for the next thread

- Screenshots: `moo3-client.exe --mute --no-movies --load
  C:/Users/c_thi/MOO3_RE/longrun/AutoSave_00030.gam --click X,Y[,double]
  --screenshot f.bmp`; crop (107, 0, 1174, 800), resize to 800x600; window
  x = 107 + 1.333 * layout x, y = 1.333 * layout y. Planet screen: click
  640,400 double then 480,273 double; its MILITARY INFO heading 760,607,
  then GO TO GROUND FORCE CREATION 700,736.
- Layout dump: grep `^-- LayoutName` in the all-layouts dump to read a
  screen's rects and hooks before changing it.
- Sample cthis's screenshots for colours before trusting a layout's field.
