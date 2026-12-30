# Revolts at Ching (row 9.99)

2026-12-29. In the long game's saves, one turn played from each and set against the next save, planets at Ching revolted 28 times only in the
original and 4 times only in the port ([before](system-ships-bombard.md)). Goal: about as many in both, or proof that the gap is chance.

## Plan

1. For every region at Ching, compare what goes into the revolt throw: the unrest score, which has no dice in it.
2. If the scores agree, the gap is chance. If not, find the cause that differs.
3. Port the rule with a new protocol number, older games keeping the old one.
4. Measure again; run the parity floors.

## Outcome

**A rule, not chance.** The port's score at Ching was too low on every turn from 58 on, by a multiple of 3 times the region's modifiers: the
weight of piracy. Piracy is the number of peopled regions less the empire's guard at the star, and the port's guard was too strong. The
original's saves keep the guard they worked out: at Toliman-B it is 20, the system ships alone, though a task force of hull size 17 had
been formed there. Those task forces were away on an **Antaran expedition**. The original moves them to a list of
their empire's own (`+0x274`), so the star's list, which the guard is counted from (`0x6da9e0`), has them no more. The port left them at
the star they set out from. Now they guard nothing (`piracy::ships`; `PastRules::expeditions_guard` until protocol 110).

Turns 30 to 100 of the long game, one turn from each save:

| | Before | Now |
|---|---|---|
| Regions at Ching with the original's unrest score, of 2,920 | 1,027 | 1,677 |
| ... with a lower one / a higher one | 1,765 / 128 | 527 / 716 |
| Regions at Ching in revolt (the original: 422) | 251 | 420 |
| Planets at Ching struck by a revolt only in the original / only in the port | 28 / 4 | 10 / 13 |
| Regions of all systems with the original's score, of 47,823 | 33,837 | 35,733 |

What is left at Ching goes both ways, about as often. Three other stars had lent ships to an expedition and gain as well:
regions with the original's score go from 1,817 to 2,426 at Toliman-B, 1,212 to 1,617 at Dromos and 641 to 873 at Urna. No score at any
other star changed.

The five battles that differ (Sol and Werawaug on turn 37, Proxima 46, Barnard 59, Ladon 95) come out as before, so they do not share this
cause. They were not looked into.
