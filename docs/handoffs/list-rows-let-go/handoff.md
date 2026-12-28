# Handoff: rows of lists act when let go (row 7.14), 2026-12-27

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/list-rows-let-go.md). Which rows wait and which do not: "Rows of lists" in
[`ui-layouts.md`](../../reverse-engineering/ui-layouts.md). Client only: no turn rule, order, protocol or save
change.

* Each kind of row was held in the running original first. Most work when the button is let go, and nothing
  happens when it is dragged off; the port's now do the same. Planets, FLEETS, the encyclopedia's entries and
  the schools' sliders work at the press in the original, and still do here.
* AGENT INSERTION's bar is dark blue-grey while its box is open.
* A click anywhere on a school's row but its slider picks the school, not only on its name.
* A battle's panel beside the original's: the buttons matched. A drag from the panel to the field now draws a
  selection box, and the box on the right explains the button under the pointer when it has no task force's
  figures to show. A picked planet's picture no longer spills over the panel.
* The GAME MENU's items work as the original's.

## Left

* Still at the press in the port, and not held in the original: the lists of the item panels and of
  task force and formation assembly, the ship rows of FLEETS, the rows of the multiplayer and race
  screens, and the ground battle's. LEADERS, the agents in the field and Council rows had nobody in the save.
* The rows of AGENTS IN THE FIELD and the leaders' lists wait in the port like the other Personnel lists;
  that is a guess.

* With a planet and task forces picked in a battle, the original lists the planet first; the port does not.

## Traps

* The original can lose its picture when another DirectX program starts: run one game at a time, and try again.
* Scripts are in `MOO3_RE/row_buttons`: `probe.py` holds a spot through every stage and prints what changed.
