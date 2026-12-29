# Plan: a young colony's expenses and most people (row 7.14)

QA (2026-12-28, build 6c954e47) loaded the original's turn 6 save `qaB_std_t6.gam` (KLACKON, Hard) in both
games and looked at Tiam II, a colony of 1 unit of people:

| | Original | Port |
|---|---|---|
| EXPENSES just loaded | 136 AU | 130 AU |
| Ending bank just loaded | 117 | 123 |
| EXPENSES a turn later | 201 | 207 |
| Starting bank a turn later | 189 | 195 |
| Population just loaded | 1 / 80 | 1 / 80 |
| Population a turn later | 2 / 76 | 2 / 80 |

## Steps

1. Print what each figure is made of in the port: expenses line by line, queues, each region's people and limit.
2. Load the save with 40 other dice, and play the turn with them: which figures move?
3. For what no dice give, read the original's code and find where the port leaves it.
4. A failing test first, then the change. A turn rule gets the next network protocol (82) and keeps the old rule
   for older games; a figure only shown gets neither.
5. Tests, `driver.sh parity` if a turn rule changed, notes, one pull request.

## Outcome (2026-12-28)

**Expenses are chance; the most people were a rule the port had left out.**

* **EXPENSES** are the building the planet's shares buy and the clean-up it brings. As a loaded turn opens the
  viceroy may put a ship in the military queue, by dice, in both games. Without one the port pays 122 + 8 = 130 AU;
  with one 125 + 11 = 136 AU and an ending bank of 117, the original's figures. It did so with 58 of 240 dice, and all
  58 went on to EXPENSES 201, starting bank 189 and ending bank 192 a turn later, again the original's. Nothing changed.
* **The most people** gave 79.76 with all 240 dice before the change, so 76 was no chance. The growth spill first asks
  every region how full it is. An empty one answers for no species (5.25 to 7.5 here, by its ecosystem, instead of
  8.5 to 11.0) and keeps that answer until the next turn starts, also when growth moves in a moment later
  ([`population.md`](../reverse-engineering/population.md), "What an empty region remembers"). The port had this for
  settlers from migration only.
* With it, the 35 dice of 240 that move Tiam II's growth into a second region give 76.2 to 76.5: 30 of them read 76,
  five (the two regions of the poorest ecosystem) 77. The others still read 80. The original's turn was one of the 30's kind.
* It counts within the turn too, when migration weighs that region after the spill, so this is network protocol 82;
  earlier saves go by `PastRules::spills_forget`.
