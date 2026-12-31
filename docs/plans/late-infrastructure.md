# Computer empires' infrastructure late in a game (row 7.4)

After one turn from the original's saves of turns 200 to 250 the port's computers were
0.09% short of infrastructure (z -9.8;
[late empire figures](late-empire-figures.md)). On four single turns an empire rose by
about 10 in the original and with none of the port's three dice.

## Plan of execution

1. See whether the four cases remain with the player's empire played as a person's
   ([a planet bombed only in the port](bombed-only-in-the-port.md)).
2. Find which planets and regions make up the gap, and what else happens there that turn.
3. Read the rule in the original's code; port it as protocol 140 with the old rule kept
   for older saves.
4. Measure again on those turns and on turns 250 to 385, which were not used to find it.
5. Tests, older saves, parity check, plan row, hand-off, pull request.

## Outcome, 2026-12-31: three rules; the gap is gone

The four cases were not where the gap came from. With 40 dice each:

| Case | Original | Port |
|---|---|---|
| `p5_3` turn 207 empire 9 | 111.20 | 111.20 with every die: our measurement, as PR 863 found |
| `h3_6` turn 219 empire 2 | 466.91 | 466.91 with 3 of 40, else 453.39: a security building done that turn or not |
| `q4` turn 200 empire 2 | 331.06 | 331.06 with 1 of 40, else 318.51: a planet lost or not |
| `h3_3` turn 221 empire 9 | 85.40 | 75.40 with all 40: the original founds a colony of ten regions there, the port does not |

The last is the only one no die reaches. It is one landing on some 660 single turns, and with
the rules below the whole is even, so nothing was changed for it.

The gap came from many planets, each a little short:

1. **What is destroyed counts once more.** The original only marks a destroyed building or
   area and clears it as the planet's own turn starts. The empires' areas are counted before
   that, without a look at the mark: a destroyed government area, a seat of government and a
   region's infrastructure building still give their share for one turn. The port dropped them
   at once. ([Bug 231](../original-bugs.md), kept.)
2. **How hard a planet works is settled before the battles.** That factor compares its people
   with last turn's jobs, and a planet with a government area reads it once, as the budgets are
   spent. The port read it again after the bombs.
3. **The port counted the areas a third time**, to plan the planets' gifts, by who had
   worked in the turn itself. The regions kept that figure, up to 2% short where people grow.

Write-up: [government-unrest-research.md](../reverse-engineering/government-unrest-research.md),
"Government areas each turn".

| | Before | After |
|---|---|---|
| Turns 200 to 250, computers' infrastructure | -0.087% (z -9.8) | +0.003% (z 0.4) |
| The same, taxes collected | -0.032% (z -2.6) | -0.009% (z -0.8) |
| Planets whose infrastructure is the original's to 0.0015 with one of three dice | 43,797 of 95,600 | 95,148 |
| Planets off by more than 0.05 | 2,409 | 433 |
| Turns 250 to 385 (17 games, not used to find the rules), planets exact | not measured | 24,072 of 24,216 |

On those later turns one empire falls apart in the original on a single turn and not in
the port (`g3_4_350` turn 358 empire 2); without it the computers are at -0.03%.

What is left is what finishes, falls or is founded that turn.

The parity floors for infrastructure went up in every game: all 68 and all 64 planets of
the two early ones (27 and 20 before), 7,442 of 7,499 in the long one (4,959), 1,776 of
1,802 at turn 200 (1,222) and 1,463 of 1,474 at turn 250 (1,167). Regions' unrest matches
more often too. All 247 older saves we keep still load.
