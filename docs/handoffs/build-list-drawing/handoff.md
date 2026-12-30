# Handoff: small drawing faults of the Itemized Build List (row 7.14), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/build-list-drawing.md). Set beside the original on `gs27o.gam`, the three differences noted with
[BUILD ITEM](../build-item-grey/handoff.md) were all the port's; none was the original's too. Mended, drawing only, no
turn rule:

* The lines, their numbers (x 1, x 5, x 10), their arrows and the light bar stand where the original's do.
* A letter the font does not have leaves a gap instead of a crossed box, in every text of the game.
* A Troop Ship's small picture is its hull's. The same goes for ships on MILITARY INFO and in the task force window, whose model
  of a troop ship is its hull's as well.

## Left

* What the older handoffs list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).
* Seen beside it, not looked into: Tax Rates on ECONOMICS at Rosa IV, just loaded, reads 21% in the original and 22% in the port.
* Letters past ASCII are drawn as `#` in the original, not in the port (known, `ui-layouts.md`, "Text sizes").

## Traps

* Two copies of the original on one PC minimise each other: check that no other thread runs one before starting yours.
* An item's line and the lines in its branch are two templates (`Planet_BuildQueueItem`, `Planet_BQItem_Branch`) of different widths.
