# Plan: the hints of the Finance screen's budget sliders (9.21)

**Goal:** BUDGET's four sliders show the mouse-rest hints the original shows.
QA rested the pointer on every control of the map and eight screens beside the
original (turn 217 of one save): only these four hints were missing.

Display only: no rule of the turn, no `PROTOCOL`.

## Tasks

1. **Cause.** Find how the original attaches these hints, and why the port has
   none.
2. **The same cause elsewhere.** List every control whose hint the program sets
   as it runs, and every slider, bar and scroll control.
3. **Tests first**, then the fix. The words come from the player's own
   `wsHelpText.txt`.
4. **Check** a picture of the port against QA's of the original.
5. **Record:** `ui-layouts.md` "Help text", plan row 9.21,
   `docs/handoffs/finance-slider-hints/handoff.md`; pull request, merge on
   Windows and Linux green.

## Result (2026-12-31)

* **Cause.** The layout's hook on the bar is empty; the game gives each of the
  four its key as the tab opens (`0x421810`). The port read only what the
  layouts say. And the port draws the second to fourth slider with
  `lay_out_rect`, which noted no help at all.
* **Where it counts.** The bar with both arrows, 261 by 15. Not the name, the
  amount or the space beside it.
* **Fix.** `View::helps` gives a rect its help at run time, and `lay_out_rect`
  notes help as `lay_out` does. The second also brings back the help that GAME
  MENU's list, the chat panel and the relation rows of the foreign office's
  info box have in their layouts.
* **Elsewhere.** No other slider, bar or scroll control has its help set as the
  game runs. Four other kinds of control do; they are listed in
  [ui-layouts.md](../reverse-engineering/ui-layouts.md), "Help text", and left.
* **The box's height.** Beside QA's pictures, boxes of 4 and 5 lines were 3 and 7
  pixels too tall in the port. The original has room for one line of 11 more
  than it shows (44, 55 and 66 pixels for 3, 4 and 5 lines); the port counted
  14.67 a line, right at 3 lines only. Every hint of 4 lines or more changes.
