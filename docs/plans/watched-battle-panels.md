# Plan: the panels of a watched battle, and the task force box after a turn

Row 8.1 of [`project-plan.md`](../project-plan.md): two differences QA saw on builds d1100ee9 and 4ae1cd87.
Client only: a retreat ordered in a battle someone watches already works in the turn and over the network, so no
turn rule, order, protocol or save changes.

| What | The original | The port |
|---|---|---|
| The command panel in a watched battle | The same panel as for one who controls, nothing greyed. The five orders and their keys do nothing (`+0x29 & 3` is 1); General Retreat (`0x4d7550`) looks only at whether the battle is over, so it works | No panel at all |
| General Retreat | Picks the player's task forces that can go and are not going, says "GENERAL RETREAT!" in flashing red until the first is away, and takes them out | Took them out, without picking them or the words |
| The task force box | The star map is made anew after each turn (`0x450220`), with no box | Stayed open over the turn, empty when its task forces were gone |

## Steps

1. Show the panel to whoever is in the battle; let only General Retreat through for one who watches.
2. General Retreat picks its task forces, and the words show until one is away or the battle's end has its own.
3. Close the task force box as a turn is done.
4. Tests: the panel and orders of a watched battle, the words, the box, and in `moo3-sim` a retreat on a side
   the computer leads.
5. Look at it in a running window; correct `combat-and-columns.md` and `ui-layouts.md`, the plan row, the handoff.
