# Plan: LOAD GAME's list, GAME MENU's press and the Planets pick over a turn

Row 7.14 of [`project-plan.md`](../project-plan.md): three differences QA saw on build a08ec654. Client only: no
turn rule, order, protocol or save change.

| What | The original | The port |
|---|---|---|
| LOAD GAME: a press of the arrow moves one row there, two in the port | Goes by how many saves are listed. With 29 it moves 29.59 pixels a press (QA's list), with 61 it moves 62.65 | The same. QA's port listed 61: its own saves, the autosaves and the original's. **No fault** |
| LOAD GAME: everything in the panel a pixel lower (found while measuring) | The panel stands on half a pixel (its list at y 221.5) and is cut to the one above | Rounded to the one below |
| GAME MENU's list closes on the press outside it | Yes (`0x44e820`) | Done in PR 747, which is newer than QA's build |
| The Planets screen's picked planet after END TURN | Let go as the next turn's screens open: entering the game's state (`0x4d0280`) ends in `0x4c7d10`, which empties the list and the pick (`0x958ab0`). Going to another screen and back keeps it | Kept |

Measured in a running copy of the original: LOAD GAME with 29, 31 and 61 saves, and the pick read from memory
from the click, through another screen and a turn with a battle, to the next map.

## Steps

1. `Hud::turn_done` lets the picked planet go.
2. `cut_to_pixels`: a save panel that stands on part of a pixel is drawn from the pixel it starts in.
3. Tests with the measured figures; LOAD GAME beside the original's pictures.
4. `ui-layouts.md`, the plan row, the handoff.
