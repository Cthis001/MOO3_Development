# Plan: do computer empires' spies fare differently than in the original?

The thread before counted, over six games of the original: spies that get into the field 764 of 1,043 sent (port 719 of 1,046), spies that
get out of prison 35 (port 53), and fewer of those caught killing themselves. The code of these dice is the same, so the cause
lies in what feeds the dice, or it is chance.

## Steps

1. **Compare what feeds the dice directly.** The original's saves keep each office's edge and risk over every other empire. Set them against the
   port's, both as a save opens and after a played turn. These hold no dice, so any miss is a rule.
2. **Work out each spy's odds.** Play only the spy phases, from each original save, many times, with the spies sent where the original
   sent them (its next save says where). That gives each spy's own odds of every fate, and so how likely the original's counts are by chance.
3. **Use games not counted before**: the other games of the same set and the 22 idle games, with their difficulty, as a check on the six.
4. If the difference holds, split it by target, circle, edge and risk until the turns and spies stand out, then read that rule in the original's program.
5. Correct it behind protocol 131 with the old rule kept in `PastRules`, or, if nothing is off, keep the tool and the figures.
6. Before merging a rule: parity on this PC, the client's `planet_screen` tests, old saves, the lines in `past-battles.txt` and
   `past-ruins.txt`. Then plan row, handoff, one pull request.

## Outcome

Steps 1 to 3, over 3,453 turns of 37 games of the original (the 14 of the last thread's set, the 22 idle games and the long game):

* Edges and risks come out the same after a turn, all but 12 of some 35,000 risks. A loaded save's edges were dropped, though; they are read now.
* The same leaning in the six games, the eight others and the 23 others, so not chance.

| From one save to the next | Original | Port, now | Port, before |
|---|---|---|---|
| Prison to field | 144 | 154.7 (-0.9 spreads) | 208.9 (-4.7) |
| Prison to gone | 1,232 | 1,214.7 (+0.6) | 1,201.4 (+1.1) |
| Still in prison | 5,228 | 5,234.6 (-0.2) | 5,193.6 (+1.1) |
| Field to prison | 1,143 | 1,104.7 (+1.3) | 1,026.0 (+4.0) |
| Field to gone | 1,638 | 1,540.8 (+2.8) | 1,503.8 (+3.9) |
| Still in the field | 8,750 | 8,890.6 (-3.4) | 9,006.1 (-6.2) |
| Sent, now in the field | 2,459 | 2,450.5 (+0.3) | 2,452.4 (+0.3) |
| Sent, back home | 797 | 817.3 (-0.8) | 816.5 (-0.8) |
| Sent, now in prison | 285 | 273.2 (+0.8) | 272.1 (+0.9) |

**Getting in** was never different. A spy sent again to the empire it was at last looks, when it fails, as if it had not been sent; both counts before had
these in. The table has only spies sent somewhere new.

**Getting out** was. Splitting the counts (step 4) showed only that every kind of prisoner escaped less, and the code is the same. So a copy of the original
was run under a recorder that writes down each spy roll with its modifier. Every kind of roll added up as the port's does but the escape, 15 lower for each point the
spy was fingered. The table says -1.5. The original reads whole numbers by taking every digit and passing over the point ([spies.md](../reverse-engineering/spies.md), "The
dice"; [bug 225](../original-bugs.md)). The port now reads that table the same way (protocol 131, `PastRules::spy_fractions_cut` for games before).

**What is left:** in the field some 97 of 11,536 more spies are lost than the port expects (2.8 spreads). It is not empires that die, lose touch or change
their oppression that turn. In four more recorded turns every roll added up and led where the port's does.
