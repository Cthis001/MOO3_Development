# Plan: "GENERAL RETREAT!" pulses from the click

Row 8.1 of [`project-plan.md`](../project-plan.md), after [the big words](battle-words-pulse.md): QA filmed build 97f82d0d.
Client only: no turn rule, order, protocol or save change.

| What QA saw | Why |
|---|---|
| The words at full brightness for the first 1.2 seconds, then pulsing | The window stood still while the turn was played again with the retreat |
| The words 600 wide, not 718 | No fault: a 1280x800 window made 800x600 for comparing squeezes the words' 723 to 602 across and leaves their height (measured) |

## Steps

1. Play the turn again on its own thread for the general retreat (as END TURN does). The battle holds its moment until
   the new outcome is in; the words go on pulsing. A press or key meanwhile waits for it first, as before.
2. Tests: the turn played again on its thread is the same as one played here; two orders in a row; the held battle.
3. Pictures in a running window at 1280x800 and at 800x600, measured.
