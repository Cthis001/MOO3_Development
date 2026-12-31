# Plan: does the Energy field fall behind the original's from turn 200 to 250? (row 7.4)

Since protocol 136 ([late-technology.md](late-technology.md)) five windows of turns agree, but from turn 200 to 250 Energy ended 0.33 levels behind (z -2.7, 12 empires,
four dice). That was one of 35 figures looked at (seven fields, five windows), so one like it may be chance.

## Steps

1. **More games and dice.** The same saves with 16 dice instead of 4, and windows the figure was not found in: 175, 225, 250, 275, 300, 325 and 350 on, to 25 and 50 turns
   later. A rule must show there too.
2. **A sharper measure.** Points gained in Energy against those gained in the empire's other fields, in both games: this leaves out how rich an empire became, and the rounding to whole levels.
   Empires of one game are not independent, so count games as well as empires.
3. **What a loaded save holds**: points in the field, the sliders of schools and fields and the points a turn, read from the save and after loading; anything left of the Antaran field.
4. If a gap stands: single turns, the original's code, protocol 137 behind `PastRules`, the kept lines, the older saves and `driver.sh parity`. If not: the figures here, no rule changed.
5. Plan row, handoff, one pull request.

## Outcome (2026-12-31)

**It is chance. No rule and no code changed; the protocol stays at 136.** Port less original throughout; the New Orions are left out except where said.

**More dice do not take the gap away, but it is not Energy's.** From turn 200 to 250 with 16 dice Energy is 0.27 levels behind (12 empires, 6 games). Its part of the points the six fields gained
is the same, though: -0.08 points of 100 (z -0.2). More dice only pin down the port's side; the original has one run of each game, and what is left is whole levels and how rich those few empires became.

**Other turns do not show it.** Every 25-turn stretch from turn 100 to 400, each begun from the original's own save, 8 dice:

| Stretches | Empire stretches | Energy's level | Energy's part of the points gained |
|---|---|---|---|
| 100 to 200 | 48 | -0.07 (z -1.2) | -0.79 of 100 (z -2.7) |
| 200 to 250 | 17 | -0.20 (z -1.5) | -0.04 (z -0.1) |
| 250 to 400 | 30 | -0.00 (z -0.1) | +0.03 (z 0.1) |

The part from turn 100 to 200 was the one new hint (of 18 such figures), so the split itself was tested turn by turn.

**One turn on, the rule agrees.** 28 games of the original with a save every turn, turns 12 to 101, two dice, the New Orions too:

| Field | Its share of the turn's points, all 23,668 empire turns | The 19,782 not used for the first look |
|---|---|---|
| Energy | -0.019 of 100 (z -1.1; by game z -1.2) | -0.008 (z -0.4) |
| The other five | -0.002 to +0.015 (z -0.1 to 0.9) | -0.005 to +0.007 (z -0.2 to 0.4) |

The points gained in that turn agree for each field as well (3,885 empire turns, four dice; Energy no different from the rest).

**What a loaded save holds** is no cause: in all 1,255 empire records looked at the Antaran field has level 1, no points, no slider and no points a turn after loading, and the schools' sliders and
points are read as they stand.

**Not proved**: the turn by turn test ends at turn 101, as the original's games with a save every turn do. After that there are only the 25-turn stretches, which would miss a small difference.

**Seen on the way, not looked into**: from turn 200 on the port's empires gain 6.8% fewer points in all fields together over 25 turns (z -2.3, 47 empire stretches of only 4 games; -0.3%, z -0.2, from turn 100 to 200).
Empires that collapse in one of the runs weigh heavily in such a mean, so it may be chance.

The tool is `technology_compare`, unchanged; the scripts and tables are in `MOO3_RE/energy137`.
