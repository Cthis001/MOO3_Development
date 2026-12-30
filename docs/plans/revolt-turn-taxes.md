# Plan: the money on the turn a revolt starts (row 7.14)

QA (2026-12-30, build 3906393c, five sets of dice in each game): KLACKON's original save of turn 200, the systems' tax at 20% and the empire's
at 30%, no other orders, all battles ceded. The bank's change agrees on turns 201 and 202, and then:

| Turn | Original | Port |
|---|---|---|
| 203 | -1.6k to +2.7k | -20.7k to -10.1k |
| 204 | -31.3k (one run lived) | -49.9k, -52.8k |

## Steps

1. The original's own saves of turns 201 to 204 at these taxes, from a copy of it, with other dice.
2. One turn in the port from each of them, and all four turns from turn 200, with several dice: the ledger line by line.
3. Trace the line that differs. If a turn rule is behind it: protocol 119, the old rule kept, a kept save.
4. Tests, `driver.sh parity`, the notes, the plan row, `handoff.md`, one pull request.

## Outcome (2026-12-30)

**No money was lost.** Taxes, expenses and the treasury itself agree: from the original's turn 202 the port's turn 203 has 45,318 to 45,488
AU of taxes for 45,277, the same four budget items to 2 AU, and a treasury of 2,402,679 to 2,402,839 for 2,402,628.

**The figure beside the treasury was wrong**, and that is what QA read. It is an estimate: what the empire takes in a turn less what it pays.
The port worked its taxes out from the planets the empire holds *now*. The original works them out from the gross product and trade it kept when
its planets last worked (empire `+0x34` and `+0x38`: added up by slots 22 and 23, called from slot 77 alone, and read by
`0x678050`). Planets break away at the end of the turn, after they have worked and paid. On turn 203 the empire loses 13 to 24 of its 41
planets, and in the port their taxes went from the estimate at once; in the original they stay until the next turn.

The original's saves hold the kept figures. In 818 empires of them (the long game's turns 30 to 100 and these) the taxes are exactly the kept
product and trade at the empire's rate, each rounded, and in 19, all of which had won or lost a planet that turn, the kept figures are not those of the
planets held. On turn 203 of one game: kept 136,901 and 14,027, held 102,150 and 10,406.

QA's saves and ledgers of its second run came later and say the same: every line of the port's ledger is in the original's range, the original's
header is the ledger's sum without the gifts to the AU in all five runs, and the port's was 17k to 21k under its own ledger's sum on turn 203.

| Estimate | Original, here | Original, QA | Port before, QA | Port now, 8 dice |
|---|---|---|---|---|
| Turn 201 | +99.8k, +100.2k | | | +99.4k to +100.0k |
| Turn 202 | +39.6k to +44.3k | | | +40.0k to +48.0k |
| Turn 203 | -2.5k, -0.8k | -1.7k to +4.8k | -20.7k to -10.1k | -3.1k to +5.9k |
| Turn 204 | | -31.3k, -28.8k | -49.9k, -52.8k | -35.0k to -21.4k |

**A turn rule reads the same figures.** Through slot 37 they go into what an empire can draw on (twice the gross product plus the treasury,
slot 274), so into its budget and the turns until its treasury runs dry, into the finance adviser's sums for an empire in debt, and into what
trades and gifts are worth to it. The port counted the planets held there too. It now reads the kept figures (`GameState::gross_product`), with
protocol 119 and `PastRules::budgets_by_held_planets` for older games. It matters only to an empire that is in debt, nearly out of money or
trading just after it won or lost a planet: over one turn from the saves with such an empire (19 cases) the budgets come out the same with
either rule, so this part rests on the original's code, not on a save that shows it.
