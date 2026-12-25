# Plan: draggable panels and the last controls (7.14)

Four controls that look right but do not work as the original's. What the
original does is in `docs/reverse-engineering/ui-layouts.md`.

1. **Draggable panels** (`SMPLDRAG`, `0x709ee0`): the fleets panel, and the
   star system screen's FORCES and ECONOMICS panels.
   - A new `panel_drag.rs`: the press, how far the pointer has gone, where
     the panel lands (kept in the map's area) and the half see-through copy.
   - Each panel keeps its own place while it is open. Everything on it is
     laid out from that place, so clicks, lists and tooltips go along.
   - A press on a panel stays on it: it no longer reaches a planet beneath.
2. **Expedition list**: a `scroll_bar::Bar` for `AnExpRct`; its lines are
   cut at the box.
3. **Top bar estimate**: taxes from the empire rate as ordered.
4. **Unrest marks**: placed on the unrest slider.

Then: tests for each, the running client (scripted, a real window with
posted mouse input, two window sizes), the notes, one full check.

Client only: no turn rule, `Command`, protocol or save change.

## Outcome (2026-12-25)

All four are done as planned. What the original does, and the one difference
left, is in `docs/reverse-engineering/ui-layouts.md` ("Panels that can be
dragged", "The unrest slider's marks", "The top bar's estimate", and the
expedition list under the STATUS tab).

- Kept from the original and listed in `docs/original-bugs.md`: a click on
  ECONOMICS moves it 3 pixels left, and a press on a list's track in such a
  panel also picks the panel up.
- A note was wrong: the tax rates go out at each press, not as the screen
  closes.
- Fixed on the way: a press in the 5 pixels between two lines of the fleets
  panel picked the line above.
- Watched in a real window with posted mouse input, at 800x600, 1200x900 and
  1600x900: the three panels dragged, the copy, all four edges, lines,
  buttons, an arrow and a thumb in a moved panel, closing and opening again;
  19 expeditions scrolled by thumb, arrow, wheel and track; the estimate
  going from +9.6k to +15.0k and back with one tax press; the marks on saves
  with much, some and no unrest.
- Only read in the original's code, not watched there: all of it. The
  original was not run for this.
