# Plan: weapons of a ground battle cost relations in 1.3 (row 10.16)

Bug 68 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31): nuclear, chemical and biological weapons
used in a ground battle cost relations, computer empires' own use included. Games of 1.3 only: the original's games and every older save play
as before, with the same dice and the same hash.

## What the original's code says

`0x5bed30` (culprit, row, planet, dice) was decompiled again for this (2027-01-01). Nothing calls it with rows 2 to 4.

* **The chance**, in a hundred: row 2 (nuclear) the people, row 3 (chemical) twice, row 4 (biological) three times. It is **one roll** of a
  chance that grows, not two or three rolls.
* **The people** are planet slot 19: everyone who **lives** on the planet. Our notes said "the people killed", which is the same only when
  the planet is destroyed. cthis's choice was worded from those notes (**A** below).
* **On its own planet** a culprit has half the chance, and the row's figures count half. Our notes missed this.
* **The roll** (`0x5befa0`): none at 100 or more, else `[1, 101)` and the chance must reach it. So a chance under 1 never passes.
* **Who minds:** every empire in contact with the culprit, the one it fights too. Two with a seat in the Senate take the `Senate` column,
  others `NonSenate`. Nothing reads the third, `SenateBanned`.

## The rule in 1.3

After the turn's ground battles, for each battle, the attacker first, and for each weapon the side had in play: the chance above, by
the people living on the planet, then the row for every empire in contact (`diplomacy::moral_outrage`).

## Our own choices

* **A. People living there, not people killed. This waits for cthis's answer** (asked 2027-01-01). The plan row says "by the people
  killed", from our wrong notes. The code does as the original's would until cthis decides: `ground::CHANCE_BY_PEOPLE_KILLED` is the one line to
  change, and the way not taken then goes. Both are measured below. By people killed each side answers for those its own shots killed.
* **B. Which people.** All on the planet as the battle began, before its collateral damage, whoever holds their region.
* **C. Several weapons** in one battle roll one by one, each for its own row.
* **D. When.** Right after the ground battles, once the capitals taken in them are settled. The original has no place for it.
* **E. Dice of its own** (`streams::OUTRAGE`), drawn only when a weapon was used: every other roll of the turn stays.
* **F. Order of the weapons.** The sheet has nuclear, chemical, biological; a side's flags are nuclear, biological, chemical.

## Steps

1. Tests first (`crates/moo3-sim/tests/ground_weapons.rs`), seen to fail.
2. `PastRules::weapons_anger_nobody` and `GameState::weapons_anger`, which asks it with the edition; the rule in `ground.rs`.
3. Measure: the same seeds with and without the rule, on the original's own rules.
4. The next protocol, a weapon in the kept 1.3 game, its two kept saves and the lines in `past-battles.txt` and `past-ruins.txt`.
5. Bug row, plan row, `ground-combat.md`, `save-format.md`, handoff.
6. Before the merge: the older saves, parity, and the client's planet screen tests.

## Measured, 2027-01-01

**How.** 12 seeds (1 to 12), 200 turns each, on the original's own rules: "2 Arm Galaxy, Large", eight computers of races 1 to 8, average
difficulty, version 1.3 as on main at protocol 158. A scratch program played each seed four times: without the rule, with it by people
killed, with it by people living there, and a control without it that has other dice from turn 31 on. All 48 are in `MOO3_RE/wmd1016/games`
(`ana.py` counts them).

### How often, and how many people

| | Without the rule | Control |
|---|---|---|
| Ground battles (one a turn) | 54 (4.5 a game) | 43 |
| Sides that used nuclear weapons | 13 of 108 | 11 of 86 |
| Chemical or biological | 0 | 0 |
| People living on those planets: mean, median, most | 4.6, 1.3, 25.8 | 19.1, 3.8, 91.3 |
| People the side itself killed: mean, most | 0.17, 1.7 | 0.32, 1.5 |

A computer never authorizes chemical or biological weapons, and draws nuclear ones one time in ten. 13 of the 24 uses were by the planet's
owner, who has half the chance.

**Anger to expect from these 24 uses** (the chances added up): by people living there **2.4**, one in ten games. By people killed
**0.03**, one in some 800.

### What followed

* **Both ways gave the same games**, for the same roll passed in both: seed 5, turn 168, a 1 in 100 against a chance of 25 (living) and 1
  (killed). In the other 11 seeds no anger followed and the games are the same turn for turn as without the rule.
* **The drop.** Four empires were in contact. Each one's `CRDipGon` reaction to the culprit fell by 25 and was back within three turns, as reactions
  climb 10 a turn. For one turn all four would not deal with it (`gave_up` from 3 sides to 7). The relation figure itself did not move: no row
  touches it.
* **Wars, treaties and alliances** of that game were the same for six turns more, then it drifted from its twin as any game does after one
  changed roll. Averages a game at turn 200, and the difference from without the rule (standard error):

| | Without | Living or killed | Control |
|---|---|---|---|
| Wars begun | 36.9 | +0.1 (0.1) | +2.9 (2.2) |
| Wars under way | 9.8 | +0.3 (0.3) | 0.0 (0.7) |
| Treaties | 6.3 | +0.1 (0.1) | -0.3 (0.6) |
| Of them alliances | 3.5 | +0.1 (0.1) | +0.6 (0.5) |
| Relation of a pair | -51 | -0.5 (0.5) | -1.6 (5.4) |

**So between computers the rule changes next to nothing, either way**: one game of 12 is too few to tell its effect on wars from chance.

### A person who uses all three

Not played, worked out from the rules. The side that killed 1.7 of 25.8 people with nuclear weapons and low collateral damage would have
killed about 8 with all three and high collateral (`battle_collateral`: 2.25 times for two more weapons, 2.25 for high). The chance that at least one
weapon is minded is then about 90% by people living there and 40% by people killed. On a colony of 2 people it is some 10% and next to none.
