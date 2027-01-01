# Plan: sensors, ECM and cloaks count in 1.3 (row 10.8)

cthis's choice (2026-12-31), not parity. In the original a part's first modifier never counts in a space battle (`0x520260`,
[original-bugs.md](../original-bugs.md)), and sensors, ECM and cloaks have theirs first. In a game of 1.3 they count. A game of the
original's keeps its dice and hashes. Network protocol 172, `PastRules::range_parts_idle`, asked by `GameState::range_parts_count`.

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
  best ship when it looks and hides, so this is the same idea. Computers fit one of each in nearly all designs (702 of 712 looked at had one such part).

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
3. Missiles, fighters and planets have 1 for both, moons too (`0x5238c0`, `0x520e80`): they have no parts. Space bases are ships and have theirs.

## Left as they are

* Whether a gun is ready, in reach or may fire at all goes by the true distance, as in the original (case 3). A gun can so fire and have no chance.
* The computer's estimates, where its ships stop and when they retreat know nothing of these parts (the original's do not either). Its designs do
  take sensors and ECM, as before.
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
3. Protocol 172, one `PastRules` entry, `rules-172*.moo3save`, the lines of `past-battles.txt` and `past-ruins.txt`.
4. Measure: the original's saves, watched battles, then part by part in even battles. Name what is too strong; cthis decides what to tone down.

## Figures

To come.
