# An orbital station's details on Military Info (row 7.14)

## Question

QA, build af87294, the KLACKON save of turn 200, Voross III, MILITARY INFO,
SPACE, OrbCruIF209: the original shows Style "Cruiser" and Speed 168, the port
"Orbital" and 0. On the same screen the original's three PLANETARY BASES
paragraphs run over each other and the port's do not, and in the star system's
list of forces the original has white frames round the pictures and the port none.

## Steps

1. Trace where the original's panel takes Style and Speed from.
2. Check whether the port keeps the wrong class or speed, or only shows it, and
   the other screens that show an orbital's details.
3. Find out whether the overlap is the original's own. If so, keep it and list it
   in [`original-bugs.md`](../original-bugs.md).
4. Find what draws the white frames.
5. Fix, test, and compare pictures before and after, also on other screens that
   the same drawing code reaches.

A battle rule that differs is noted, not changed.

## Outcome (2026-12-25)

* **Style and Speed** (`0x57aca0`): the word for the hull's size and the speed
  inside a system. The port showed the kind of hull and the speed between stars.
  Fixed for every ship picked there. Only the display was wrong: the design keeps
  its size and speed, and the battle takes its speed from the same total.
* **Other screens**: the build list's text and SHIP TASK FORCE already use the
  hull's size. The star system's FORCES shows neither figure.
* **The overlap is the original's own** (bug 180): it draws every line of such a
  text and has no limit at the rect's foot. The port cut them; it no longer does.
* **The white frames** are a tile the layout lists after the pictures. The port
  drew all tiles first, so the pictures covered it.
* Pictures of 18 screens before and after (800 by 600, the KLACKON save) differ
  only on MILITARY INFO, the star system's FORCES and FINANCE, whose Budget
  picture has the same sort of frame.
