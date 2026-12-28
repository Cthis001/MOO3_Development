# Handoff: buttons look pressed while held (row 7.14), 2026-12-27

Status lives in [`docs/project-plan.md`](../../project-plan.md).
Plan: [`docs/plans/held-buttons.md`](../../plans/held-buttons.md).
Rule: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "How a button looks while held".
Client only: no turn rule, order, protocol or save change.

## What this thread did

* **The look.** With the left button down on it, a button shows its pressed frame, and its words go a
  pixel right and down where the original's do. Dragged off it goes up, dragged back it is pressed again
  with its sound. Arrows, headings and drop-downs light under the pointer too, as there.
* **The work.** Buttons, tabs, headings, check boxes and radio buttons now do their work when let go,
  not when pressed, and nothing when let go elsewhere. Arrows and drop-downs still work at the press.
* **A battle's command panel** lights and presses its buttons as well.
* **`--hold X,Y`** pictures a held button without a window, as `--hover` does a lit one.

## What was seen, and what was only read

Side by side with the original at KLACKON turn 200, six stages each (up, lit, down, off, back, let go
off): the notes' CLOSE, VICTORY's CLOSE, tabs open and shut, the bottom bar, TURN, GAME MENU, SITREP,
ENCYCLOPEDIA, a drop-down, the research and spending arrows, a scroll arrow, a lock, WEAPONS,
AUTO-BUILD, a check box, a radio button, Scale Y-axis.

Held in the port's window but not in the original's: the GAME MENU's items and a battle's panel. They
are of the same classes.

No oddity of the original turned up that `original-bugs.md` lacks.

## Left

* Rows of lists that are buttons in the original (`txtFleet`, `Person_Rect` and the like) and Finance's
  policy lines still act at the press. The pointer does not find them in the port. To add one, note its
  areas where it is drawn, as `school_lines` does, and look at the original first.
* A battle's command panel has help texts in its layout (`HTSCHALT` and the like). The port shows no help
  box in a battle, as before; what the original does was not looked at.
* A few words are still a pixel off sideways, from the thread before.

## Traps

* Scripts that post a click must move the pointer first: letting go counts where the pointer last was.
* Hold buttons in one window at a time. With three open at once, some missed the pointer.
