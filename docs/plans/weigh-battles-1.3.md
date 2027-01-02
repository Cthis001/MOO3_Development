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
