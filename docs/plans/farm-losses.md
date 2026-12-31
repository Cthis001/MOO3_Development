# Plan: do computer empires lose fewer hydroponic farms than in the original? (row 7.4)

Over 1,600 single turns of 13 Easy games the original's computers lost 196 hydroponic farms and the port's 159 a run ([left over from star 17](star-17-product.md)). That was called
z 2.2, but as if each farm went by itself. A planet can lose ten in one turn, so the figure needs counting by planet and turn first.

## Steps

1. **Turns not used before.** The 28 original games with a save on each of turns 1 to 102 (`MOO3_RE/planets135/games`): one turn on from every save, and count the farms gone from planets that
   kept their owner. The spread is taken from the games themselves (losses by planet and turn, and by game), not from the number of farms.
2. **More dice on the old turns**, changed in the save before it loads.
3. **If the gap holds**: split it by how farms go (upkeep not paid, a spy, a revolt, bombing, the area gone with its buildings, planets lost), then the original's code, protocol 138 behind
   `PastRules`, the kept lines, the older saves and `driver.sh parity`.
4. **If not**: the figures here, no rule changed.
5. Plan row, handoff, one pull request.

## Outcome (2026-12-31)

**Chance. No rule and no code changed.** Measured with protocol 136; 137, which came since, changes terraforming and research, not how buildings are lost. Farms gone in one turn from planets that kept their owner, all empires, from turn 25 on:

| | Original | Port, a run | z by planet and turn | z by game |
|---|---|---|---|---|
| **28 games not used before**, one dice | 393 | 380 | -0.6 | -0.8 |
| The 13 older games, four dice | 226 | 198 | -2.1 | -1.6 |

As many farms are held (352,785 farm turns) and built (8,646 against 8,703) in the new games. Step 3's trace of the original's code, and with it the older saves and `driver.sh parity`, were not needed.

**How they go**, told from what else the planet lost that turn:

| Farms lost | New games, original | Port | Older games, original | Port |
|---|---|---|---|---|
| Bombed (other buildings gone too, or four farms and more) | 286 | 271 | 175 | 148.8 |
| With one other building | 28 | 32 | 10 | 13.0 |
| Alone (the governor, spies) | 71 | 67 | 31 | 30.2 |

**A bombed planet loses as much.** The first dice of the new games had 0.24 farms fewer on planets bombed in both games (z -2.0), while the older games had 0.11 more. Eight fresh dice on the 150 turns
on which the original bombed gave -0.08 (z -0.8). Both sets together, 234 planets bombed in both games: all buildings -0.08 a planet, give or take 0.08; farms -0.01, give or take 0.07 (150 planets that had any).
What is left of the older games' gap is which planets were bombed: 71 with farms in the original, 64.5 a run in the port; in the new games 111 against 122.

**Seen and left alone**: of the splits by turn and by size some reach z 2 to 2.7, in both directions (turns 25 to 50 the port loses more, turns 51 to 75 fewer), as so many splits of one figure will.

The probe, scripts and tables are in `MOO3_RE/farms138`.
