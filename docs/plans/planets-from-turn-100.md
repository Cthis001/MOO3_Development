# Plan: do computer empires hold as many planets as in the original? (row 7.4)

In new games with 8 computers the port's computers hold as many planets as the original's up to turn 80, and about a tenth fewer
from turn 90 on (turn 100: 11.7 against 12.9 an empire, 48 games against 10; [the plan before](warships-in-task-forces.md)).
The nine original games that go on past turn 120 hold no more planets at turn 80 than the rest, so it is not which games were long.

## Steps

1. A measuring test, `crates/moo3-sim/tests/planet_compare.rs`: for every empire and turn the planets it gained (at a star of its
   own or a new one, by ship or by people who moved there, from another empire) and lost (to nobody, to another empire), with its
   colony ships, those ordered, and the free planets it knows.
2. Split the gap: (a) one turn from each of the original's saves against its next save, over several dice; (b) new games in both; (c) the
   original's saves of turns 1 and 60 to 80 played on, each game set against itself.
3. If one flow differs beyond chance, trace that step in the original's program and port it behind protocol 123, the old rule kept in
   `PastRules`. If none does, show that it is chance, with the figures.
4. `driver.sh parity`, the client's `planet_screen` tests, old saves, plan row, handoff, one pull request.

## Outcome (2026-12-30)

Four rules differed and are now the original's, all under protocol 123. They do not close the gap: it is not explained in full.

1. **Lost forces keep nobody off.** A task force wiped out in the turn's battle kept other empires' colony ships from landing at its
   star that turn. In the original it does not: 32 of 34 such landings in the 13 games agree, whichever empire comes first.
2. **Farms by the people of the region.** Whether a region may farm goes by the climate for the people who live there, not for the
   planet's owner. The port dropped farms from the queue of planets with natives.
3. **A landed colony ship blockades nobody after it.** Each empire's turn is worked out whole, in order. A colony ship that lands is
   gone before the next empire's planets count who blockades them; in the port it still stood there, and young colonies starved.
4. **Which stars are inside an empire** for the worth of a planet to a colony ship: those whose lanes are all known *and* enclosed by its
   systems. The port asked only for known. Of the original's picks 28 of 538 now fall outside what the port could draw, 58 of 532 before.

| Computer empires, mean | Original | Before | With the four rules |
|---|---|---|---|
| Planets gained in one turn from every save (12,360 empire turns) | 1,942 | 1,869 | 1,912 (z -1.9) |
| Planets lost to nobody, the same turns | 168 | | 169 |
| Turn 100, 48 new games | 12.9 | 11.7 | 11.7 (z -2.7) |
| Turn 119, 48 new games | 14.4 | | 13.4 (z -2.0) |
| Turn 100, the original's games played on from turn 1, 8 dice | 12.9 | | 12.3 (z -2.8) |
| Turn 119, the same | 14.4 | | 13.8 (z -2.4) |

11 of the landings the port missed came from the comparison: how often a task force has failed to land (`+0x6c`) is not in a save, so one that
stood at a taken planet tried it once more. `one_turn` now counts that failure. The figure before the rules (1,869) was measured without this.

Looked at and the same in both, or chance: growth of a region's people; the 2% by which people differ where a ship joins an outpost
(108 landings one way, 110 the other); which planets are on the list of wanted ones; planets lost.

## Left

* Single turns agree to 1.6%, which chance could give, but games played on still end about half a planet short an empire at turn 100. Small
  shortages may add up, or something builds up over turns that one turn does not show. First places to look: the gains at stars where the empire had
  no planet (379 against 390, z -2.7), and the free planets it knows (22.8 against 17.6 at turn 100, so ours leave more unsettled).
* People found by a scout's first visit (1.7 units) make the planet a colony the same turn in the original, a turn later in the port (`h3_3` turn 4,
  `h2_1` turn 6).
* 28 of 538 picks still do not fit. Not tried: a neighbouring system the empire has not explored also counts for the × 0.6
  when it has contact with the empire of that place in the system's list (`ai.md`).
