# Handoff: the tab bar's end, LAUNCH and the colour list (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/tab-bar-launch-colours.md). Client only: no turn rule, order, protocol or save change.

* **The bottom tab bar** ends where the frame does in a window of any size. The original's VICTORY tab runs
  past 800 too and its window cuts it, so the port now cuts the whole main screen at 800 by 600.
* **The form of CREATE GAME** shows LAUNCH greyed until CREATE is pressed; then CREATE, CREATE GAME and
  RESUME GAME are greyed. Its heading, and that of SELECTED GAME INFO, stand where the original's do.
* **The colour list** of CHOOSE RACE closes as the button goes down off it.

## Left

* GAME MENU's list closes in the original as a button goes down off it too (`0x44e820`); over a control that
  waits for the release the port closes it as the button is let go. Read in the code only, not tried.
* With a planet and task forces picked in a battle, the original lists the planet first; the port does not.

## Traps

* In the original's code of MULTI-PLAYER SETUP the button CREATE is called `launch` and LAUNCH `startGam`.
* The four pixels past the frame still take a click for VICTORY; nothing is drawn there.
