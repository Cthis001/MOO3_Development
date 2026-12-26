# Handoff: the smaller panels slide open and shut (row 9.43), 2026-12-25

This file holds only this thread's notes for the next one. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before still
stand for what they list under "Left".

## What this thread did

Plan: [`docs/plans/9.43-sliding-panels.md`](../../plans/9.43-sliding-panels.md).
What the original does:
[`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "Panels that slide
open (9.43)".

* `slide.rs` has one `Drawer` for whatever slides (which panel, how far, one
  shuts before the next opens) and `Aperture` for where a panel behind a tab is
  on its way. The department frames use both.
* These slide now: PLANETARY INFRASTRUCTURE, the military and planetary build
  lists, the planet screen's five headings, Ship Design's four item panels,
  AGENT INSERTION, the game menu, the chat panel, and the trade pane of a
  diplomatic exchange.
* While a panel behind a tab moves, tabs do nothing and the panel takes no press
  or wheel, as in the original. With UI ANIMATION SPEED on Off all is there at
  once, the menu, chat and trade panes too (the original moves those whatever
  the option says).
* AGENT INSERTION's tab shuts it on a second press, and its strut is drawn.
* The panels sound as they open and shut (`aperopen`, `aperclose`,
  `accordrollA`, `accordrollB`).
* The unrest charts are not on any screen the original opens; they belong to
  row 11.1.

## What QA should look at

With UI ANIMATION SPEED on Normal, then on Off:

1. A planet of your own: each of the five headings, open, shut, and one
   straight after another. ECONOMICS, a build list, then ECONOMICS again: the
   list shuts first.
2. VIEW PLANETARY INFRASTRUCTURE, open and shut.
3. Ship Design: WEAPONS, ENGINES, DEFENSES and SPECIALS, one after another,
   CANCEL and CONFIRM.
4. Personnel, Espionage, LIST OF SPIES: AGENT INSERTION with a spy picked.
5. GAME MENU. In a network game, the chat panel by its tab and its key.
6. Foreign Office, DIPLOMACY: a Gift, then another kind of message.
7. Fast double presses on any of them: nothing gets stuck half open.

## Left

* Space combat detail (row 9.43) waits with row 8.1.
* Leaving a department, or its tab, takes away a panel open inside it at once;
  the original slides that shut first.
* What CANCEL and CONFIRM on Ship Design's panels do to the slide was not
  traced to its end; the port slides the panel shut.

`MOO3_SCREEN_AT=0.05` with `--screenshot` pictures the last click's panel that
many seconds on its way.
