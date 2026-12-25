# Plan: a lost defence with 0 percent casualties (row 9.48)

QA, 2026-12-25 (build af87294, PSILON game, turns 100 to 121): the SitRep says
"suffered a terrible defeat defending the planet. Allied Casualties: 0
percent" for Hydrae II when a colony ship is turned back there. Is that the
original's? And does the original say anything of a ground battle?

## Steps

1. Read how the original makes the line: the result (`0x46e320`), what is left
   of each side (`0x526140`), the line and its figure (`0x468970`).
2. Play QA's save of turn 115 again and list each battle at Hydrae.
3. List every place that posts a SitRep line (`0x587b30`) and every
   `ReportType` row, for one about a ground battle.
4. Fix what differs, with tests; write up; merge on green Windows and Linux.

## Outcome

* **The line QA saw is the original's.** Four enemy ships sit at Hydrae II,
  which has no defence base. With nothing of the player's there the battle is
  won at once: `OurPlanetDefenseless`. On turns 101, 103 and 105 the player's
  colony ship was there, which is enough for a fight. It got away, nothing was
  left on the player's side, and the enemy won: `SBDefendLost`, with 0 of its
  ships lost. Ceding is not the cause: it only leaves the colony ship to the
  computer, which has it retreat (bug 179).
* **Ground battles:** no line in the original, and no `ReportType` row for one.
  What it posts around them is a technology captured (`GCTechCaptured`) and
  ground forces formed or broken up. The port is right to write none.
* **Two differences found and fixed.** An empire with nothing of its own in the
  fight was not told of it: its planets are at the star, and its ally's ships
  met the enemy away from them. In QA's game played on, that is turn 149. And
  the percentage is cut to 1/65536 before it is rounded, so exactly half a
  percent can come out as 0.

Reports are not in the state hash, so saves and `PROTOCOL` stay as they are.
