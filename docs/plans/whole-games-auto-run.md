# Plan: does the computer play the player's empire as well as in the original over a whole game? (rows 7.8, 7.4)

QA played new games with auto-run to 300 (Human, Cluster Small, 1 computer player, Easy). Five games of the original
ended at turns 198 to 396 with production 28,213 to 130,879 for the player; one game of the port (build c0063779) ended
at 176 with 9,762. One game proves nothing.

## Steps

1. A measuring test that plays many such games without a window (`crates/moo3-sim/tests/whole_games.rs`): the
   client's set-up, other seeds, a line for every empire at turns 50, 100, 150, 200 and the end.
2. The same games in the original on cthis's PC, by script, with their autosaves kept; read with the same test.
3. Compare the spread of end turn, production, population, planets and treasury, turn by turn.
4. If the port falls behind: the turn and the figure it starts in, the cause in the original's code, the largest one
   fixed behind the next protocol (92), `driver.sh parity`. If it is chance: the figures here, and no rule changed.
5. Plan rows, handoff, one pull request.

## Outcome (2026-12-29)

**The port's empire does not fall behind. What QA saw is chance**, but the comparison turned up one fault in how a
new galaxy is made, which is fixed.

Played with QA's set-up: 60 games in the port to turn 265 (60 more to turn 400 before the fix), and in the original 22 games on
cthis's PC (most to turn 101, six on to turns 176 to 400) and QA's games 3 to 5. "Rank" is the chance that a game of the original
is above one of the port's, 0.50 when they are alike; z is its distance from that in standard errors.

| Our empire at turn | Original's games | Gross product | Population | Planets | Treasury | Technology |
|---|---|---|---|---|---|---|
| 25 | 24 | 0.47 (z -0.4) | 0.46 (-0.5) | 0.48 (-0.4) | 0.42 (-1.2) | 0.62 (1.7) |
| 50 | 25 | 0.52 (0.3) | 0.55 (0.7) | 0.49 (-0.2) | 0.48 (-0.2) | 0.59 (1.4) |
| 100 | 20 | 0.53 (0.4) | 0.59 (1.2) | 0.50 (0.0) | 0.51 (0.2) | 0.50 (-0.1) |
| 150 | 9 | 0.56 (0.6) | 0.59 (0.9) | 0.54 (0.3) | 0.58 (0.7) | 0.45 (-0.5) |
| 200 | 7 | 0.68 (1.5) | 0.68 (1.6) | 0.68 (1.5) | 0.67 (1.4) | 0.51 (0.1) |

* **Late turns**: seven games are too few to tell by themselves, so the original's own saves were played on in the port.
  Gross product, population and planets come out at 1.01, 0.98 and 0.98 of the original's from turn 150 to 200 (8 empires), and 1.04, 1.02
  and 1.01 from 200 to 250 (12 empires), in the middle.
* **The spread is wide in both**: the original's games on cthis's PC ended from production 250 (lost at turn 198) up; 18 of the port's 60 ended by
  turn 264, with production 4,429 to 49,647 and population 233 to 1,987. QA's five (28,213 to 130,879) are the upper part of it.
* **Production looked 1.3 to 1.6 times higher in the original** for our empire alone. That was the moment it was read: the original's
  autosave has the player's empire after its advisers have filled the queues, and production counts only what the queues can take. Read at that
  moment in the port too (`GameState::opened_for`), it is alike at every turn from 2 to 100 (z -1.5 to 0.7).

**Games without an end.** 32 of the port's 60 games had no winner at turn 400. In 19 of the 60 neither empire has a seat in
the Senate, so nobody can be elected, and with the New Orions there nobody wins by conquest. The seat is a coin toss at the start in the original too
(`0x405260`, [senate.md](../reverse-engineering/senate.md)) and seldom changes later. Of the original's games here, the one played long with neither
seated had no winner by turn 286, and two of the six with one seated had none at 400. QA's three whose saves were read had both seated. Not a fault.

**The fault.** The original rounds the number of black holes, neutron stars and wormholes up (`0x6c8610`, `0x6f3bb0`); the port cut it, so a
galaxy had about one too few of each. On 50 stars: systems 46.1 in the original, 47.7 in the port before and 46.4 after; wormholes 2.0, 1.0 and 1.7.
New games only, protocol 92; it changes whole games too little to see.

**Leads, not followed here**

* The original gives `DifficultyModifiers` to no empire in the local player's slot, auto-run or not
  (`0x685450`: the slot is not the local person's and the player's type is above 2). The port goes by who gives the orders, so on Medium and harder an
  auto-run empire gets the computers' bonus. On Easy the row does nothing, so these games are not touched by it.
  Followed and fixed since: [auto-run-difficulty-modifiers.md](auto-run-difficulty-modifiers.md), protocol 93.
* From the original's saves of turns 150 and 200, technology levels come out about 4% higher in the port 50 turns on, in all 20 empires. In whole
  games there is no such difference.
  Followed and corrected since: the port researched the Antaran field, which nobody has in the original ([late-technology.md](late-technology.md), protocol 136).

The tools are the ignored tests of `crates/moo3-sim/tests/whole_games.rs`; the scripts that play the original are in `MOO3_RE/whole92`.
