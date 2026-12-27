# Plan: a new game's early economy as the original's (row 7.14)

QA (2026-12-27): on an identical home planet turn 1's budget differs (item 324: pollution 0
against 46 AU, ending bank 372 against 452), and the port's computer builds Government where the
original's builds Industry or Research (item 326, one game).

## Steps

1. Tell chance from a rule in 324. **Done, chance**: the governor draws its areas by dice, and
   the budget follows from which come first. In 40 of the port's new Trilarian games, 16 have
   production 275 and pollution 0 (the original's figures in QA's pictures) and 4 have 149 and 46
   (the port's). QA's repeat with a Human game had every line the same.
2. Tell chance from a rule in 326. **Done, chance**: 36 pairs of turns from ten of the
   original's games, turns 1 to 5, each played with many dice. The computer empires ordered:

   | Area | Original | Port expects |
   |---|---|---|
   | Government | 22 | 20.4 |
   | Industry | 120 | 121.3 |
   | Mine | 134 | 127.1 |
   | Research | 22 | 26.9 |

3. Where the areas go. **Done, a fault**: Industry went to the third region 39 times where the
   port expected 82.5, and to the fourth 67 times for 25.9. The two regions tie unless the
   government's multipliers count, and a game loaded from an original save had none until its
   first turn was over. The original fills them as it loads (`0x4ac6c0`). With that, 39 against
   41.1 and 67 against 67.1. New games in the port always had them.
4. Earlier saves load: `PastRules::loads_without_effects`, network protocol 61,
   `rules-61.moo3save`. **Done**.
