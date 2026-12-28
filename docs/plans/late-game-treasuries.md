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
