# Small display differences found by QA (row 7.14, QA 338 to 343 and 347)

2026-12-27. QA set the two games side by side and listed small differences in
what is drawn. Each one is checked in the original (running, and in its code)
before the port is changed. Drawing only: no turn rule and no protocol change.
The star map is left alone (PR 711).

## Plan

1. For each item, find what the original does: 338 History graph, 339 frames of
   portraits and emblems, 340 the gap in FOREIGN OFFICE, 341 the order inside a
   level of the Technology matrix, 342 lines in PLANETARY INFRASTRUCTURE, 343
   the wording of a declaration of war, 347 the row lit in the Planets list, and
   the name SAVE GAME offers.
2. Change the port where it differs, with a test that fails first.
3. The two things PR 708 left: words cut to a whole pixel across, and the dark
   copy behind the words of the bottom tabs and the top bar.
4. Picture the same screens in both games at 800 by 600 and the port at 1280 by
   800, and compare.
5. Write-up in `ui-layouts.md`, the plan's row, the handoff; checks; PR; merge
   once Windows and Linux pass.

## Outcome

| QA | Found | Port |
|---|---|---|
| 338 | A turn shows the snapshot after its own; lines are whole pixels | Was a turn late and smoothed; fixed, with the grid, numbers and white edges |
| 339 | Pictures set at run time go by the layout's placement byte | Were stretched over their rect; fixed for all |
| 340 | "/p" on one line is dropped | Was read as a blank beside the blank there; fixed |
| 341 | Known, being researched, ghosted, each in the map's order | Was the map's order alone; fixed |
| 342 | No lines between the blocks | Removed |
| 343 | Three wordings, by chance | No fault |
| 347 | The picked row stays lit after every way out that was tried (BACK, the tab, another screen) | No fault |
| SAVE GAME | The name has no blanks at its end | No fault |

Words: x is cut to a whole pixel, and a centred or right-hand line stands by the width the original
takes it to have. That counts every large pixel an outline touches, which the port rounded; fitted to
the extents the running original kept. `wordsx.py` finds each word of the original's own queue of texts
in the port's picture:

| Build, 800 by 600 | Exactly in place | Off | Unsure |
|---|---|---|---|
| before | 634 | 493 | 218 |
| whole pixels | 960 | 214 | 171 |
| and the original's widths | 1128 | 46 | 171 |
| with main's map (PR 711) | 1154 | 52 | 139 |

Of the 52, 31 are 2 pixels to the side, nearly all in the encyclopedia, whose whole panel stands there.
The line hooks' shifts and lengths came up on the way: the graph's white edges were missing.
