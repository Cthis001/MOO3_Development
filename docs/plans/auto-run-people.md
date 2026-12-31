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

## Outcome (2026-12-30)

**It is chance: the original's 13 games had lucky starts.** No rule was changed.

**The gap as first measured** (new games in both; mean people of the player's empire, with the saves of other games left out). "Rank" is the chance that a game
of the original is above one of ours, z its distance from 0.50 in standard errors.

| Turn | Original | Port, 30 games and 25 more | Rank |
|---|---|---|---|
| 20 | 16 | 15 | 0.53 (z 0.4) |
| 40 | 39 | 32 | 0.65 (1.7) |
| 80 | 102 (13 games) | 84 | 0.66 (1.8) |
| 100 | 156 (10) | 112 | 0.70 (2.0) |
| 120 | 242 (7) | 144 | 0.79 (2.4) |

It begins by turn 40, and most of it there is natives: in 4 of the 13 games planets with 8 to 14 people each had joined the player by then,
in 4 of the 30 port games.

**The same games in the port.** Each of the original's games played on from its own saves, six dice each, set against itself:

| From turn | At turn | Games | People: original, port | Planets: original, port |
|---|---|---|---|---|
| 1 | 20 | 13 | 16, 17 (z -0.6) | 3, 3 (-0.7) |
| 1 | 40 | 13 | 39, 38 (0.4) | 5, 5 (-0.3) |
| 1 | 80 | 13 | 102, 102 (0.1) | 10, 9 (2.0) |
| 1 | 100 | 10 | 156, 145 (1.1) | 12, 11 (1.7) |
| 1 | 120 | 7 | 242, 210 (1.4) | 18, 15 (2.7) |
| 80 | 100 | 10 | 156, 155 (0.6) | 12, 12 (0.1) |
| 80 | 120 | 7 | 242, 231 (1.4) | 18, 17 (1.8) |
| 80 | 140 | 5 | 323, 315 (0.9) | 22, 21 (0.3) |
| 100 | 140 | 5 | 323, 333 (-1.3) | 22, 22 (-1.0) |

So with the original's galaxies the port gets the original's people at turn 80, a quarter more than in new ones. The later turns lean on two games
(`h3_6`, `h2_2`) that went better than any of their six repeats.

**One turn from every save**, three dice each; sums over all turns of the 13 games:

| | Player's empire (1,545 turns): original, port | Computers (12,360): original, port |
|---|---|---|
| Grown | 2,531, 2,525 (z 1.1) | 17,115, 17,081 (2.7) |
| Arrived | 1,468, 1,465 (0.4) | 8,615, 8,596 (1.2) |
| Left | 1,516, 1,516 (0.0) | 8,882, 8,858 (1.7) |
| On planets settled that turn | 378, 384 (-0.3) | 2,365, 2,282 (1.5) |
| On planets lost | 9, 7 (1.1) | 68, 79 (-1.6) |
| Other losses on planets kept (bombs, hunger, unrest) | 100, 118 (1.0) | 460, 438 (-1.1) |

Growth, migration, settling, losses, food and unrest are all in these, and for the player's empire none is off
beyond chance. The computers grow 0.2% less a turn in the port (z 2.7), far from enough for a gap of this size.

**No difficulty bonus.** The Easy row of `DifficultyModifiers` gives nothing to anybody, and an empire under auto-run is left out of the table at every
difficulty, whether the game was begun in the port or loaded from an original save.

**A fault of the measuring tools.** `played_on` loaded a save as a person's game and then gave the empire to the computer. The person's turn had opened by then,
and on turn 1 the computer scrapped three of its six first ships and founded nothing for 25 turns. `GameState::from_original_auto_run`
now loads it as the computer's from the start. The client was never affected: it hands an empire over by orders.

**Not settled here.** The computers' empires together hold 98 planets at turn 100 against 103 when played on from turn 1 (z 2.6), as
[found before](planets-build-up.md), but 103 against 103 from turn 80 on. Their gross product after one turn is 0.08% lower in the port (z 5.1, far too little to see). It is not
a small difference everywhere: turns that agree to 1% even out, and the rest comes from single turns where one empire makes 3 to 10% more in the original than
with any of the three dice (`h1_5` turn 132 empire 2, `h3_3` turn 117 empire 6, `h1_5` turn 103 empire 6), against fewer the other way.

The tool is `crates/moo3-sim/tests/people_compare.rs`; the tables are in `MOO3_RE/people135` (`final/one.tsv` for single turns, `final/on1.tsv`, `on80.tsv` and `on100.tsv` for games played on).
