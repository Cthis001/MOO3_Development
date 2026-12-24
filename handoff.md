# Handoff: Escape and the right button on drop-down lists (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 212a569:handoff.md` (the Planets tab's drop-down lists); what it and the ones
it names, and `git show a49804a:handoff.md` (drop-down lists), list as left or for
the next QA still stands.

## What this thread did

Plan: [`docs/plans/dropdown-escape-right-click.md`](docs/plans/dropdown-escape-right-click.md).
What the original does: `docs/reverse-engineering/ui-layouts.md`, the DDMENUTX
notes. Traced in the exe, not watched in the running game.

* Escape in the game closes the screen with its open list, as the original does
  (`Hud::escape`). It is kept as a fault, row 143 of `docs/original-bugs.md`; the
  screens where the port closed only the list were changed to match.
* A right press opens no drop-down on any screen. With a list open it does
  nothing on the list or its box (`dropdown::holds`) and closes it elsewhere.

## What is next

* In the original a press that closes a list also reaches what is under it; the
  port uses the press up.
* The original's Escape on the planet window presses BACK, which returns to where
  the window was opened from; the port goes to the map.
* Escape with a list open on START NEW GAME, the lobby and the end's HISTORY still
  closes the list first; the original's is not traced there.
* The original's Escape closes Ship Design's item panel before the screen
  (`0x9d9368`); the port closes the screen.
* QA should try both buttons and Escape on a list beside the original.
