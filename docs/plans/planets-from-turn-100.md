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
3. If one flow differs beyond chance, trace that step in the original's program and port it behind protocol 120, the old rule kept in
   `PastRules`. If none does, show that it is chance, with the figures.
4. `driver.sh parity`, the client's `planet_screen` tests, old saves, plan row, handoff, one pull request.
