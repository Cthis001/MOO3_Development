# Plan: computers weigh a battle rightly in 1.3 (row 10.11)

Four of the original's bugs, corrected in games of 1.3 by cthis's choice (2026-12-31), not parity:
[original-bugs.md](../original-bugs.md) rows 32, 33, 34 and 77. A game of the original's keeps its dice, results and hashes.
Network protocol 174, one `PastRules` entry, `PastRules::battles_weighed_wrongly`, asked by `GameState::weighs_battles`.

## The rules

1. **Missile racks and fighter bays count** in the damage a fleet is estimated to do (bug 34).
2. **A task force left without guns counts as having none** (bug 33): the estimate is stored also when it is nothing.
3. **Every ally's relations decide a retreat** (bug 32): the lowest casus belli and the highest border policy between any
   empire of the side and any of the enemy's.
4. **Strengths for choosing a mission scale by technology** (bug 77). Each empire's hull points count times the average, over
   the enemy's empires, of its technology factor as that enemy sees it.

### The technology factor

Read in the exe. `0x632550` and `0x6326e0` go through the side's task forces and system ships, and for each through the enemy's
empires `e`. `0x62d040(e)` gives `e`'s military AI, and `0x631f30`, asked of that AI about an empire `o`, gives how much `o`'s hull points count
for `e`. The factors are added and divided by the number of enemies. The one mistake is that `e` is passed for `o` too, and
`0x631f30` answers 1 for an empire asked about itself. With the ships' owner passed it is:

* level = 1 plus the levels in `Energ`, `MthCm` and `Const`; 200 for the New Orions and for ids past 31 (the Antarans, the Guardian).
* `v` = the owner's level over the enemy's. The factor is 1 when `v` is 1 or less, else `v - (v - 1) / 2`.

It is `military_ai::tech_factor`, which the draw of a target (`0x636880`) already asks the right way round. So of two empires only the one
ahead gains. The New Orions' level of 200 makes their ships count for much more early on: 10.5 times against an empire of level 10.

## Our own choices

The original gives no answer to these.

* **A rack** counts as a gun does: its warhead's accuracy and damage at 1700, times the missiles of a launch, over its reload time, while
  it has launches left. Guns count by their average over time too, loaded or not.
* **A bay** counts as the fighter it has aboard: that fighter's weapon as a gun, at 1700. Once launched, the fighter counts for itself, as
  it does in the original (kind 3), so the bay counts again only when it has the next one, 90 seconds later. Counting both would count one
  fighter twice. Counting a bay by its 90 seconds as a gun's delay would make a carrier's strength leap as it launches.
* **Missiles on their way** count for nothing, as before: they hit once.
* **Only the weighing changes.** The same query also tells whom a hiding task force hides from, how far apart a battle starts, the distance a
  task force keeps, and that one without guns hides. Those ask guns only, as before: they are about where ships
  go, and one with missiles alone is best off hidden.
* **The film** shows the same figure by the same function, with its own times as before (every 20 seconds, and not for a person's task
  force that only holds).

## Left as it is

* Sensors, ECM and cloaks do not count in the estimates or in the distance computers keep. A lead from row 10.8. The place for
  it is marked in `battle::damage_of`.
* Balance. One test for rows 10.6, 10.8, 10.11 and 10.35 together. The figures below are for that.

## Steps

1. The figures before, by the base build (protocol 171).
2. Tests that fail, then the rules. Each test also shows a game of the original's unchanged.
3. Protocol, past rule, kept saves; fmt, clippy, the touched tests.
4. Push, draft PR, report.
5. Measure, write the figures here, report. The older saves, parity and the merge wait for a word from the project.

## Figures

For the one balance test of rows 10.6, 10.8, 10.11 and 10.35. Nothing was changed for balance. Measured 2027-01-01 with
`MOO3_RULE=weigh` and `crates/moo3-sim/tests/recharge_battles.rs`, both sides by 1.3's rules (weapons at recharge, row 10.6), the same saves
and dice. "Chance" is the old rule once more on other dice. In brackets one standard error. Each fix alone is from a scratch copy that is not in
the repository. By the old rule this build gives the 388 battles of three dice exactly as the build of protocol 171 did.

In short: fleets with missiles or fighters stay and fight where they ran before, so battles are about 0.9 s longer and
cost the attackers about 2 ships in 100 more and the defenders about 4. Over whole games no figure can be told from chance.

### Battles of the long game

One turn from each of its saves that has a next one (71 files), with 24 dice. A figure is the sum over a die's 130 battles, the error is over the dice.
The attacker is the side that did not hold its place as the battle began.

| A die | Before | After | After less before | Chance less before |
|---|---|---|---|---|
| Battles | 129.8 | 129.7 | -0.1 (0.1) | 0.0 (0.5) |
| Won by the attacker | 96.2 | 97.1 | +0.9 (0.2) | -0.4 (0.4) |
| Won by the defender | 31.4 | 30.6 | -0.8 (0.2) | +0.7 (0.4) |
| Won by nobody | 2.3 | 2.0 | -0.3 (0.1) | -0.4 (0.3) |
| Mean length (s) | 26.0 | 26.8 | +0.9 (0.1) | -0.4 (0.2) |
| Ships lost, attackers | 100.8 | 103.0 | +2.2 (0.8) | 0.0 (2.2) |
| Ships lost, defenders | 58.5 | 60.6 | +2.1 (0.7) | -1.1 (1.1) |
| Battles the attacker broke off | 9.1 | 7.7 | -1.4 (0.3) | +0.1 (0.6) |
| Battles the defender broke off | 13.2 | 13.0 | -0.2 (0.2) | -0.2 (0.4) |
| Ships that retreated, attackers | 16.0 | 12.5 | -3.5 (0.8) | +0.5 (1.7) |
| Ships that retreated, defenders | 21.2 | 20.6 | -0.5 (0.5) | -0.6 (0.8) |
| Planets beaten | 1.7 | 2.1 | +0.4 (0.1) | +0.3 (0.2) |
| Volleys | 14,915 | 15,588 | +673 (111) | -439 (192) |

Of the battles alike at the start 54 of 3,105 end otherwise by the rule, and 58 of 2,986 by other dice. Battles with guns alone (891) all end as before.

Each fix alone, less before:

| | Racks and bays (34) | No guns left (33) | Allies (32) | Technology (77) |
|---|---|---|---|---|
| Won by the attacker | +0.8 (0.2) | 0 | 0 | 0 |
| Mean length (s) | +1.2 (0.1) | 0 | 0 | +0.1 |
| Ships lost, attackers and defenders | +2.9 (0.9), +4.0 (0.7) | 0, -0.1 (0.1) | 0, 0 | 0, 0 |
| Battles broken off, attackers and defenders | -2.0 (0.3), -1.4 (0.2) | 0, 0 | 0, 0 | 0, 0 |
| Planets beaten | -0.1 (0.1) | 0 | 0 | +0.4 (0.1) |
| End otherwise, of 3,116 | 60 of 3,101 | 1 | 0 | 0 |

So nearly all of it is the racks and bays: fleets with missiles or fighters stay where they ran before. Bug 33 alone does next to nothing. With the racks counted
it matters, for then a fleet that has shot its missiles is seen to be harmless: the defenders break off 1.4 battles fewer by the racks alone,
and as often as before by all four. That is the likely reason, it was not traced in single battles. Bug 32 alone changed no battle of these saves, so it is shown by its test alone.

These saves have a person in the game, whose battles go by the scheduler: 127 of them met on 24 dice, 89 never fought and 72 sides on an assault, by either rule.

### Whole games

96 new games of computer empires alone, to turn 150, by either rule on the same seeds, and by the old rule on other dice. A figure is the mean of a
game, in brackets one standard error; the differences are seed by seed.

| A game | Before | After | After less before | Chance less before |
|---|---|---|---|---|
| Wars begun | 27.15 (1.17) | 26.76 (1.10) | -0.39 (0.68) | -0.86 (0.89) |
| Wars over | 21.06 (1.02) | 20.74 (0.97) | -0.32 (0.61) | -0.68 (0.80) |
| Wars won | 0.08 (0.03) | 0.11 (0.03) | +0.03 (0.04) | -0.01 (0.04) |
| Planets taken | 1.22 (0.21) | 1.27 (0.20) | +0.05 (0.26) | -0.10 (0.26) |
| Battles | 273.0 (9.3) | 272.8 (9.1) | -0.2 (6.4) | +16.5 (7.7) |
| Battles with a retreat | 60.8 (2.4) | 64.2 (2.2) | +3.4 (1.9) | +2.2 (2.2) |
| Battles at a planet | 202.7 (7.9) | 201.0 (7.0) | -1.7 (6.2) | +12.2 (7.5) |
| Ships lost | 498.1 (16.8) | 492.9 (16.1) | -5.2 (12.1) | +20.5 (14.6) |
| Ships that retreated | 222.3 (10.3) | 245.6 (10.2) | +23.3 (10.1) | +16.8 (12.2) |
| Empires dead | 0.24 (0.06) | 0.25 (0.07) | +0.01 (0.09) | +0.03 (0.09) |

Nothing here can be told from chance. The ships that retreated are 2.3 standard errors up, but that is one of ten figures, and other dice move
it nearly as far. Battles refused could not be measured: a battle is called off only where a person is in the game.

Fixes alone, less before, on the same 96 seeds. Technology (77) alone was not measured over whole games; the run was stopped for the long checks.

| A game | Racks and bays (34) | No guns left (33) | Allies (32) |
|---|---|---|---|
| Wars begun | +0.20 (0.72) | +0.01 (0.23) | -0.09 (0.14) |
| Wars over | +0.27 (0.66) | 0.00 (0.20) | 0.00 (0.08) |
| Planets taken | -0.30 (0.20) | -0.12 (0.13) | +0.01 (0.03) |
| Battles | -1.5 (5.9) | -0.3 (2.9) | +1.1 (1.1) |
| Battles with a retreat | +4.3 (2.0) | +1.2 (0.9) | +0.3 (0.3) |
| Ships lost | -4.8 (11.5) | +6.5 (5.8) | +1.4 (2.9) |
| Ships that retreated | +18.4 (10.3) | +7.1 (4.4) | +0.2 (2.3) |
| Empires dead | +0.01 (0.07) | +0.02 (0.03) | +0.02 (0.02) |

None of these can be told from chance. If more ships do retreat, it comes with the racks and bays.
