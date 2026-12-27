# Plan: Alzirr's most people a turn after loading (row 7.14)

QA (2026-12-27), Planets list, KLACKON turn 200 save, build cf23ce6, VIEW BY Dominant / Humanoid /
Geodic. Turn 200 matches. On turn 201 the original reads Alzirr I 26 / 25 / 30 and Alzirr II
28 / 26 / 30, the port 22 / 22 / 22 and 27 / 25 / 29, the same in four runs of each.

## Steps

1. Chance or a rule? The original's save holds its dice, so equal runs prove nothing. Play the
   port's turn with 13 dice.
2. If a rule: read it in the program, and work QA's figures out by hand before changing anything.
3. A failing test, the change, the old rule kept for older saves, the next network protocol.
4. `driver.sh parity`, all tests, notes, one pull request.

## Outcome (2026-12-27)

* **Not chance.** The port gave Alzirr I 22 / 22 / 22 with all 13 dice.
* **The planets are not empty.** The Muror send 0.05 people a turn to each, too few for the list to
  show. Each group shrinks and dies out after six turns.
* **Two rules were missing**
  ([`population.md`](../reverse-engineering/population.md), "What an empty region remembers"):
  1. An empty region that settlers weigh remembers what it holds for no species, and still gives
     that once they move in, until the next turn starts.
  2. Growth that leaves a region with under 0.0008 people empties it. The port kept 0.00008.
* All six figures match, worked by hand and in the port.
* The first rule also counts when a second lot weighs the same region that turn, and an empty region
  leaves its planet's moons out there. So this is network protocol 66; earlier saves go by
  `PastRules::crumbs_stay`.
