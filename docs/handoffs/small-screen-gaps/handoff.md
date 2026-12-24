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

CHECKED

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
* Opening ESPIONAGE from the LEADERS tab may grey RECRUIT at once in the
  original (read from the code); QA saw it lit, so the port lights it.
