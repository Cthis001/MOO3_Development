# Plan: the technologies a new game starts with (row 8.12)

QA, 2026-12-29, build f4c17cbc, one new Nommo game in each: the original's design page opened on Titanium "No Armor" (10 AU,
100 points), the port's on "Very Light Armor" (8 AU, 50 points). ECCM I was known only in the port, Improved Thrusters only in
the original. The original's save showed the original's figures in the port.

## Steps

1. Find how the original gives a new game its technologies.
2. Count them in the original's turn 1 saves and in many new games of the port, race by race.
3. Match the rule only if the odds differ.

## Outcome (2026-12-29)

**Chance, with the same odds in both. Nothing changed.** `0x55a720` rolls a d100 for every technology not marked `KEEPTHIS`,
for every empire, under the race's chance ([research.md](../reverse-engineering/research.md)). Six of those need no research, so
an empire has them from turn 1 or never. The port does the same (`projects::trees`).

145 new games of the original (530 empires; the players all Human) against 1,600 of the port (6,400 empires):

| Known on turn 1 | Original | Port |
|---|---|---|
| Very Light Armor | 78% | 79% |
| Light Armor | 75% | 78% |
| ECM I | 79% | 79% |
| ECCM I | 78% | 79% |
| Fighter Mass Driver | 78% | 78% |
| Spinal Mount | 74% | 79% |

The mix of races is not the same, which is what sets Spinal Mount apart. Against each empire's own chance, all six are within
1.8 standard deviations, and so is every mix of the two armors (neither of them: 39 seen, 30.2 to be expected, 1.7). Over all 353
technologies that are rolled, weapon modifications aside, the original's spread about the port's odds is what chance gives
(0.98 standard deviations).

* **By race**, the share of technologies in the tree agrees within 1 point for the 14 races the original's games had:
  65% to 89%. A Nommo has 66 + 24, so 89%. 31 empires of the original's games were Nommo, all computers: 89.6% of
  the technologies in their trees (89.1% in the port), and 4 of the 31 without Very Light Armor.
* **Players** roll like computers: the Human players have the share of their race, and so do those of kept saves with Klackon,
  Evon, Sakkra and (one game, 2.6 standard deviations low) Ithkul players. No game with a Nommo player was at hand.
* **For a Nommo**, 1 game in 9 has no Very Light Armor. Ship Design then opens on Titanium with no thickness
  ([bug 208](../original-bugs.md)), as QA saw.
* **Improved Thrusters** needs Energy level 5 and is never given at the start; 2 of 530 empires had it from an early find, and
  14 of 6,400 in the port. Some technology beyond the usual is known on turn 1 by 7.5% of empires in both.
