# Plan: an empire under very high taxes falls as the original's does (row 7.14)

QA (2026-12-27, item 323): the KLACKON turn 200 save with the empire's rate at 30% and the
systems' at 20%. The port makes about half the original's food and bank gain on turn 201, and
its empire falls two turns later.

## Steps

1. Replay the turns on main (`crates/moo3-sim/tests/high_taxes.rs`) over several dice.
2. Trace what still differs. **Found**: the original settles each planet's unrest in the last step
   of its star's turn (planet slot 358, `0x699150`, ends with slot 359, `0x699630`), after every
   empire's planets have worked and paid (`0x4ac190`). The port rolled it before they worked, so
   a region worked in its new state a turn too early.
3. A failing test, then the port's order changed: work, taxes, growth, unrest.
4. Earlier saves load: `PastRules::unrest_before_work`, the next network protocol, a kept save.
5. Replay again, `driver.sh parity`, notes, plan row, handoff, one pull request.

## Outcome (2026-12-27)

Food made/needed, and what the bank gained on the top bar. The port's figures are from 6 dice, the
turn of the fall from 12; its bank column is the taxes that came in.

| Turn | Original (two runs) | Port before | Port now |
|---|---|---|---|
| 201 | 1.7k/1.1k, +100.2k | 661 to 943/1.1k | 1656 to 1678/1106, taxes 142k |
| 202 | 676/1.1k, +44.2k and 671/1.1k, +44.1k | 168/1.0k (QA) | 769 to 827, taxes 89k |
| 203 | 214/669, -4 and 143/541, -721 | 7/435 (QA) | 129 to 245, taxes 47 to 53k |
| 204 | fallen | plays on | fallen, with all 12 dice |
| 205, 206 | | falls | |

Two causes:

1. **The order of a turn**, as in step 2.
2. **A planet that changes hands keeps no revolt.** Planet slot 138 (`0x693c90`) sets the new
   owner, and each region's set-owner (`0x6bca90`) puts a region that was another empire's at
   Unrest2. An heir (`0x6761d0`), a new empire (`0x4adbf0`, `0x675c00`) and a gift all go through
   it. In the original's saves Que II and Tegmine III show it: calm the turn before they were given,
   Unrest1 and 2 the turn after. In the port they stayed in revolt, broke away again the next turn
   and went back to the empire they had left, which kept it alive.

The same protocol covers both. A new game ages the galaxy once as it is made, so its start goes by
the build too. The parity check passes, and more of the long game's figures match than before
(planet income, gross, research and industry, the empires' taxes and treasuries).
