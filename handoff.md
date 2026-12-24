# Handoff: dragged scroll bar thumbs, and the game menu's clicks (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs before are
`git show 18385fa:handoff.md` (chance after a reload),
`git show d360771:handoff.md` (Escape and the right button on drop-down lists)
and `git show 8fd795e:handoff.md` (the Senate, first screen after a load); what
they and the ones they name left still stands, but for the Senate's thumbs.

## What this thread did

Plan: [`docs/plans/game-menu-and-thumbs.md`](docs/plans/game-menu-and-thumbs.md).
What the original does: `docs/reverse-engineering/ui-layouts.md`, "Game menu".

* "Save Game... hits Quit Game" was a false alarm: every line of GAME MENU does
  what it says over its whole height. No menu code changed.
* A scroll bar's thumb follows the pointer (`thumb.rs`): any bar that works out
  its presses in `screen::bar_step` or the Senate's `Bar::press`. A new list
  gets it by using `bar_step`.
* `--drag X,Y,X,Y` with `--screenshot` drags a thumb too.

Tried with the install on a turn 200 save (`--drag`, 800x600 and 1280x800):
eight bars on the Senate, Fleets, Ship Design and Technology screens follow the
pointer, reach their last row, and do not mind the pointer off their side.

## Not done

* The Planets tab's list ignores its bar: arrows, track and thumb do nothing,
  only the wheel scrolls it. It did so before this work. Its click code
  (`Hud::click`, by `planet_scroll`) needs a branch that calls
  `screen::bar_step`; the thumb then drags by itself.

* The original's menu acts as the button is let go; the port as it is pressed.
* A press held on a bar's track repeats in the original, not in the port.
* The flags' bar on CHOOSE RACE keeps its older drag (the thumb's middle jumps
  to the pointer); lists with no thumb to press (the combat scheduler's) have
  no drag.
* Nobody has dragged a thumb beside the original with a real mouse.
