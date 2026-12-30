# Plan: what the Econ AI spends beside a level set by hand (row 9.8)

QA, `qaB_raas_t5.gam` just loaded, Lesath IV: Normal Economic Development 17% in the original, 12% in the port, on every load, with the
same queue, areas, people and tax.

1. Load it in the port with many dice: does any give 17%?
2. If none does, log the spending split (`0x64c910`) of the running original as it loads the save, beside the port's inputs.
3. Fix what differs with the old rule kept (`PastRules`), protocol 106. If it is chance, change only the notes.
4. The other colonies of QA's table that differ: chance or not?
5. Tests, parity floors, notes, handoff, merge on green.

## Outcome (2026-12-29)

A rule. 400 dice all give 12% in the port. The save holds a military order of the person's: 155 thousandths, weight 6. The two
splits, logged:

| | Original | Port before |
|---|---|---|
| Queue costs, weights, the order's band | same | same |
| Clean-up of the ordered 213 AU | 91 | 201 |
| Left to split (`S`) | 562 | 452 |
| Military, development, research (AU) | 158, 233, 35 | 158, 170, 35 |

Slot 128 (`0x6a0780`) takes the clean-up of what the ordered money *builds* (slot 190, `0x69a2b0`, through slot 363), and a queue's
clean-up is paid out of the queue's own money. The port took it for all the money.

QA's other three, with other dice in the port (the original's figures among them, exactly):

| Colony | Original | Dice that give it |
|---|---|---|
| Evon, turn 5 | 72 points | 20 of 60 |
| Deanton IV, turn 100 | 345 points | 16 of 60 |
| Nommo, turn 1 | development 8%, research 34%, 50 points | 81 of 100 |
