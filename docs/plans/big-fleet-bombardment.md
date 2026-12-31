# What a big fleet's bombardment leaves (row 7.4)

[Trade income after turn 200](late-trade-income.md) found by the way that from save kl200 one
strike of 26 task forces on turn 201 left 4.46 of 47.42 million people on star 52's first
planet in the original and 0.01 in the port.

## Plan of execution

1. **Chance or rule.** The same turn with many dice, changed before the save loads. What
   bombs do to people takes no dice, so what varies is only who bombs.
2. **Suspect.** A side brings at most ten task forces to a battle (`0x9055d0`). See in the
   original's code whether the bombardment afterwards goes by the battle's list or by every
   fleet at the star, as the port does.
3. **More of the original.** All bombardments by more than ten task forces in its games with
   a save every turn, by both rules; and those by ten or fewer, which must not change.
4. **Settle it.** A rule: protocol 141, older saves keep the old one (`PastRules`). Chance:
   no rule changed, written down here.
5. Tests, older saves (`saves134/go.txt`), parity, plan row, hand-off, pull request, merge
   once Windows and Linux are green.

## Outcome, 2026-12-31: a rule, corrected (protocol 141)

**The original bombards only with the task forces that were in the battle, ten a side at
most.** The battle's own list is filled with no more (`0x9055d0`), and everything after it
works on that list (`0x475bd0`): the bombs, the troops aboard, who lands, who can destroy the
planet. The port asked for every task force of the side at the star, so 24 to 100 fleets bombed
where ten do. Which ten was right already: the port's battles have the same limit.

**The turn it was found on**, star 52's first planet, 47.42 million people before (save kl200;
the dice changed before the save loads; what is left varies with who bombs and with the
missiles spent in the battle):

| | Left | Power |
|---|---|---|
| Original, 6 games | 4.10, 4.11, 4.40, 4.46, 4.79, 4.89 | |
| Port before, 12 tries | 0.01 | 107,000 to 110,400 |
| Port now | 3.53 to 4.37 | 36,900 to 40,300 |

**Other bombardments of the original.** One turn from its saves, planets struck in both games:

| | Strikes | To 0.02 million of the original, before and now | Fewer than 0.1 million left: original, before, now |
|---|---|---|---|
| 11 games from kl200, more than ten task forces | 104 | 12, 40 | 19, 67, 20 |
| The same, ten or fewer | 238 | 149, 150 | 26, 28, 28 |
| 41 other late games, more than ten | 20 | 9, 10 | 13, 14, 12 |
| The same, ten or fewer | 243 | 146, 146 | 11, 11, 11 |

Where the same ten come through the battle alike the figure is the original's to the
hundredth: 15.53 to 6.79 and 11.96 to 3.47 at star 50, both 0.00 to 0.09 before. The mean
over the 104 is even now (-0.03 in the logarithm, -1.93 before). What differs is what the
battle left.

It counts for a person too: of more than ten task forces at a planet they won, only those in
the battle show on the bombardment page, bombard and land.

Write-up: [ground-combat.md](../reverse-engineering/ground-combat.md), "At most ten task
forces". Tools and figures: `MOO3_RE/strike141` (`zz_strike.rs`, `run.sh`, `cmp.py`).
