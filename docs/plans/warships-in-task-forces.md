# Plan: do computer empires keep as many warships as in the original? (row 7.4)

In new games with 8 computers the port's computers have fewer warships in task forces than the original's (turn 80: 3.9 against
4.9 an empire; turn 122: 9.4 against 11.4; [the plan before](computer-attacks.md)).

## Steps

1. A measuring test, `crates/moo3-sim/tests/warship_compare.rs`: for every empire and turn its warships by size and mission, in
   reserve, regrouping and in task forces, those new and those gone since the turn before, its production, military money and queues.
2. Split the gap two ways: (a) one turn from each of the original's saves against its next save (same state, so no settings and little
   chance), summed over the 13 games; (b) new games in both, turn by turn, to see what goes apart first.
3. If one flow (built, lost, scrapped, sent out, called home) differs beyond chance, trace that step in the original's program and port it behind
   protocol 118, the old rule kept in `PastRules`. If none does, show what sets the new games apart, or that it is chance.
4. `driver.sh parity`, old saves, plan row, handoff, one pull request.

## Outcome (2026-12-30)

It was rules, three of them, all put right behind `PROTOCOL` 118. None was about how ships are built, scrapped or gathered: those agreed from the start.

1. **The New Orions sent single warships out to explore**, about one in the first five turns, which met the computers' scouts and shot them. The original
   leaves empire 0 out of scouting (`0x659e40`) and of settling (`0x6242e0`): in 13 of its games they never have a scout and know one star.
2. **The New Orions sent Antaran expeditions from turn 1**, some 9 to 12 ships away for good. `0x653f90` returns at once for empire 0; in 1,009 of 1,615 saves
   of the original some empire has one out, the New Orions never.
3. **Computers never sent a scout to an unexplored star across a wormhole.** The original does, and a scout comes through the same turn. In turns 1 to 9 of its
   games 14 scouts did so; the port 0 before and 14.7 now. Fewer stars known meant fewer scouts out, fewer places to defend and fewer forces.

(1) and (2) are `PastRules::orions_explore`, (3) `PastRules::wormholes_unscouted`.

How it was found: new games against new games pointed at the map, wrongly. Playing the original's own turn-1 saves on and *pairing* each game with itself
showed the scouts falling behind from turn 5; then each scout's move in one turn against the next save named the wormhole.

Averages for one computer empire, 13 games of the original against 48 new games of the port (z: how many standard errors apart):

| Turn | Task forces | | z | Warships in them | | z | Stars explored | | z |
|---|---|---|---|---|---|---|---|---|---|
| | original | port | | original | port | | original | port | |
| 30 | 1.07 | 0.96 | -0.7 | 1.25 | 1.19 | -0.3 | 7.62 | 7.13 | -1.1 |
| 80 | 2.78 | 2.37 | -1.6 | 15.77 | 15.34 | -0.3 | 12.38 | 11.88 | -0.4 |
| 120 | 3.65 | 3.45 | -0.5 | 32.04 | 29.70 | -0.7 | 16.40 | 15.72 | -0.3 |

From the original's own first turns (8 dice each) task forces agree at every turn looked at: 2.24 against 2.19 at turn 60, 2.81 against 2.78 at turn 80.

## Left

* Computers hold about a tenth fewer planets in new games from turn 100 on (11.7 against 12.9, z -2.7; 13.4 against 14.5 at 120, z -2.2). Up to turn 80
  they agree, and from the original's first turns too. Not looked into.
* Played on from the original's first turns, computers know about two stars more than there at turns 60 and 80 (z 2.5 to 2.8). New games do not show it.
* The measuring tool is `crates/moo3-sim/tests/warship_compare.rs`.
