# Plan: TURN over the Game Menu, the map after a turn, and four smaller differences

Row 7.14 of [`project-plan.md`](../project-plan.md): what QA saw on build 4ae1cd87 (copy B, KLACKON turn 200 on).
Client only: no turn rule, order, protocol or save change.

| What | The original | The port |
|---|---|---|
| A press off GAME MENU's open list | Closes the list as the button goes down (`0x44e820`), and the control under it works too. GAME MENU is off meanwhile (`0x44e8d0`); the strip under the items closes the list | Only closed the list |
| Ending a turn | Lets go of every screen (`0x44f920`) and makes the main screen anew: the map, with no star picked | Kept the system view, the star's panel and, without news, a department |
| REGIONS AND STRUCTURES | A special with no name has no line (`0x5815e0`). An event's loses it when found | Drew an icon with no words (Tarsin III) |
| OTHER FORCES | Lit by another empire's task forces or ships at the star (`0x58b6e0`) | Lit by its planets too |
| FORCES opened again | Laid anew: MY FORCES, from the top, none picked | Kept the tab, the place and the pick |
| The system view's STARTING and ENDING BANK | Always short (`0x576ac0` called with 1): 9.1k AU | Short from 10,000 AU on, as on the planet screen |

The first two were also watched in a running copy of the original: the menu with SITREP's filters, ENCYCLOPEDIA,
TECHNOLOGY and TURN under the press, and a turn ended from PERSONNEL and with Voross picked.

## Steps

1. `Hud::close_menu` as the button goes down; `Hud::click` goes on to what is under it.
2. `Hud::back_to_map` in `App::end_turn`, but not during auto-run.
3. The other four, each where it is drawn.
4. Tests for each; the running port beside the original; `ui-layouts.md`, the plan row, the handoff.
