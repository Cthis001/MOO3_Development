# The early game's budget stands still (row 7.4)

Goal: find why, in a game with no orders after turn 30, a person's budget and
treasury stand nearly still in the port and grow every turn in the original,
and make Original games match.

## What was seen

One Original game played on from turn 30 in both, no orders. Turn 60:
treasury 789 (+3) against 468 (-5), research, military and grants 54/158/308
AU against 31/92/179. The slider handles stand at the same place.

## Steps

1. Play each original save, turns 30 to 59, one turn in the port and compare
   the person's empire and the computers' with the next save: income, tax,
   budget totals and shares, treasury, research, grants, people, output.
2. Play the port on from turn 30 with many dice; tell chance from a rule.
3. Name the first figure that parts and the turn.
4. Put the original's value in and see whether the rest then matches.
5. Read the original's function for it. No fix before the cause is proven.
6. If it is a turn rule: a failing test, the fix, a past rule for older
   saves, protocol 163, a kept save, parity floors.

## Result

**A rule.** The original sets an empire's tribute paid (`+0x340`) and received
(`+0x33c`) to 0 at the start of every turn (slot 9, `0x672960`); the port never did, so the
payer paid all it had ever paid once more each turn, and went on after the tribute ended.
Its budget fell with its treasury: the shares of the sliders stayed the same in both.

The first figure that parts is budget item 7: 5 AU in all the original's saves of turns 16
to 60; in the port, played on from turn 15, 10 on turn 17, 75 on turn 30 and 225 on turn 60, by each of 48 dice. The
treasury follows a turn later. Fixed in `GameState::diplomacy_turn`, protocol 163,
`PastRules::tribute_never_cleared`; the order of the steps is in
[diplomacy.md](../reverse-engineering/diplomacy.md), "Tribute (9.5)".

Treasury, played on without orders, 48 dice:

| From | Turn | Original | Port before, mean | Port now: lowest, middle, highest |
|---|---|---|---|---|
| 15 | 20 | 480 | 462 | 358, 480, 525 |
| 15 | 30 | 519 | 466 | 517, 551, 630 |
| 15 | 40 | 615 | 470 | 532, 613, 703 |
| 15 | 60 | 789 | 402 | 137, 721, 1017 |
| 30 | 40 | 615 | 534 | 504, 577, 661 |
| 30 | 60 | 789 | 513 | 664, 710, 783 |

**Why it was missed.** One turn from a save pays what the save says, so it comes out right;
the extra shows from the second turn in a row. Of 11,002 saves of other original games 44 have a
tribute in them, all of three games (`research137`: 1,382, 795 and 143 AU, level for 11 to 15 turns). None is
in the parity floors' sets.

**What is left is not explained, and near or within the dice's range.** From turn 30 the original's 789 is
just above the highest of 48 dice. Turn by turn from the original's saves, 40 of 45 turns have the port's middle
gross product, one of them to within 1 AU. On the other five (35, 36, 41, 49, 54) the original's goes up by more, 72 to 265,
each within what 150 dice reach; such jumps come 3.0 times in 45 turns in the port. From turn 57 the original
has 20 AU a turn from forced labour. A leader joins on turn 47 and research rises the turn after: one
joins by turn 47 in 33 of 48 games from turn 15 and 15 of 48 from turn 30. This is one game: a second
one with a save every turn would tell whether the jumps come too seldom in the port.

(QA's first note had 700 for turn 60; its picture and the save both have 789.)
