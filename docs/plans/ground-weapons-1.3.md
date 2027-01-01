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
