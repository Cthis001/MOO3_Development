# The new game screens, and small leftovers (row 7.14)

2026-12-27. QA (build bb7b4d9a) set CHOOSE RACE and START NEW GAME beside the
original's and listed three differences; PR 714 left a few of the same kind.
Drawing and presses only: no turn rule and no protocol change.

## Plan

1. For each item, watch the running original and read its code:
   A. the boxes of races a species does not have; B. the colour list; C. the
   height of the lines of START NEW GAME's lists; the encyclopedia's place; the
   light dashes under the FLEETS list's headings; the top bar's figure moving
   when TAX LEVELS is opened (if that needs a turn rule, stop: its own thread).
2. Change the port where it differs, each with a test.
3. Picture every screen with the build before and after, at 800 by 600 and at
   1280 by 800, beside the original's, so that nothing else moves.
4. Write-up in `ui-layouts.md`, the plan's row, the handoff; checks; PR; merge
   once Windows and Linux pass.

## Outcome

| Item | The original | Port |
|---|---|---|
| Boxes of missing races | Drawn empty: a white bar and the usual fill, no light, no press (`0x424948`) | Were not drawn; fixed |
| Colour list | A press off it closes it and still acts on what is under it, so a second press on the button opens it anew; it hangs from the button's right end; no mark on the current colour (`0x4256c0`, `0x425520`) | Closed on the second press, stood 28 pixels too far right, outlined the colour; fixed. A press on a flag only closes it, as there |
| START NEW GAME's lists | A line is as high as a row of the box's picture, 17 (`0x6fedc0`) | Was the box's 16; fixed for every drop-down |
| Encyclopedia | The whole panel stands 2 pixels further right | Fixed |
| Dashes under FLEETS' headings | None: 15 whole rows | A tile 15.5 high parted from its corners; cut to whole pixels |
| TAX LEVELS and the top bar | Opening the panel orders both tax rates in whole thousandths (`0x421430`), so a finer rate the computer set moves | Did nothing on opening; gives the same two orders now. No turn rule |

Checked in pictures: 23 screens before and after in both window sizes, where only
FLEETS and the encyclopedia changed; ten of CHOOSE RACE and START NEW GAME beside
the original's; and a HUMAN game at turn 100, where the top bar goes from +228 to
+208 as TAX LEVELS opens in both games. The Trilarian game of QA's (+1 to +3) was
not tried.

Left: a few words a pixel off across, and held buttons not drawn held.
