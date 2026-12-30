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
