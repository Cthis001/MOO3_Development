# Handoff: AUTO-BUILD starts from the size picked (part of row 8.7), 2026-12-28

## What this thread did

[Plan](../../plans/auto-build-size-picked.md). Client only: no turn rule, order, protocol or save change.

* **AUTO-BUILD starts from the size last picked by hand.** Before, once it had moved a colony ship up to a hull that
  fits (bug 185, cthis's choice), the size box stayed there and the next mission came out on the larger hull too.
  `NewDesign::moved` remembers the size it moved up from, also through CONFIRM DESIGN.
* A size picked in the box, the same one too, is kept.
* The thread's first part is in [the speed of AUTO-BUILD's colony ships](../../handoffs/auto-build-speed/handoff.md).

## Left

* Not looked at in a running window: tested through the panel's own clicks on a real new game.
* Opening the tab anew starts from the last design's size, as the original does. After a colony ship that was moved up,
  that is the larger hull.
