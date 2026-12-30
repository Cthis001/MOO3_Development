# Plan: what builds up to fewer computer planets by turn 100 (row 7.4)

New games hold 11.7 planets a computer empire at turn 100 against the original's 12.9, though single turns played from the original's
saves agree within chance ([the plan before](planets-from-turn-100.md)).

## Steps

1. **Play on for 5, 10 and 20 turns** from the original's saves of turns 1 to 100 (every tenth), several dice each, and set each empire
   against the original's save of the same turn: planets, people, money, colony ships ordered and sent, planets known and free. The figure
   that falls behind first, and the span of turns where it does, say where to look.
2. **Is 12.9 itself firm?** It rests on 10 games. Play more games in the original and compare again.
3. Trace the step named by 1 in the original's program and port it behind protocol 126, the old rule kept in `PastRules`. If nothing
   differs beyond chance, say so with the figures and stop.
4. Before merging a rule: `driver.sh parity`, the client's `planet_screen` tests, old saves (those in `MOO3_RE/revolt90/saves` among
   them), lines in `past-battles.txt` and `past-ruins.txt`. Then plan row, handoff, one pull request.

## Outcome (2026-12-30)

Three more rules of how computers pick planets for their colony ships differed and are now the original's (protocol 126). They do not change
how many planets the computers hold. Most of the gap was which games had been compared.

1. **When an empire may settle.** It waits one more turn after its last neighbouring star is explored ([ai.md](../reverse-engineering/ai.md), "When
   it may settle"). Our first colony ships left a turn early in turns 4 to 8.
2. **Colonies at stars it has not explored.** A planet beside one is worth less when the empire has met the empire whose number is the colony's
   place in that star's list, an [original bug](../original-bugs.md).
3. **The people aboard.** A colony ship weighs planets for the people it carries, not for the empire's own race.

How well the port's odds fit what the original picked (1,114 picks of single ships; picks the port could not have drawn):

| Picks | Before | With rule 2 | With rules 2 and 3 |
|---|---|---|---|
| Ships with another people aboard (53) | 20 | 19 | 1 |
| Ships with the empire's own people (1,061) | 45 | 25 | 25 |

Planets a computer empire holds, all with 8 computers in the small cluster:

| Games | Turn | Original | Port |
|---|---|---|---|
| Easy, new games (10 of the original, 48 of the port) | 100 | 12.9 | 11.7 before, 11.4 with the three rules |
| Easy, the original's own turn 1 played on (4 dice) | 100 | 12.9 | 12.5 (z -2.5) |
| The same (7 games) | 119 | 14.4 | 14.2 (z -1.0) |
| **Hard, new games (22 of the original, never compared before; 48 of the port)** | 80 | 12.4 | **12.2 (z -0.5)** |
| Hard, the original's own turn 1 played on (2 dice) | 80 | 12.4 | 0.6 fewer in the same games (z -2.8) |

* In the Hard games people, production and money agree as well (119 against 121, 61,400 against 62,500, 7,070 against 7,200 at turn 80).
* About 1.1 of the 1.5 planets missing at Easy go away when the port starts from the original's galaxies. Galaxies and home stars are alike in both
  (36 of the original's first turns, 200 of the port's: planets, regions, lanes, neighbours), so those ten games had lucky starts.
* What is left is 0.4 to 0.6 of a planet an empire, 3 to 5%, when the port plays on from the original's first turn. No single step shows it: in
  one turn from each save, settled planets grow into colonies as often, as many are lost, and with the three rules 1,464
  planets are gained against the original's 1,457.

## Left

* That 3 to 5%. It is worth another look only with a new lead: one turn shows nothing beyond chance.
* The Hard games end at turn 81, so nothing but the ten Easy games speaks for the turns after.
* Computers played on from turn 1 have about a tenth more warships from turn 80 on (60 against 55 at turn 100, z +2.2), though one turn agrees.
* 25 of 1,061 picks of ships with their own people still do not fit; they are mostly passed-over planets that are by far the best.
