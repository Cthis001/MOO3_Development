# Plan: a new game's SitRep opens on turn 1 (rows 8.8 and 8.12)

QA, 2026-12-29, build 1b1a0fbd, 3 computer players: the original opened the SitRep on turn 1 in 3 of 3 new
games (contact with an empire, a technology found), the port in none of 3. Its turn 2 report does open.

## Steps

1. Count what turn 1 tells in the original's first saves (`SITREPSV`) and in many new games of the port.
2. Set the odds side by side for the same set-up, with fresh games of the original where the saves are too few.
3. If the events differ, match the rule behind protocol 96; if only the screen does, fix the screen.
4. Tests, `driver.sh parity`, plan rows, handoff, one pull request.

## Outcome (2026-12-29)

**The report was never opened.** The port made the events and kept their lines, but a new game's first map did not open
the SitRep on them. It does now, by the original's rule (`0x450220`, `0x4516b0`): only when there is news, and not on
turn 1 with MASTER'S NOTES on.

New games on Cluster, Small, short and few lanes, fewer specials, Human, Easy, three computer players:

| | Original, 118 games | Port, 600 games |
|---|---|---|
| Games with news for the player | 61 (52%) | 345 (57%) |
| Pairs in contact a game, but for two senators | 1.28 +- 0.14 | 1.44 +- 0.06 |
| `FirstContact` lines | 56 | 352 |
| `EntourageLeader` | 19 | 98 |
| `SpecialResearch` | 7 | 61 |
| `NewColony` | 3 | 19 |

The technologies are the widest apart, 7 where 12 were to be expected, which is chance (1.5 standard deviations): the
planets hold the specials behind them as often in both.

Two differences in the lines themselves, both fixed:

* The port told a technology from an event twice, as `SpecialResearch` and as `TechProjectComplete`. `0x67f1e0` completes
  it with `0x55fdf0(0)`, untold.
* A splinter colony in the home system was the finder's while the game was made, and so untold. In the original its region is
  the finder's and the planet follows at the ownership check of the first ageing (`NewColony`), so it opens turn 1 without
  output, with the planet share of the taxes. Later finds wait for the next turn's check. Protocol 96.
