# Handoff: gaps from QA copy B's controls pass (row 7.14), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (SHIP
DESIGN's last controls) is in
[`docs/handoffs/ship-design-leftovers/`](../ship-design-leftovers/handoff.md) (and
[`victory-held-arrows`](../victory-held-arrows/handoff.md)): its
"Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan, causes and how each was checked:
[`docs/plans/controls-pass-b.md`](../../plans/controls-pass-b.md). Client only: no
turn rule, order, protocol or save change.

* All twenty items are fixed, but the second half of item 17 was left as it is.
* The right button only shows help, but where the original uses it ("What the
  right button does" in
  [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md)). The port's own right
  clicks are gone: closing the Planets list on a star, migration and bombardment
  on the star system screen, sending task forces on the map.
* Department screens moved 1 to 2 pixels left and up, to where cthis's
  screenshots have them.
* PR 591: `held::cover_rect` covers only the panel's own place, so held arrows go
  on under BACK's strip, a planet panel no longer covers its own controls, and the SitRep sits 2 pixels further right.

## Left

* Does a load in the same run set Finance, Empire and Victory to their first tabs
  in the original? QA saw it; the code does not show it. In the original: open
  Finance's LEDGER, load a game, open Finance.
* Do BACK and the arrows take clicks over an open side panel in the original? They
  do in the port.
* A right press ends a held arrow in the port (PR 590); whether it does in the
  original is not read. A right click on the Military Budget bar shows no help;
  the original not looked at.
* ENVIRONMENT's "View Specific to" lists 20 species in the original, 8 in the
  port. A fleet dragged with the left button onto a star is sent there in the
  original (`0x49de40`), not in the port.
