# Handoff: the last lists act when let go (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/last-rows-let-go.md). Which rows wait and which do not: "Rows of lists" in
[`ui-layouts.md`](../../reverse-engineering/ui-layouts.md). Client only: no turn rule, order, protocol or save
change.

* Race cards, flags, colours, race picks, the ship SPECIALS, SHIP INVENTORY, the rings (Core, Escort, Picket),
  GROUND FORCES' units, the games of MULTI-PLAYER SETUP and a ground battle's units now act when the button is
  let go. Dragged off first, nothing happens. The first of them were seen in the original (QA and here), the
  others are read from its code.
* A ship of the rings that is pressed and moved is dragged, not picked. Let go over nothing, the ship picked
  before is no longer marked: QA saw that in the original, and its code does it (`0x4dfcb0`).
* Dragging a ship between the rings was broken since the buttons wait (PR 721); it works again.
* The arrows of the list of games in MULTI-PLAYER SETUP did nothing; they scroll now.
* FLEETS' rows, both lists, act at the press as before, in the port before and after PR 725.

## Left

* A race's card takes the picked card's colour while the button is down on it, in the original too, though QA
  read it as no change. The port already did so.
* With the colour list open, the original closes it as the button goes down elsewhere (`0x425550`), the port as
  it is let go on what is there.
* With a planet and task forces picked in a battle, the original lists the planet first; the port does not.

## Traps

* What a drag starts from must be told of the press itself (`Hud::ship_press`): a click comes only as the
  button is let go.
* Scripts are in `MOO3_RE/row_buttons`: `t3.py` the rings, `t5.py` SPECIALS and FLEETS, `t7.py` to `t10.py` the
  screens before a game. `port_how.py start` with `HOW=--menu SAVE=-` opens the main menu.
