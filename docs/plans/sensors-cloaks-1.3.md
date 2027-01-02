# Plan: sensors, ECM and cloaks count in 1.3 (row 10.8)

cthis's choice (2026-12-31), not parity. In the original a part's first modifier never counts in a space battle (`0x520260`,
[original-bugs.md](../original-bugs.md)), and sensors, ECM and cloaks have theirs first. In a game of 1.3 they count. A game of the
original's keeps its dice and hashes. Network protocol 180, `PastRules::range_parts_idle`, asked by `GameState::range_parts_count`.

## What the original does with the two figures

Read in the decompiled and machine code, 2027-01-01. The details are in
[combat-and-columns.md](../reverse-engineering/combat-and-columns.md), "Sensors, ECM and cloaks".

* A ship's hull (`tSC_Hull`) holds five multipliers that start at 1: `OffTgtRg` (`+0x18`), `MaxAccry` (`+0x20`), `NearDamg` (`+0x28`), `FarDamag`
  (`+0x30`) and `DefTgtRg` (`+0x38`). Every part multiplies once, however many of it the design carries; different parts multiply each other.
* **Seeing** (`0x5523d0`) uses both. A task force looks with the smallest `OffTgtRg` of its ships and is seen by the largest `DefTgtRg`.
* **Hitting** (`0x46f660`, `0x53f890` case 4) uses `DefTgtRg` of the very ship fired at: the distance is multiplied by it, for the chance to hit and for
  the damage.
* **Sensors never help to hit in the original**, and would not if their modifier counted. The hull has an answer for a shot (`0x53f7f9`: the
  distance times `OffTgtRg`, and the three others), but a shot is only ever sent to the gun that fires it. The same for the computer's estimate (`0x53f7af`).

## The rules

Two things differ from the original's figures, both in `Design::range_parts` (`crates/moo3-sim/src/fleet.rs`) and nowhere else:

* **An eighth of the strength.** Each part's figure is halved in strength three times (`RANGE_PARTS_HALVED = 3`): three square roots, its eighth root. The
  parts keep their order, and a sensor makes up for a cloak in the same proportion as before. 0 is the original's own figures.
* **Only the best of each kind counts**: the best sensor or ECCM, and the best ECM or cloak. In the original different parts multiply each other.
  All nine ECM and cloaks would make 2.5 even at an eighth, a sure win again, and the four cloaks 2.0; they are cheap and small. A task force already goes by its
  best ship when it looks and hides, so this is the same idea. Of 712 computer designs with such a part, in two of the original's saves, 702 have just one.

| Part | Original | In 1.3 | | Part | Original | In 1.3 |
|---|---|---|---|---|---|---|
| ECM I | 1.12 | 1.014 | | Sensor I | 0.85 | 0.980 |
| ECM II | 1.17 | 1.020 | | Sensor II | 0.79 | 0.971 |
| ECM III | 1.33 | 1.036 | | Sensor III | 0.63 | 0.944 |
| ECM IV | 1.6 | 1.061 | | Sensor IV | 0.46 | 0.907 |
| ECM V, Cloaking Device | 2.2 | 1.104 | | Sensor V | 0.25 | 0.841 |
| Phased Cloaking | 3.3 | 1.161 | | ECCM I, II | 0.87, 0.81 | 0.983, 0.974 |
| Reactive Cloaking | 4.95 | 1.221 | | ECCM III, IV | 0.67, 0.5 | 0.951, 0.917 |
| Ghost Device | 7.425 | 1.285 | | ECCM V | 0.3 | 0.860 |

1. **Seeing**: the 75% becomes `75% / (looker's OffTgtRg x target's DefTgtRg)`, at most 100%. What is added near by and taken off far away is as before, by the
   true distance.
2. **Hitting**: the distance of a shot is multiplied by the target ship's `DefTgtRg`, and by the firing ship's `OffTgtRg`. The second goes beyond the
   first-modifier mistake: it is the hull's own answer, which the original never asks for, so mending the mistake alone would leave it out.
   Without it an ECM would have no counter when shots are fired, and row 10.8 says sensors weigh both. Measured both ways below.
3. **The computer's estimates** (`battle::damage_of`, by which a side decides to retreat) move the guns' distance, 1700, in the same way: by the ships' own
   sensors and by the mean of what the enemies still there hide with. What racks and bays launch fires from close by and is estimated as before.
   The box of a film shows the same figure.
4. Missiles, fighters and planets have 1 for both, moons too (`0x5238c0`, `0x520e80`): they have no parts. Space bases are ships and have theirs.

## Left as they are

* Whether a gun is ready, in reach or may fire at all goes by the true distance, as in the original (case 3). A gun can so fire and have no chance.
* Where the computer's ships stop knows nothing of these parts (the original's do not either). Its designs do take sensors and ECM, as before.
* Detection works only in battles someone plays or watches.

## The parts

`OffTgtRg`: Sensor I to V 0.85, 0.79, 0.63, 0.46, 0.25; ECCM I to V 0.87, 0.81, 0.67, 0.5, 0.3.
`DefTgtRg`: ECM I to V 1.12, 1.17, 1.33, 1.6, 2.2; Cloaking, Phased, Reactive Cloaking and Ghost Device 2.2, 3.3, 4.95, 7.425.

Every part with a modifier, in the order the original's saves keep them:

| Parts | First | Second |
|---|---|---|
| the 10 above with `OffTgtRg`, ECM I to V | the range | none |
| the 4 cloaks | `DefTgtRg` | `Cloaking` (the galaxy map's; a battle does not read it) |
| Troop Pod, Colony, Outpost, Ship Labs | `TrpCap`, `Colony`, `Outpost`, `RsrchVal` | none |
| Bridge, Crew Quarters, Life Support, the warp drives | `UniSpace` | none |
| Stellar Converter | `PntDstWp` | none |

The builder reads five tags: the two ranges, `MaxAccry`, `NearDamg` and `FarDamag`. No part has one of the last three, so nothing but the 19 range parts changes
by the fix, and no second modifier counts today. Weapon and missile modifications go into the weapon's own figures in the designer.
The builder leaves out a design's first item too. That is always the empty space (`tShipEmt`; all 1,517 designs looked at).

## Worked examples

By the original's own figures, one part each.

The chance to see in a hundred, at 2000 / 8500 / 15000:

| Looker | no ECM | ECM I | ECM III | ECM V or Cloak | Phased | Reactive | Ghost |
|---|---|---|---|---|---|---|---|
| no sensor | 100/75/62 | 100/67/54 | 96/56/43 | 74/34/21 | 63/23/10 | 55/15/2 | 50/10/0 |
| Sensor I | 100/88/75 | 100/79/66 | 100/66/53 | 80/40/27 | 67/27/14 | 58/18/5 | 52/12/0 |
| Sensor III | 100/100/87 | 100/100/87 | 100/90/77 | 94/54/41 | 76/36/23 | 64/24/11 | 56/16/3 |
| Sensor V | 100/100/87 | 100/100/87 | 100/100/87 | 100/100/87 | 100/91/78 | 100/61/48 | 80/40/27 |

The chance to hit in a hundred with a Phasor (70 up to 4500, nothing from 17583), at 2000 / 4500 / 8500:

| Shooter | no ECM | ECM I | ECM III | ECM V or Cloak | Phased | Reactive | Ghost |
|---|---|---|---|---|---|---|---|
| no sensor | 70/70/49 | 70/67/43 | 70/62/34 | 70/41/0 | 59/15/0 | 41/0/0 | 15/0/0 |
| Sensor I | 70/70/55 | 70/70/51 | 70/67/43 | 70/49/9 | 64/27/0 | 49/0/0 | 27/0/0 |
| Sensor III | 70/70/65 | 70/70/62 | 70/70/56 | 70/61/31 | 70/44/0 | 61/19/0 | 44/0/0 |
| Sensor V | 70/70/70 | 70/70/70 | 70/70/70 | 70/70/69 | 70/70/57 | 70/64/38 | 70/49/10 |

## Steps

1. 1.3 hashes of today in `tests/saves.rs`, with ships that carry a sensor and an ECM.
2. Tests that fail, then the rule.
3. Protocol 180, one `PastRules` entry, `rules-180*.moo3save`, the lines of `past-battles.txt` and `past-ruins.txt`.
4. Measure: the original's saves, watched battles, then part by part in even battles. Name what is too strong; cthis decides what to tone down (an eighth, 2027-01-02).
5. Tone them down in one place, measure again, and rewrite the kept saves (they came out the same).

## Figures

Measured before row 10.11 and before computers weighed these parts in their estimates.

From `part_by_part` in `crates/moo3-sim/tests/recharge_battles.rs`: ten ships against ten of the same design from the long game, one side fitted
with the part, 200 battles for each line with sides and dice changing. Each cell is the battles in a hundred that the fleet with the
part wins, then the ships it loses / the other side loses in a hundred. A few battles have no winner, so 49 or 50 is even.

Guns that reach 6200, nobody watches:

| The fleet has, against a plain one or as said | Original figures | Half | A quarter | **An eighth** |
|---|---|---|---|---|
| Nothing on either side | 49 (77 / 77) | 49 (77 / 77) | 49 (77 / 77) | 49 (77 / 77) |
| The same, other dice | 49 (76 / 76) | 49 (76 / 76) | 49 (76 / 76) | 49 (76 / 76) |
| ECM I | 72 (58 / 89) | 62 (67 / 81) | 61 (70 / 83) | 53 (73 / 79) |
| ECM II | 77 (54 / 91) | 65 (63 / 86) | 60 (68 / 82) | 52 (74 / 80) |
| ECM III | 92 (36 / 97) | 76 (55 / 90) | 66 (64 / 83) | 58 (70 / 81) |
| ECM IV | 98 (12 / 99) | 86 (45 / 94) | 72 (58 / 88) | 64 (66 / 82) |
| ECM IV against Sensor IV | 12 (95 / 45) | 14 (94 / 48) | 26 (89 / 60) | 38 (81 / 68) |
| ECM V or Cloaking Device | 100 (1 / 100) | 98 (18 / 100) | 82 (50 / 92) | 72 (58 / 88) |
| Cloaking Device against Sensor III | 94 (28 / 97) | 76 (54 / 90) | 64 (63 / 85) | 58 (70 / 81) |
| ECM V against Sensor V | 12 (95 / 45) | 12 (95 / 46) | 15 (94 / 48) | 28 (88 / 60) |
| Phased Cloaking | 100 (0 / 100) | 100 (6 / 100) | 93 (31 / 97) | 78 (54 / 92) |
| Phased Cloaking against Sensor IV | 98 (16 / 100) | 81 (49 / 92) | 73 (58 / 89) | 62 (67 / 82) |
| Reactive Cloaking | 100 (0 / 100) | 100 (1 / 100) | 98 (18 / 99) | 83 (48 / 92) |
| Reactive Cloaking against Sensor IV | 100 (1 / 100) | 97 (16 / 100) | 82 (49 / 92) | 71 (59 / 88) |
| Ghost Device | 100 (0 / 100) | 100 (0 / 100) | 100 (9 / 100) | 92 (39 / 96) |
| Ghost Device against Sensor III | 100 (0 / 100) | 100 (2 / 100) | 98 (18 / 99) | 80 (50 / 92) |
| Ghost Device against Sensor V | 100 (6 / 100) | 94 (30 / 98) | 77 (55 / 90) | 65 (63 / 86) |
| All nine ECM and cloaks | 100 (0 / 100) | 100 (0 / 100) | 100 (9 / 100) | 92 (39 / 96) |
| Sensor I | 84 (48 / 94) | 76 (58 / 90) | 58 (70 / 81) | 55 (74 / 79) |
| Sensor III | 88 (45 / 95) | 88 (44 / 94) | 82 (51 / 94) | 70 (62 / 88) |
| Sensor V | 88 (45 / 95) | 88 (45 / 95) | 88 (45 / 95) | 86 (47 / 94) |
| Sensor V and Ghost Device | 100 (0 / 100) | 100 (0 / 100) | 100 (4 / 100) | 96 (23 / 98) |

Guns that reach 12000, a watched battle, where ships have to be seen as well:

| The fleet has, against a plain one or as said | Original figures | Half | A quarter | **An eighth** |
|---|---|---|---|---|
| Nothing on either side | 50 (64 / 64) | 50 (64 / 64) | 50 (64 / 64) | 50 (64 / 64) |
| The same, other dice | 50 (63 / 63) | 50 (63 / 63) | 50 (63 / 63) | 50 (63 / 63) |
| ECM I | 66 (50 / 76) | 58 (58 / 71) | 56 (60 / 69) | 50 (64 / 65) |
| ECM II | 74 (43 / 83) | 60 (56 / 71) | 56 (60 / 69) | 52 (63 / 67) |
| ECM III | 86 (26 / 90) | 69 (45 / 79) | 58 (58 / 71) | 56 (60 / 70) |
| ECM IV | 96 (10 / 98) | 82 (30 / 88) | 68 (49 / 77) | 60 (58 / 73) |
| ECM IV against Sensor IV | 12 (93 / 31) | 27 (82 / 46) | 42 (72 / 58) | 46 (68 / 62) |
| ECM V or Cloaking Device | 100 (1 / 100) | 92 (16 / 95) | 75 (37 / 83) | 62 (52 / 74) |
| Cloaking Device against Sensor III | 94 (18 / 95) | 77 (39 / 84) | 62 (55 / 72) | 55 (60 / 68) |
| ECM V against Sensor V | 6 (97 / 18) | 14 (93 / 32) | 28 (82 / 46) | 40 (73 / 58) |
| Phased Cloaking | 100 (0 / 100) | 99 (4 / 99) | 90 (22 / 93) | 74 (43 / 81) |
| Phased Cloaking against Sensor IV | 93 (13 / 95) | 78 (36 / 85) | 62 (53 / 74) | 56 (60 / 69) |
| Reactive Cloaking | 100 (0 / 100) | 100 (1 / 100) | 93 (15 / 95) | 75 (37 / 84) |
| Reactive Cloaking against Sensor IV | 100 (1 / 100) | 92 (14 / 95) | 80 (34 / 86) | 60 (54 / 73) |
| Ghost Device | 100 (0 / 100) | 100 (0 / 100) | 96 (8 / 98) | 84 (29 / 88) |
| Ghost Device against Sensor III | 100 (0 / 100) | 100 (1 / 100) | 92 (16 / 96) | 75 (38 / 84) |
| Ghost Device against Sensor V | 100 (3 / 100) | 89 (22 / 93) | 75 (41 / 83) | 60 (55 / 72) |
| All nine ECM and cloaks | 100 (0 / 100) | 100 (0 / 100) | 96 (8 / 98) | 84 (29 / 88) |
| Sensor I | 74 (45 / 83) | 61 (56 / 74) | 57 (61 / 70) | 52 (65 / 68) |
| Sensor III | 91 (23 / 96) | 82 (37 / 89) | 67 (51 / 78) | 56 (60 / 71) |
| Sensor V | 94 (18 / 97) | 94 (18 / 97) | 88 (28 / 93) | 74 (44 / 84) |
| Sensor V and Ghost Device | 100 (0 / 100) | 100 (0 / 100) | 100 (2 / 100) | 96 (14 / 97) |

At the original's figures all nine multiply each other; in the other columns only the best counts.

* **At the original's figures the parts are too strong.** Every cloak, ECM V and nearly ECM IV win for certain, and the Ghost Device does so even
  against a Sensor V.
* **At an eighth** the best cloak wins 74 to 92 in a hundred against ships without a sensor, and 56 to 65 against the Sensor V of its own time.
  ECM III to V lose to the sensor of their own time, as with the original's figures, but by less.
* **Parts that pile up would undo it**: at an eighth, the four cloaks multiplied win 98 to 100 in a hundred against no sensor and 92 to 100 against Sensor V.
* A plain sensor is worth nearly as much as a cloak to a fleet of short guns (Sensor V wins 86): it lets every shot in reach hit at its best, and no
  more, so there it stops at 88 whatever the strength.
* Missiles do not ask for the parts when nobody watches, and little when watched (23 to 28 wins with the Ghost Device; most such battles have no winner). Fighters are harder
  to hit from far off: watched, the Ghost Device brings a carrier fleet from 44 to 80.
* **Sensors for seeing only**, at the original's figures: with nobody watching a sensor then does nothing at all, and every cloak wins 98 to 100 in a hundred whatever
  sensor it meets. Sensors have to help to hit, or nothing answers a cloak.

### Battles of the long game

514 battles from the original's autosaves of one long game, four dice each (`battles_by_both_ways`):

| | Without the rule | Original figures | An eighth | Without, other dice |
|---|---|---|---|---|
| Ships lost in a hundred | 13.4 | 13.7 | 13.6 | 13.6 |
| Mean length, seconds | 26.4 | 26.4 | 26.5 | 25.6 |
| Another winner, of battles alike at the start | | 2 of 513 | 0 of 514 | 10 of 494 |

356 of them have a ship with such a part, but only 12 have an ECM or cloak, so they say little of cloaks. The 158 without any are the same in every figure.
Of the others 60 differ at the original's figures and 30 at an eighth.
