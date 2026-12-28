# Plan: do the computers' treasuries grow too big late in a game? (part of row 7.4)

A 350-turn game of the port (Cluster, Huge, 250 stars, seed 7, 17 computer empires and the New
Orions) ended with 17.2 million AU in all treasuries together, 2.9 million at turn 176. Nobody had
set that against the original.

## Steps

1. Read every empire's treasury, planets and gross product from the original's saves: the long
   game's turns 30 to 100 and the Klackon game's turns 196 to 205.
2. Play saves of both games on in the port with several dice, and set each empire's treasury and
   planets against the original's later saves, over as many turns as there are saves.
3. Play the long game on past turn 100 to the Klackon game's turn, and the port's own games, and
   compare per planet and against gross product.
4. If the port's grow faster: find the item (taxes in, budget items, upkeep, spy money), trace it
   in the exe, fix it behind `PastRules` with the next network protocol, `driver.sh parity`.
   If not: write the numbers here and change no rule.
5. Plan row, handoff, one pull request.

## Outcome (2026-12-28)

**The computers' treasuries do not grow faster than the original's.** All computer empires but the New
Orions together:

| Game | Turn | Treasuries, original | port | Planets, original | port | Treasuries against gross product, original | port |
|---|---|---|---|---|---|---|---|
| Long game, played on from turn 30, 6 dice | 100 | 82,093 AU | 70,606 to 78,205 | 157 | 146 to 168 | 13.6% | 10.7 to 12.6% |
| Klackon, played on from turn 196, 4 dice | 205 | 703,476 AU | 674,505 to 715,360 | 405 | 403 to 404 | 15.0% | 14.3 to 15.2% |
| Klackon from its turn 200 save, no orders, 6 dice | 217 | 817,805 AU | 731,342 to 816,297 | 412 | 411 to 415 | 15.0% | 14.0 to 15.3% |

QA played the last of these in the original (saves of turns 200, 210, 215 and 217). It ends at turn 220, when a
rival becomes president of the Orion Senate. The player's own hoard is the original's too: 2.59 million AU at turn
217 against 2.55 to 2.66 million in the port, New Orions 244,560 against 96,797 to 241,207.

Longer stretches have nothing of the original's to stand beside turn by turn, but show no pile-up:

* The long game's turn 100 save played on to turn 200 (4 dice): 534,531 to 601,912 AU, 13.6 to 14.2% of gross
  product; the original's other game has 657,387 AU, 14.9%, with as many planets.
* The Klackon turn 205 save played on (3 dice):

| Turn | Treasuries | Planets | Against gross product |
|---|---|---|---|
| 225 | 831,818 to 903,724 AU | 419 to 423 | 14.0 to 15.3% |
| 250 | 1,049,525 to 1,271,135 | 435 to 447 | 13.9 to 15.7% |
| 275 | 1,444,781 to 1,613,196 | 445 to 453 | 14.7 to 16.1% |
| 300 | 1,860,584 to 2,055,420 | 445 to 458 | 14.9 to 16.4% |
| 325 | 2,071,445 to 2,488,927 | 452 to 464 | 14.5 to 16.2% |
| 350 | 2,695,842 to 3,191,973 | 453 to 464 | 14.3 to 16.2% |

* The big game (seed 7, Hard) had 2.5 million AU at turn 176, 4.0 million at 201 (14.7%) and 18.8 million at 351
  (18.6% of a gross product of 101 million). It has twice the planets of the original's games, and a planet's output
  grows late in a game.

**One difference was found, the other way round.** The New Orions had less money in the port. At Easy they keep
at most 200 warships in reserve, at Medium 500, and scrap the rest for half their price
([new-orions.md](../reverse-engineering/new-orions.md)); the port kept them all. Ported behind
`PastRules::orions_keep_all`, network protocol 75. One turn from the original's saves:

| Turn | Treasury, original | port before | port now |
|---|---|---|---|
| 197 | 128,244 AU | 124,516 | 127,544 |
| 198 | 138,717 | 137,539 | 138,513 |
| 200 | 155,835 | 153,994 | 155,608 |

They scrap the ships the original scrapped on those turns. Hard and Impossible have no limit, so the big game
above plays as before.
