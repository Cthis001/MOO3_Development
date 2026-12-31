# Plan: why does a computer empire earn less on some single turns than in the original? (row 7.4)

One turn from each of the original's Easy games gives the computers 0.08% less gross product than the original has (z 5.1). It comes from single turns where one
empire makes 3 to 10% more in the original than with any dice tried ([the thread before](auto-run-people.md)). Played on from turn 1, the computers together also
hold 98 planets at turn 100 against 103. Does the first explain the second?

## Steps

1. **Is it chance?** The tool changed the dice after a save had loaded, when the viceroys had already filled their build queues by dice.
   Change them before, take more dice, and rank the turns again.
2. **Which planets?** For the turns that stay odd (first `h1_5` turn 132 empire 2, `h3_3` turn 117 empire 6, `h1_5` turn 103 empire 6): each planet's product and
   what it is made of, original against port.
3. If a figure differs that has no dice in it: trace the rule in the original's program and port it behind protocol 134, the old rule kept in `PastRules`.
4. **Does it matter for planets?** Play the games on from turn 1 with the result and compare planets at turn 100 again.
5. With a rule: `driver.sh parity`, old saves, lines in `past-battles.txt` and `past-ruins.txt`. Without: the figures here.
6. Plan row, handoff, one pull request.

## Outcome (2026-12-30)

**A rule differed, and it is the original's now (protocol 134). It does not explain the planets.**

Each turn the original fills an empire's list of effects while its leaders are still there, and only then lets them age. So a leader who dies that turn, or was
struck down by an assassin or an event, still helps while the planets work. The port aged them first. One hired at a turn's end counts from the next turn's orders on
([`leaders.md`](../reverse-engineering/leaders.md), "Effects").

**The odd turns**, twelve dice each, changed before the save loads; gross product in the original's next save and in the port:

| Turn | Original | Port before | Port now | Why |
|---|---|---|---|---|
| `h1_5` 103, empire 6 | 116,251 | 106,924 to 108,579 | 115,210 to 117,224 | a leader died |
| `h2_3` 92, empire 6 | 106,320 | 100,620 to 102,046 | 105,859 to 107,488 | a leader died |
| `h3_3` 139, empire 8 | 63,165 | 56,758 to 63,522 | 63,029 to 63,649 | a leader was struck down |
| `h2_2` 117, empire 4 | 102,842 | 90,181 to 103,081 | 102,300 to 103,081 | two leaders went |
| `h1_5` 132, empire 2 | 158,783 | 143,982 to 157,877 | the same | luck: a technology, 1 of 12 dice |
| `h1_4` 109, empire 6 | 78,748 | 72,713 to 78,781 | the same | luck: a technology, 2 of 12 |
| `h3_3` 117, empire 6 | 80,566 | 65,981 to 80,867 | the same | luck, 4 of 12 |
| `h3_4` 109, empire 5 | 44,370 | 39,677 to 40,216 | the same | a technology found that no dice of ours found |
| `h2_1` 120, empire 5 | 52,428 | 59,693 to 59,999 | the same | luck: a spy wrecked a building at the capital, 29 of 600 dice ([looked into later](star-17-product.md)) |

`h3_3` turns 132 and 136 (less in the original) are within what the dice give.

**One turn from every save**, three dice each, the computers (12,360 turns), original above port:

| | Before | Now |
|---|---|---|
| Gross product | 0.078% (z 5.1) | 0.030% (z 2.3) |
| People grown | 0.20% (z 2.7) | 0.15% (z 2.1) |

What is left is single turns both ways. Technologies come as often: 1,509 effects of new ones against 1,516, in 704 empire turns against 704.5.

**Played on from turn 1**, six dice each, all eight computers together (10 games at turn 100):

| At turn 100 | Original | Port before | Port now |
|---|---|---|---|
| Planets | 103 | 98 (z 2.6) | 98 (z 2.6) |
| People | 1,080 | 1,023 (z 2.2) | 1,031 (z 2.3) |
| Gross product | 376,400 | 365,600 (z 1.0) | 369,900 (z 0.6) |

The probe, tables and scripts are in `MOO3_RE/product134`.
