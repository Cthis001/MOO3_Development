# Plan: is the lower food on KLACKON's turn 202 a rule or the dice? (row 9.8)

QA (2026-12-25, `VERIFICATION_B-20261225T143753.md`): from the original's turn 200
save, Achird I, Enzu IV and Enzu V grow less on turn 202 in the port, so gross product
and taxes are lower. The port's runs share their dice there, so they are one sample.

1. Read the original's own saves of turns 201 and 202 for what goes with the food.
2. Play the port from the turn 200 save over many seeds
   (`crates/moo3-sim/tests/food_spread.rs`) and see where the original's figures fall.
3. Inside the spread: chance. Outside: name the part of the formula. No rule is
   changed here.

## Result: the dice

The food follows the forced labourers alive in the farms and government areas as the
turn opens. Each may be lost at the end of a turn (`labour::expire`), and one lost
costs the same in both games: Enzu V grows 386.2 with one farm labourer fewer, in the
original's saves and in the port.

400 seeds, food on turn 202:

| Planet | Port: 5% / half / 95% | Original | Seeds within 1 | Port in QA's runs |
|---|---|---|---|---|
| Achird I | 47.9 / 56.7 / 56.9 | 57 | 71% | 48 (a farm labourer lost) |
| | | 51 (a government one lost) | 14% | |
| Enzu IV | 149.9 / 160.6 / 178.9 | 161 | 49% | 150 |
| Enzu V | 352.7 / 409.3 / 425.4 | 409 | 41% | 342 |
| | | 425 | 19% | |
| | | 386 | 5% | |
| | | 366 | 5% | |

Every figure of the original's runs lies inside the port's spread, and its commonest is the
port's middle on Enzu IV and V. QA's port runs drew an unlucky roll on all three planets.
Whether labourers are lost exactly as often as in the original is a separate question
([`9.8-forced-labourer-loss.md`](9.8-forced-labourer-loss.md)).
