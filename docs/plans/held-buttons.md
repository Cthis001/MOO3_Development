# Plan: buttons look pressed while the mouse is held on them

Row 7.14 of [`project-plan.md`](../project-plan.md), left open by the new game screens' thread.
Client only: no turn rule, order, protocol or save change.

## What the original does

Read in its code (`0x7336d0`) and seen in a running copy, KLACKON turn 200:

- A button lights under the pointer, shows its pressed frame while the left button is down on it, and
  does its work when the button is let go on it.
- Dragged off it goes back up, dragged back on it is pressed again, with its press sound again. Let go
  off it, it does nothing.
- What lies on a button whose flags have `0x10` moves a pixel right and down with it. Its words keep
  their colour: a shut tab pressed is blue with black words.
- An open tab, a chosen button and a greyed one do not change. Check boxes and radio buttons have no
  pressed frame, but they too act when let go.
- Arrows and drop-downs act at the press, and look pressed too.

## Steps

1. `screen.rs`: a held button beside the lit one, and the pressed frame for each class that has it.
   `Area` says whether a button waits to be let go.
2. `main.rs`: a press on a button that waits is remembered. Letting go on it does the press and the
   release as they were done before, in one go; letting go off it does nothing.
3. These still act at the press: everything while a drop-down's list is open, and what a drag starts
   from (the build queue's entries, the ships in a task force's rings).
4. A battle's command panel the same way.
5. Buttons the pointer did not find (the GAME MENU's list) are noted.
6. `--hold X,Y` pictures a held button without a window.
7. Tests, then the same buttons side by side with the pictures of the original.

## Finish

`ui-layouts.md`, the plan row, the handoff; fmt, clippy, the full suite once.
