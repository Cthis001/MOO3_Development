# Handoff: TURN over the Game Menu, and the map after a turn (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/turn-over-game-menu.md). Client only: no turn rule, order, protocol or save change.

* **A button works with GAME MENU's list open.** The list closes as the button goes down off it, and TURN, SITREP,
  ENCYCLOPEDIA, the tabs and whatever is on the screen below do their work as well. GAME MENU itself is off.
* **A turn ends on the map.** The system view, a department, the planet screen, the encyclopedia and the picked
  star's panel close as the turn is ended. During auto-run they stay, so a person can watch.
* **A special that has lost its name** (an event's, once found) has no line in REGIONS AND STRUCTURES.
* **OTHER FORCES** is lit by another empire's task forces and ships only, not by its planets.
* **FORCES** opens on MY FORCES from the top with nothing picked; the system view's banks are always short ("9.1k AU").

## Left

* In a network game the original shows no health bars to one who only watches (`0x4d85b0`); the port does.
* With a planet and task forces picked in a battle, the original lists the planet first; the port does not.
* A new task force shows in FORCES at once in the port, in the original once the tab is opened again; and
  DELETE GAME is greyed for the original's saves. Both left as they are.

## Traps

* `MOO3_RE/qab63` has the scripts that drive both games through these screens (`orig.py`, `port.py`, `a1.py` to
  `a4.py`, `q1.py` to `q4.py`). A double click in a debug build must be posted without a wait between the presses.
* `Hud::end_turn`, which plays `--turns` for pictures, does not go back to the map, so `--open` still works with it.
