# Plan: who the military grants help on turn 101 (QA, `mid100`)

Lead from [the treasury's leap on turn 108](turn-108-treasury.md): on turn 101 of QA's game the military grants finish a space base at
Urna III in the port, and leave it in the original, where SWLEMMod at Urna V is finished instead.

## Plan

1. Play the turn with many dice in the port, and in the original.
2. Compare the original's code (`0x633990`, `0x69be90`, `0x665470`) with `military_grants::spend`.
3. If a rule differs, fix it (protocol 113). If not, record it and change nothing.

## Outcome (2026-12-29): chance, no rule changed

The original does both. Its turn 101 was played 13 times from QA's save, once with the saved dice (which gives QA's result again) and 12
times with others; the port 60 times.

| Finished on turn 101 | Original, 13 | Port, 60 |
|---|---|---|
| The space base at Urna III | 7 | 30 |
| SWLEMMod at Urna V | 2 | 12 |
| Neither | 4 | 18 |
| Both | 0 | 0 |
| The planetary shield at Urna IV | 7 | 34 |
| The troop carrier at Tali VI | 6 | 32 |
| The mobilization center at Deanton IV | 7 | 38 |

What an unfinished building reaches is the same too: the space base stays at 244 or 245 of 315 when nothing helps it, SWLEMMod at 289 of 530.

Two draws decide it, and the port has both:

* As the turn opens the viceroys queue by dice. That changes what the planets spend themselves and what the queues hold.
* In each price tier the grants help the planets whose first item they can finish, or which has had five turns' work, in a random order
  until the money is gone (1,332 AU here). A space base five turns in work is in that draw, not ahead of it.

The code was read again beside the port and follows it step by step.

**Why it looked like a rule:** the tries before this one changed the dice only after the save was loaded. The viceroys had drawn by then, so
every try had the same queues and the port finished the space base each time (12 of 12 again here).
