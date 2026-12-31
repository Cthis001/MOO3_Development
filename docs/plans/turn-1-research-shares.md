# Plan: do the research shares of turn 1 spread wider than in the original? (row 7.4)

QA compared the six schools' shares on the Technology screen on turn 1 (build 5f9b51e5), four new games of each. The original's lay between 15 and 19, three of the port's four had a
share of 11, 12, 20 or 21. Both games roll them; the question is only whether they spread as far.

## Steps

1. **Count.** The shares in the original's saves of many new games against as many in the port, players and computers apart.
2. If they differ: trace the turn 1 split in the original (`0x6577a0`), port it behind protocol 139. If not: the figures here, no rule changed.
3. Whether the Antaran field's part goes where the original's does (protocol 136).
4. Plan row, handoff, one pull request.

## Outcome (2026-12-31)

**It is chance. No rule and no code changed.**

**Where to look.** The original's turn 1 save is written before the advisers' orders and holds the even start (17, 17, 17, 17, 16, 16) for all 1,930 empires read. The save of turn 2 holds
turn 1's shares. The port was read at the same point: 6,000 new games in three galaxies.

| After turn 1, original / port | Empires | Highest less lowest share | A share of 12 or less | A share of 21 or more |
|---|---|---|---|---|
| Players | 97 / 6,000 | 6.1 / 5.5 (z +2.1) | 34% / 32% | 13% / 14% |
| Computers | 601 / 18,000 | 5.2 / 5.4 (z -2.1) | 27% / 29% | 11% / 14% |
| New Orions | 97 / 6,000 | 5.1 / 5.2 (z -0.7) | 25% / 29% | 11% / 12% |
| All | 795 / 30,000 | 5.3 / 5.4 (z -1.3) | 27% / 30% | 12% / 13% |

So shares of 11, 12 and 21 are as common in the original. All six between 15 and 19 comes in about three games of ten in either; QA's four in a row were luck.

**One figure stood out, and is chance too.** The player's Energy share spread wider in the original (standard deviation 2.7 against 2.0; none of 5,000 samples of the port's was as
wide). Rather than count more games, the original's own dice were rolled: a save holds the three seeds, the seeds give the table the AI's stream starts from, by empire
(`turn-and-multiplayer.md`, "Random numbers per turn"). With its generator, **the port's rule for the shares gives the player's six shares exactly in 159 of 164 saves**, 201 to 221 rolls into the
stream. With the wrong entry of the table it does in 6. Three of the five left are one game, which fits at roll 231; the other two are QA's saves, not looked into. A rule the port lacks would break this.

The same dice also tell the player's shares in 117 other new games, of which there is only a turn 1 save, at any one of those rolls: Energy's standard deviation is 2.1 there, as in the port.

**A goal's push** (10 points more for a school a wanted project needs) comes on turn 1 for 2.5% of the port's players and 4.6% when they are Human; 4 of the 159 saves have one.

**The Antaran field** cannot change these shares: they are the schools', and its part was taken inside Energy. In new games of the port it now has none, and Energy all of its school's.

The scripts and tables are in `MOO3_RE/shares139`: `dice.py` and `dice2.py` roll the original's dice, `test2.py` compares the two games, `zz_shares_original.rs` (an example of `moo3-data`)
and `zz_shares_port.rs` (a test of `moo3-sim`) print the shares.
