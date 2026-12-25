# Handoff: SHIP DESIGN's last controls (row 8.7), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (the
main game's hot keys) is
[`docs/handoffs/hot-keys/`](../../handoffs/hot-keys/handoff.md): its "Left" still
stands, and so do the older handoffs it names. SHIP DESIGN's own before this one is
[`docs/handoffs/ship-design-usable/`](../../handoffs/ship-design-usable/handoff.md):
the first line of its "Left" is done.

## What this thread did

Plan: [`docs/plans/ship-design-leftovers.md`](../../plans/ship-design-leftovers.md).
What the original does: `docs/reverse-engineering/ui-layouts.md`, "Ship Design:
stealth, held buttons and the wheel (8.7)".

* The Stealth filter lists what `Design::stealthy()` says. The Stealth box is
  `NewDesign::stealth` (the setting) and `stealth_box` (what is drawn): the
  original lets the two differ after CONFIRM DESIGN.
* `designer::stealth_design` is a person's AUTO-BUILD with the box ticked. It
  gives the design as far as it got. `auto_design`, the computers', is the same
  steps without stealth.
* The WEAPONS counts' arrows repeat while held (`App::move_count`). + and - of
  the parts list do not, in the original either.
* `Hud::design_wheel` asks the boxes in the original's order, covered or not.
* After CONFIRM DESIGN the words on WEAPONS, ENGINES, DEFENSE and SPECIALS are
  grey as their buttons are.
* No order changed its form, so the protocol number and the saves stay.

## Left

* With the Stealth box off, an AUTO-BUILD that cannot finish says "No design
  fits these choices", or takes a smaller hull. The original shows the
  half-made design (`0x5179a0`).
* A drag in a text box, and the names `Shostakovich` and `Tannenbaum`
  (`0x517900`), as before.
