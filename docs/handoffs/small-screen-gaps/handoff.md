# Handoff: small screen gaps from QA (row 7.14), 2026-12-24

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

Plan and outcome: [`docs/plans/small-screen-gaps.md`](../../plans/small-screen-gaps.md).
Rules: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "Save and load
lists" and "Lists that scroll by pixels".

* SAVE GAME, LOAD GAME and SAVE DEV PLAN: plain names, own saves first, races
  filled in, nothing picked at first, buttons grey as the original's, a double
  click loads, the screen behind darkened.
* Planets list: its bar works, by whole lines, and never picks a planet.
* Exchange Items: a name of two lines has room for both; the wheel goes as far
  as the original's.
* RECRUIT THIS SPY TYPE is lit on a full training line until it or DELETE
  SELECTED is pressed (original's fault, `original-bugs.md` row 158).
* A new or loaded game opens on its own map.

Checked with the real files on the KLACKON turn 200 save, at 800 by 600: the
panels, Planets, Exchange Items, ESPIONAGE, Victory and Achird I. All of the
client's tests pass with the install.

## False alarms

* Victory OVERVIEW's missing scroll bar, the "Attacks" line and the lit
  POPULATION CHANGES tab: the original's own pictures look as the port does.

## Left

* The SitRep's list is another thread's.
* Loading lists the port's autosaves and the original's; where both have a name
  the original's says "(original)". The original game has only one folder.
* Page Up, Page Down, Up and Down over the Planets list do nothing yet
  (`0x7075a0`). Ship Design, End Game and the Combat Scheduler round a dragged
  thumb to the nearest line where the original rounds down.
* Seen in passing, cause not looked for: LOAD GAME and LOAD DEV PLAN show a black
  tick at the foot of the list's left edge (x 107 to 115, y 389 at 800 by 600);
  the slanted edges of the planet screen's UNREST and POPULATION CHANGES tabs
  start 10 and 25 pixels too far left and cut through the S of CHANGES.
* Opening ESPIONAGE from the LEADERS tab may grey RECRUIT at once in the
  original (read from the code); QA saw it lit, so the port lights it.
