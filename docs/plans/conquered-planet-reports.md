# Plan: what the port shows of a planet taken by invasion (rows 8.2, 9.48)

QA, 2026-12-25 (build af87294, SAKKRA game): Atria I is taken by landing on
turn 87. (1) MILITARY INFO says "Total Army Strength: 7", the Combat Scheduler
said 67 for the same corps of 7 units. (2) No SitRep line on turns 87 to 92
says that the planet was gained. Are both the original's?

## Steps

1. Read where each of the two numbers comes from: MILITARY INFO (`0x57c750`,
   planet slot 232), the scheduler's row (`0x487020`, filled by `0x59c270` and
   `0x59c6c0`).
2. Follow a conquest through the ownership check (`0x69c8b0`) and everything it
   calls, and list every place that posts a line (`0x587b30`), for one that a
   winner or a loser hears.
3. Play QA's turn 87 again and list what the port tells either side.
4. Fix what differs, with a failing test first. If a rule of the turn changes:
   the old one in `PastRules`, the next `PROTOCOL` and its kept save.
5. Write up; merge on green Windows and Linux.

## Outcome (2026-12-25)

Read in the program. No picture of the original after a conquest was at hand, and
none of the 181 of its saves read here holds a planet taken that way, so neither
could confirm it.

* **7 and 67 are both the original's.** "Total Army Strength" (`0x57c750`) shows
  planet slot 232 (`0x6a1770`): the number of units in its owner's forces there.
  The scheduler's "Army Strength" (`0x59c270`) is `0x595460`: the units' own
  strength (stat 13) added up, on plain surface. The first label misnames its
  number (original-bugs.md, 181); nothing changed in the port.
* **The original has no line for a planet gained or lost by conquest.** The
  branch of `0x69c8b0` that hands it over posts nothing, for the winner or the
  loser. What can come with it: forces that break up (`GroundForceDisband`),
  a technology captured, and, when it was the loser's last planet and capital,
  `EmpireKilled` and `EmpireDied`. "Lost control" (`LostPlanetPopDown`) is for
  want of people only. The space battle before it has its own lines.
* **One difference found and fixed.** The original hands the planet over at the
  end of the turn, after unrest is rolled and told. Until then its regions are
  Subjugated, which has no line; then all go to Unrest2. The port handed it over
  in the battle, so the same turn rolled unrest for the winner and told it: in
  QA's game "Unrest2" for Atria I on turn 87, its nine regions at 0, 1 and 2.
  Now nobody is told that turn, and all are at Unrest2
  (QA's turn 87 played again by the new rule; its save still opens as saved).
* **With it:** a planet taken with nobody left on it stays the winner's for that
  turn, who hears next turn that it is lost. The port dropped it at once,
  without a word.

`PastRules::fallen_settle_at_once`, network protocol 43.
