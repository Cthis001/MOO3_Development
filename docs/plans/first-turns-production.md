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

Every kind is within one standard deviation. The persons' homes alone are less even: without the Sakkra game, 4 of 100 did not
begin with Industry where 72 dice each expect 1.2, which chance gives in 1.7% of cases. The three rare picks among them came up in
7, 7 and 26 of 200, 200 and 600 dice. It is the same draw as the computers', so this is taken for luck.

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
`allcmp.py` (first areas of every empire), all with `queue87/dice_patch.py` in a scratch copy of `state.rs`.
