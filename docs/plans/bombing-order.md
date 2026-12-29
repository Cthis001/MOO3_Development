# Plan: the order computers bomb a system's planets in (row 9.99)

At Achird, in QA's `qaB70_empty_planet_t221.gam`, the original bombs planets I, IV, III, then II and VI, nearly the same in every
game; the port I, VI, III, II, IV.

1. Play one turn in the port from each save of the original's 19 replays, and compare the planets struck, star by star.
2. Read the target choice (`0x636880`), what it reads and its draw (`0x4201c0`, `0x420760`) again beside the port's.
3. Try each difference against those saves, then fix the port with the old rule kept (`PastRules`), protocol 101.
4. Tests, parity floors, notes, handoff, merge on green.

## Outcome (2026-12-29)

A rule, not chance. The dice are the original's own already (seeded with turn, star and empires), so any wrong figure shows as
another planet. Turns of the replays at Achird where the port bombs the same planet, of 109:

| Rules | Same |
|---|---|
| Protocol 99 | 52 |
| Orbital ships guard only their own planet | 70 |
| and a planet is worth what its last turn left it | 86 |
| and the draw squares in 32 bits (bug 221) | 109 |

* In the original's long game (turns 30 to 100) 70 stars and turns of 104 match, 68 before; the two gained are Merak's.
* The worth the port keeps against the one in the original's next save, 10,611 planets: 6,304 equal, 9,584 within 10.
