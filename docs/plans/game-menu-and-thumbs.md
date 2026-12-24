# GAME MENU's hit areas and dragged scroll bar thumbs

Goal: a click on a GAME MENU line does what that line says, over its whole
height, as in the original; and a scroll bar's thumb follows the pointer.

Found by the Senate thread (PR 527): the lower part of "Save Game..." hits
Quit Game.

## What is known

* The open list is taken in `Hud::click` (`main.rs`, `if self.menu`): the
  first of the six items' rects, in the layout's order, that holds the
  pointer. Where two rects overlap, the earlier in the file wins, which need
  not be the line drawn there. `screen::hit` goes the other way round (last
  on top).
* Almost every pixel press on a scroll bar goes through `screen::bar_step`
  (a list by lines) or the Senate's `Bar::press` (by pixels); on the thumb
  both do nothing.

## Steps

1. **Menu, cause.** Print the rects under `GMenuDsp` (name, place, size,
   order, hooks) from the install's layout, and where each line's words are
   drawn. Read how the original finds the item under the pointer (the menu's
   handler `0x44e630`, the button class's hit test, which child is asked
   first, and whether a rect's edges count).
2. **Menu, fix.** A failing test first: every line of the list, from its top
   pixel to its last, gives its own item, and so do the exit question's
   buttons. Then the fix in one function that the test can call. Check all
   six lines, not only Save Game.
3. **Thumbs.** Read the original's drag (`0x706c10`, `0x706950`): whether the
   grabbed point stays under the pointer, and what the pointer does off the
   bar's side. Then one mechanism for every bar: a press that finds the thumb
   is remembered (the point, the line or pixel it was at); while the button is
   down each move presses the same point again, and `bar_step` and
   `Bar::press` answer with the move to where the thumb is dragged. No order
   can come of it, and a press that no longer finds the bar lets go. If this
   does not hold up, only the Senate's bars, and the rest go to `handoff.md`.
4. **Check** with the install: a click at the top, middle and bottom of each
   menu line; a drag on the Senate's list and one other list.
5. Notes in `ui-layouts.md` ("Game menu"), row 7.14 of the plan, `handoff.md`,
   pull request, merge once Windows and Linux pass.

## Outcome (2026-12-24)

* Menu: no fault. The six lines lie edge to edge, and 42 clicks over all of
  them at two window sizes each did what their line says. The report came from
  a click on row 110 (Quit Game's rows are 108 to 125). Nothing was changed.
  The buttons of the two questions were not clicked.
* Thumbs: done with one mechanism, `thumb.rs`.
