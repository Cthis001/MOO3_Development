# Handoff: the hints of the budget sliders (row 9.21), 2026-12-31

## What this thread did

[Plan and findings](../../plans/finance-slider-hints.md). Display only: no rule of
the turn, no `PROTOCOL`.

* **BUDGET's four sliders show their hints**, on the bar and both its arrows. The
  game sets them as the tab opens (`0x421810`); the layout's own hook is empty.
* **Parts of a layout drawn by themselves have their help**
  (`screen::lay_out_rect`): the sliders' rows, GAME MENU's list, the chat panel,
  the relation rows of the foreign office's info box.
* **A hint of four lines or more has the original's height**; it was 3 to 7 pixels too tall.
* **Every other place where the game sets a hint is listed** in
  [ui-layouts.md](../../reverse-engineering/ui-layouts.md), "Help text".

## Left, as leads

* Four kinds of control whose hint the game sets have none in the port yet: the
  kinds of a diplomatic message and the answers to one (`0x432460`, `0x434370`),
  a Senate bill's vote (`0x438f20`), a planet's specials (`0x4ca660`) and the
  items of a ship design (`0x514310`). `View::helps` takes a key for each but
  the last, which shows words instead.
* The hints of GAME MENU, the chat panel and the foreign office's info box were not
  set beside pictures of the original.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A hint that is missing may be an empty `SRMOVRTX` hook: look for who writes
  `+0x50` of it, not only in the layout.
