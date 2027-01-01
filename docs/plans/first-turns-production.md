# A planet's production in the first turns (row 7.4)

QA set a new Sakkra game and a young colony against the original (build ab9716e6, protocol 159). Two places part:

* **A.** Ursula IV, turn 1, the same save loaded in both: production 86 | 50, research 23 | 75, expenses 279 | 346 AU
  (original | port). One turn on: 79 | 109, 33 | 27, 264 | 385. Turns 11 and 15 are the same.
* **B.** One turn from turn 80 of a Human game: Ssla III (6 people) industry 83 | 72, income 401 | 371; the home planet
  Ssla VII income 1483 | 1455, people 29 | 28.

Goal: say for each whether it is dice, something worked out on loading, or a rule, and mend it in games of the
"Original" version if it is a rule. Tribute (PR 906) is left out.

## Steps

1. Load each of QA's saves in the port with many dice; look for the original's figures among the results, and for
   what the planet's build queues hold when they come out.
2. Play one turn from every original save (Sakkra 1 to 15, Human 15 to 100) with many dice and set each own planet's
   industry, income, people and expenses against the next save. A figure no die reaches is a rule.
3. Play several turns on, for a figure that should be cleared every turn.
4. For what no die reaches: name the first figure that parts, put the original's value in, and read the original's
   function for it. No fix before the cause is proven.
5. If a turn rule changes: a failing test, the fix, a past rule for older saves, protocol 165, a kept save, parity.
   If none does: the figures here, no code changed.
6. Plan row, handoff, one pull request.

## Outcome (2027-01-01)

**Both are chance, by two separate causes. No rule and no code changed; protocol 165 stays free.**

**A. An area queued by dice.** As the turn opens, also on a loaded save, the viceroy fills an empty place in the home planet's
improvement queue. What it queues sets the production points, and the money left sets the research points. The turn 1 save
loaded with 200 dice gives only these two sets of figures:

| Queued first at Ursula IV | Loads | Production | Research | Expenses |
|---|---|---|---|---|
| Mine (what QA's port shows) | 70% | 50 | 75 | 346 |
| Government or Military (QA's original: Military) | 30% | 86 | 23 | 279 |

One turn on, 100 dice give both 79, 33 and 264 (the original) and 109, 27 and 385 (QA's port). So the figures are no
different after a load than after a turn; the original too shows a queue its viceroy has just filled.

**Is the area drawn with the same odds?** 101 new games of the original have saves of turns 1 and 2. What the home planet
queued first, against 12 dice of the port for each:

| | Mine | Industry | Government | Farm | Military | Research |
|---|---|---|---|---|---|---|
| 630 computer empires, original | 261 | 245 | 68 | 35 | 16 | 5 |
| The port expects | 263.2 | 241.2 | 64.3 | 37.3 | 19.9 | 4.0 |

Every kind is within one standard deviation.

**The player's home planet, looked at by itself.** 104 new games: the 100 older ones (92 Human, 8 Klackon) and four of QA's. Each game's
pick is set against that planet's own odds in the port, from 272 dice or more.

| QA's new games | The port draws | The original drew |
|---|---|---|
| Sakkra, Ursula IV | Mine 68%, Government 27%, Military 5% | Military |
| Meklar, Cussewago IV | Farm 64%, Mine 31%, Government 2%, Military 2% | Farm |
| Trilarian, Tefnut VII | Mine 65%, Government 30%, Military 5% | Mine |
| Ithkul, Malus VII | Mine 70%, Government 23%, Military 7% | Government |

* These four are ordinary: 2 are not the likeliest pick where 1.32 are expected (40% by chance). That the port showed a mine in all four comes
  up once in ten such sets. Its dice come from each save's own seeds and differ between the four.
* The 100 older games have another likeliest pick: a Human or Klackon home begins with Industry in 98.7 of 100 loads. There the original
  picked something else 4 times where 1.28 are expected (3% by chance); all 104 together come to about 2%.
* Turns 2 to 4 of 74 games, 168 draws with 40 dice each: 39 not the likeliest, 41.6 expected.

**Settled with the original's own dice.** The original starts the player's stream anew as the turn opens (`0x654780`, `0x4ae700`) from the
seeds in the save, and the home planet's draw is the first thing that rolls on it. Those dice, rolled over the port's weights, give the
original's pick in **104 of 104** games, the unlikely ones included. With another game's dice 94 to 101 match, as most homes take
Industry anyway, and never more than 5 of the 8 that tell (the four unlikely ones and QA's four). So the weights are the original's,
and the odd picks were luck.

**When it is drawn.** Not as the game is made. The turn 1 autosave is written first, with an empty queue; the advisers run as the turn opens
(`0x4ac4b0`), after a load too. A player's and a computer's empire go through the same steps up to there. The port does the same at the same
moment. So the original shows one and the same area each time a save is loaded: QA's pictures of Malus VII and Cussewago IV are alike live
and loaded. The port has other dice, so it may show another one.

**B. Two forced labourers.** The original's save of turn 81 has two that turn 80 had not: one in an Industry area of Ssla III, one on a
farm of Ssla VII. Both where they come from and where they go is dice ([forced labour](../reverse-engineering/forced-labour.md)), and
[an earlier count](flu-rates.md) found them as often in both games. Of 60 dice:

* Ssla III makes the original's industry (83.323) and 1,258 AU in 3, the rest 72.129. Two of the 3 also have its income, 401.
* Ssla VII makes the original's food and gross product (5,184) in 2, with an income of 1,476 and 1,479 against 1,483.
* Ssla VII's people lie between 28.4 and 28.8, so 28 or 29 on the screen is chance as well.

**Every save one turn on.** 99 turns: Sakkra 1 to 14 with 60 dice, Human 15 to 98 with 30, and 200 more for the turns with a miss.

* Sakkra: industry, test tubes, food, minerals, gross product, income, people, unrest and bank are among the dice on all 14 turns.
* Human, 124 planet turns: industry is reached on 122 with 30 dice, gross product on 118. With 230 dice three turns keep a figure no
  die gave, each with a cause that is dice:
  turn 53, two new labourers at once, each of whose figures comes up by itself;
  turn 59, a random event (test tubes per person x 0.75 for 11 turns);
  turn 88, a revolt that destroyed most of Ssla VII's areas at once.
* A planet's tax rate looks a turn off, as the port has already opened the next turn: against the save after that it is right on all 122.

**Several turns on.** The Sakkra game played from turn 1 to 15 with 40 dice: industry, test tubes, gross product, people and bank stay inside the
port's range every turn (turn 15: industry 120.7 in 81.9 to 138.9, bank 930 in 698 to 1,164). Nothing drifts.

QA had turns 11 and 15 the same because little is left to dice there: no area is queued any more. All 60 dice load turn 15 with the
same figures, and 52 of 60 give the same production, research, expenses and bank on turn 11.

The probes are in `MOO3_RE/first_turns`: `ft_probe.rs` (any save, raw, loaded or played on with many dice), `cmp.py`, `scratch/zz_all.rs` with
`allcmp.py` (first areas of every empire), `fit.py`, `four.py`, `later.py` (the odds of the player's picks), `exact.py`, `control.py`
(the original's own dice), all with `queue87/dice_patch.py` in a scratch copy of `state.rs`.
