# Plan: the big words over a space battle

Row 8.1 of [`project-plan.md`](../project-plan.md): QA filmed "GENERAL RETREAT!" in both games on build 1be81305.
Drawing only: no turn rule, order, protocol or save changes.

| What | The original | The port |
|---|---|---|
| GENERAL RETREAT! | One line, wider than its rect: the layout `results` has no word wrap (`0x200`). It pulses (`0x72b960`, text flag `0x1000`): a tenth of its opacity every 0.05 seconds, from 1 to a quarter and back, 0.8 seconds in all. There at once | Two lines, half a second on and half a second off, seen only once the turn was played again |
| VICTORY!, DEFEAT!, DRAW, DRAW TIME OUT | `0x544d10` turns the pulse off (`+0x8c` with 0), so steady. TIME OUT stands under DRAW by the string's own `/p` | The same |
| The countdown's last ten seconds | Red, and the same pulse from 10 on, off again at 0 (`0x4d9f00`) | Red, half a second on and off |

## Steps

1. Give the words and the countdown the pulse the treasury already has (`main_screen::pulse`); keep the words on one line.
2. Draw the general retreat's words before the turn is played again with it.
3. Tests for the opacity over time, the single line and the steady words at the end.
4. Compare pictures of the client with QA's frames of the original.
5. Correct `combat-and-columns.md`, the plan row and the handoff.
