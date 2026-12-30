# Plan: do spies sabotage less often than in the original?

QA (three dice each, ten turns from an original save of turn 100) counted 18 destroyed or accident lines on its own planets in the
original and 9 in the port, 3 strikes at scientists against 8, one assassin against two and 4 research projects against two. The ranges
overlap, so this may be chance.

## Steps

1. **Measure over many pairs.** `spy_reports` in `crates/moo3-sim/tests/autosave_compare.rs`: one turn from each original save with a spy
   in the field, several dice, every mission's report by kind, against the situation report in the original's next save.
2. **Split by kind of target**: buildings, scientists, leaders, research, theft. A kind that is off beyond chance points at its rule.
3. **Read that rule in the original's program** and compare step by step, also the lines a building's loss can come from besides spies.
4. Correct it behind protocol 127 with the old rule kept in `PastRules`, or, if nothing is off, keep the tool and the figures.
5. Before merging a rule: parity on this PC, the client's `planet_screen` tests, old saves, the lines in `past-battles.txt` and
   `past-ruins.txt`. Then plan row, handoff, one pull request.

## Outcome (2026-12-30)

**Buildings are lost as often as in the original; QA's difference was chance.** Two other rules differed and are now the original's (protocol 127).
`spy_reports` over 1,479 turns from the original's saves, what the player suffers:

| Report | Original | Port before | Port with protocol 127 |
|---|---|---|---|
| Buildings destroyed (all kinds) | 137 | 139 | 138 |
| Scientists | 241 | 212 | 215 |
| Research projects | 201 | 203 | 202 |
| Technology thefts | 208 | 203 | 202 |
| Citizens frightened | 943 | 922 | 917 |
| **A leader killed** | 36 | **0** | 36 |
| **Training Depots, Support Disrupted, Mobilization Center** | 0 | **80** | 0 |

The counts before are means of 5 dice, those after of 3. Scientists are 1.7 spreads apart, within chance.

1. **Leaders.** Assassins and the random events of that kind take luck and ability from one of the target's four leaders and tell the target who it
   was ([spies.md](../reverse-engineering/spies.md), [leaders.md](../reverse-engineering/leaders.md)). The port struck nobody; original bug 90,
   which said the original did the same, was a misreading. In the original's saves 35 of 36 leaders named had left in that same save, one
   of them with luck 91 the turn before.
2. **Three military missions** never do anything in the original: the number put into their effect is written as one character of that
   code, not as digits ([bug 224](../original-bugs.md)). The port carried them out and told the target.

## Left

* Over six Easy games a few more of the original's computer spies get into the field (764 of 1,043 sent, against 719 of 1,046) and fewer
  get out of prison (35 against 53); fewer of those caught kill themselves. The code of these dice is the same as ours, so
  the cause, if it is not chance, lies elsewhere.
