# Plan: rows of every scrolled list at the original's pixel

Row 7.14 of [`project-plan.md`](../project-plan.md), left open by
[the ship design list](design-list-scrolling.md). Drawing and clicks only: no turn rule, order, protocol or
save change.

## What is off

* The original cuts a row's place on the screen to a whole pixel; the port rounds how far a list has gone. Only
  CURRENT DESIGNS is right.
* How far an arrow moves a list goes by the height of the bar's track. The layouts give each its own (29 less
  than the box for most, 27, 28 and 32 for others); the port takes 30 off everywhere.

## Steps

1. Read each scrolling box's height and track from the layouts, and the scrolling code (`0x706950`, `0x7046c0`).
2. Measure lists in the running original: arrows, wheel and track, the rows' places read from its queue of texts.
3. `scroll_bar`: one `Fit` with the track's height, one rule for the cut. Boxes laid out by a layout take the
   track from it, the others a figure checked against the layouts by a test.
4. The measured figures as tests; the same steps in the port's window beside the original's pictures.
5. Tests, `ui-layouts.md`, the plan row, the handoff.

## What came out (2026-12-28)

* Eight lists of the running original go by one rule to four places; the table is in
  [`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "Lists that scroll by pixels". The places were read
  from the original's memory and its pictures, not from its queue of texts.
* After three presses of the arrow (six in the SitRep) the port's MATRIX, HISTORY list, SitRep, encyclopedia and a
  planet's AVAILABLE ITEMS lie on the original's picture with no shift. Before, the encyclopedia's topics were 2
  pixels off and the items 1; the other three happened to agree at that place.
* Not seen scrolling in the original: SHIP DESIGN's parts and SPECIALS, the spies', the Senate's, the race
  screens' and the network games' lists. They take the same code and their layouts' own heights.
