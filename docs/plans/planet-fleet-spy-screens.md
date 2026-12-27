# Plan: five differences on the planet, fleet and spy screens (row 7.14)

All found by QA. Screens only: no turn rule changes.

1. **Escape on the planet screen** (QA 327). The original presses BACK if it is
   in the tree, else the open panel's own closing button. An open panel makes a
   still picture of BACK, so the panel goes alone; RENAME does not, so the
   screen goes. `Hud::close_top` asks the planet screen for an open panel first,
   and the RENAME box lets Escape by.
2. **Fleet box.** A picked force at the star pointed at needs 0 turns
   (`orders::arrival`).
3. **AGENT INSERTION greyed.** A greyed tab's words go grey as any button's
   (`screen::lay_out`).
4. **Planets list.** Made anew as the screen opens and for each turn, so from the
   top, then as far as shows the picked planet (`Hud::planets_shown`).
5. **ECONOMICS 2 pixels off.** Measured on the original's pictures, the whole screen
   is 2 pixels further right, not that panel alone: it hangs in the map display at
   (2, 22). `planet_screen::ORIGIN` and the corners of the opened panels.
6. A test for each that fails without its fix; pictures before and after; the
   whole suite with the install; PR; merge on green Windows and Linux.

## Outcome

Done as planned. What is left is in the handoff.
