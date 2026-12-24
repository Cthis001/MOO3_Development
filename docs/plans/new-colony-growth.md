# Plan: a new colony's growth, its landing report and a late mark (QA 134, 135)

QA copy B on 40ec0b2, KLACKON turn 200: a colony ship and an outpost ship sent
to Drakka I and II, SET MIGRATION on Tarsin II, played to turn 205 twice in
each game.

| | Original | Port |
|---|---|---|
| Drakka I's people, turns 202 to 205 | 1067, 1089, 1111, 1134 | 1068, 1201, 1445, 1739 |
| "A colony ship has landed at Drakka I", turn 202 | once | three times |
| Tarsin II's migration mark gone on | turn 201 | turn 202 |

1. **Measure.** From the original's saves (project files `unrest_t200_t205.zip`,
   the save sets on the PC), one turn played from each: for every planet under
   three units of people, split the port's change into growth, spill and
   arrivals, and set it against the next save. Does the port bring people to
   small colonies more often than the original, and to whose?
2. **Growth.** Trace the part that differs in the program (`0x6b7000` to
   `0x6b85b0` for arrivals, planet slot 358 for growth), a failing test, the
   fix, and the measurement again.
3. **Report.** Count the ships used up in each game. The people on turn 202
   match, so three ships may land in both: then read who posts
   `ColonyShipLanded` (`0x4627c0`, `0x49aef0`), and whether the SitRep joins
   equal lines.
4. **Mark.** The order's place in the turn against the ownership check
   (`0x69c8b0`), and the average fill of Tarsin II, on turn 200.
5. Original-save tests on the PC, write-up, handoff, PR, merge on green
   Windows and Linux.
