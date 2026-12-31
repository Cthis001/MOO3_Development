# Plan: do computer empires really hold fewer planets than in the original's own games played on? (row 7.4)

Played on in the port from the original's own first turn, the computers of ten Easy games together hold 98 planets at turn 100 against 103 in the original
(z 2.6, [the thread before](computer-product.md)). No single turn shows a cause, and from turn 80 on both agree. Ten games are few, and they have been looked at many times.

## Steps

1. **New games of the original**, never compared before: about twelve Easy ones with 8 computers under auto-run (Cluster Small), to turn 101, every turn's save kept.
2. **Play each on in the port** from its own turn 1 save, eight dice each, the dice changed in the save before it loads. Compare the planets of all eight
   computers at turns 20, 40, 60, 80 and 100, game by game. This is the test; the ten old games only gave the question.
3. **The 22 Hard games to turn 81** ([idle fleets](idle-fleets-at-home.md)) the same way with today's rules, as a second set.
4. If the gap goes away in the new games: record it as chance, change no rule.
5. If it stays: by turn and by kind (outposts and colonies by task force or system ship, people who move in, conquests, revolts), where it builds up before turn 80; then
   play on 5, 10 and 20 turns from later saves to see how soon it shows, and trace that rule. A changed rule gets protocol 135 and keeps the old one in `PastRules`.
6. Plan row, handoff, one pull request.

## Outcome (2026-12-31)

**The gap of 5 planets was mostly the luck of ten games; about 2 may be left.** Planets of all eight computers together, the original against the port, eight dice a game:

| Games | Turn 40 | Turn 60 | Turn 80 | Turn 90 | Turn 100 |
|---|---|---|---|---|---|
| 28 new Easy games, rules of protocol 134 | 38.9 / 39.4 | 57.3 / 57.3 | 77.2 / 76.9 | 86.3 / 85.6 | 96.4 / 94.8 (z 1.4) |
| the same, protocol 135 | 38.9 / 39.4 | 57.3 / 57.1 | 77.2 / 76.9 | 86.3 / 85.1 | 96.4 / 94.3 (z 1.9) |
| 13 older Easy games, protocol 134 | | | 80.6 / 79.3 | 93.4 / 89.9 | 103.2 / 99.1 (z 3.0, 10 games) |
| 22 Hard games, protocol 134 | 46.2 / 46.7 | 72.1 / 70.6 | 99.3 / 96.9 (z 2.0, 17 games) | | |

People and product of the new games agree throughout (z 1.2 or less). From the original's own turn 80 saves of 22 games turn 100 comes out at 100.9 / 100.2.

**One rule was a turn late, and is the original's now (protocol 135).** Of the turns where the original gained a planet that no dice gave the port, most in the first
20 turns were people of the empire's own that a task force found. The original's stars explore in their own turn (`0x6d4bf0`), before migration (`0x6b6260`) and
the ownership check (`0x69c8b0`); the port explored last. One turn from each of the original's saves, 50 games, 4,533 turns:

| | Original | Port |
|---|---|---|
| planets gained | 4,823 | 4,829 |
| planets lost | 306 | 299 |
| first planet at a star, turns 2 to 20 of the Hard games | 232 | 230 (223 before) |

**System colony ships** looked wrong on eight turns, the original's ship going to a poorer planet each time. Over all 1,786 such picks only 12 do not fit. One of the
eight was a ship already under orders, which the port does not read from a save. For the others the best planet is free on the original's own list, so why it was not drawn is open.
