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

## Outcome (2026-12-24)

* **Growth (135): luck, no rule changed.** The extra people are migrants. In 20
  of 32 games of the port with other dice nobody comes and the colony grows as
  the original's; small planets take people about as often in both games
  (151 and 144 of 246 planet turns). Figures and the reason:
  `docs/reverse-engineering/migration.md`, "A new colony's first turns are
  luck". QA's own run is a rare one (one of the 32 has arrivals on all three
  turns), so luck is the reading that fits, not a proof.
* **Report (134): fixed.** Three ships land in both games, a third of a unit of
  people each. The original does not list a report again when one of the same
  name reads the same (`0x5879a0`); the port does so now, for a turn's reports
  and a loaded save's.
* **Mark (134b): luck.** Tarsin II stands at 0.7492 of its room, just under the
  line of 0.75; the arrivals of the turn decide.
