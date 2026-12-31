# Plan: does the auto-run empire have fewer people than in the original from turn 80 on? (row 7.4)

In the Easy games with 8 computers (Cluster Small) the player's empire under auto-run seemed to have fewer people in the port from turn 80 on:
13 games of the original against 30 of ours, about 2 spreads ([the thread before](bankruptcies.md)).

## Steps

1. **Is the comparison clean?** Leave out saves that belong to other games (`h3_1` from turn 111, `h3_2` from turn 108), and play 150 more games in the port.
2. **Were the original's games lucky starts?** Play each on in the port from its own turns 1, 20, 40, 60, 80 and 100, eight dice each, and set each against itself.
3. **One turn from every save**: for the player's empire and for the computers, the people of each planet split into growth, arrived, left, settled, lost and
   taken, against the original's next save, over several dice.
4. **No difficulty bonus**: check that Easy's row does nothing for the auto-run empire, in new games and in loaded ones.
5. If a flow differs beyond chance: trace that rule in the original's program and port it behind protocol 134, the old rule kept in `PastRules`. If not, the figures here.
6. Plan row, handoff, one pull request.
