# Handoff: the panels of a watched battle (row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/watched-battle-panels.md). Client only: no turn rule, order, protocol or save change. What the
original does is in "A battle someone watches" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md).

* **A watched battle has the Task Force Commands panel**, nothing greyed, as in the original. Move, Attack,
  Patrol, Halt and Retreat do nothing there, by button or key; General Retreat works until the battle is over.
* **General Retreat** picks the task forces it takes out, and "GENERAL RETREAT!" flashes in red until the first
  of them is away. System ships and those already going are left out. So too in a battle the player controls.
* **The star map's task force box** closes as a turn ends, whether its task forces are still there or not.

## Left

* The panel of the star picked on the map is probably gone after a turn in the original too: `0x450220` makes
  everything anew and does not call `0x56edc0`, which opens it. The port keeps it. Read in the code only.
* In a network game the original shows no health bars to one who only watches (`0x4d85b0`); the port does.
* With a planet and task forces picked in a battle, the original lists the planet first; the port does not.
* GAME MENU's list closes in the original as a button goes down off it (`0x44e820`); over some controls the
  port closes it as the button is let go.

## Traps

* A computer-led side takes a person's retreat already, in the turn and at the host; do not add a rule for it.
