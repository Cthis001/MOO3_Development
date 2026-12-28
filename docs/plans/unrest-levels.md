# Plan: does a planet's unrest level follow from its figure? (row 9.8)

QA (2026-12-28, build 1be81305): the original's turn 1 save of a KLACKON game (Hard,
Cluster Medium), Limited War set and the empire's tax raised three clicks. After END
TURN both games show unrest 25 on the homeworld, but the original says Unrest Level 1
(yellow hand, a SitRep line) and the port Content, three runs of three. Two clicks more
and both show 57: Level 2 in the original, Level 1 in the port.

1. Repeat it in the original and read every region's figure and state from its autosave.
2. The same orders in the port with many dice (`crates/moo3-sim/tests/unrest_dice.rs`).
3. The same orders in a copy of the original with other dice (the save's three seeds changed).
4. The turn after, from a save with unrest, for production and the figures it changes.
5. Change a rule only if the two games' counts disagree.

## Result: chance, not a fault

**The level is rolled, not read off the figure.** Each region with people rolls two
15-sided dice a turn against `UnrestCheck` (`0x6864d0`), and the planet shows its worst
region. Species, difficulty and government only move the figure.

**The original's own save shows it.** After QA's orders all six regions of Tiam IV hold
25.18, but only the first and the fourth are at Level 1. With 57.18 the same two are at
Level 2 and the other four calm: the same dice, read in another row of the table. The dice
come from the save, so every run from it rolls the same, and three equal runs prove nothing.

| Worst region after the turn | Port, 1,000 dice | Original, other dice |
|---|---|---|
| Unrest 25: Content | 950 | 9 of 9 |
| Unrest 25: Level 1 | 50 | 0 of 9 |
| Unrest 57: Content | 277 | 5 of 20 |
| Unrest 57: Level 1 | 674 | 13 of 20 |
| Unrest 57: Level 2 | 49 | 2 of 20 |

(The saved dice, QA's case, are left out of the original's column.) By region at 57, 28 of
the original's 120 slipped where the table expects 22, within chance.

**What follows from the level agrees.** One turn of the port from the original's save with
regions at Levels 1, 1, 1 and 2, against the original's next save: the homeworld's unrest
(55), its tax rate, and the empire's gross product, taxes and treasury are all exact, and so is
the unrest of all 16 owned planets. The SitRep line follows the worst region (Levels 1 to 3)
in both games; revolts were traced in row 9.8.

Nothing was changed in the rules. `docs/original-bugs.md` has no row on the level itself.
To compare levels in the two games, play a save on with several dice, or compare the figure.
