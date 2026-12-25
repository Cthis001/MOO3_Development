# Plan of execution: what each DEA makes, and Voross V's production points (row 7.14)

Goal: PLANETARY INFRASTRUCTURE shows beside each DEA what the original shows,
and Voross V's PRODUCTION POINTS and EXPENSES match. Evidence: QA on build
e1541d1, KLACKON turn 200, untouched.

| Voross III, region | Original | Port |
|---|---|---|
| 1 | food +78, +117; port +426 | +37, +46; +335 |
| 2 | minerals +89, +107; +399 | +25, +30; +335 |
| 3 | tubes +27, +27; +365 | +14, +14; +335 |
| 4 | industry +81 -26; government +7% -13; +361 | -13 +40; +7% -7; +335 |
| 5 | minerals +89, +89; +328 | +25, +25; +335 |
| 6 | industry +81 -26; government +29% -13; +298 | not read |

Voross V: production points 941 against 240, expenses 4099 AU against 2281.

1. **Trace** the panel (`0x5815e0`, `0x583430`) and what writes the figures.
2. **DEA lines**: the areas keep what they made (`Region::kept`), read from
   the original's saves and written by the turn; the panel shows that.
3. **Voross V**: find which step gives 240, and whether the turn builds by it.
4. **T201**: does production 1238 against 1322 have the same cause?
5. Tests on the real save, `ui-layouts.md`, row 7.14, handoff, one PR.

## Result (2026-12-25)

**DEA lines.** The original works out nothing for the panel: it shows figures
each area keeps and saves (`ui-layouts.md`, "What stands beside an area"). The
port worked them out again without the planet's infrastructure (1.84 on
Voross III), so they came out at about half. Areas now keep their figures, and
every line in the table matches on the real save. After one turn
the government lines read +10% and +31%, -15, as the original's.

A turn played once against an untouched original turn 201 save, all empires,
areas equal when rounded: farms 255 of 327, mines 1,572 of 1,781, industry
1,406 of 1,597, research 658 of 700, spaceports 1,387 of 1,663. The others lie
on planets where labourers, buildings, new areas or unrest differ too, which
goes by dice; they were sorted by that rule, not traced one by one.

**One turn rule changed.** The governor judged the farm or mine it may scrap by
the same low estimate; it reads the kept figure now, as the original
(`PastRules::scraps_by_estimate`, protocol 38).

**Voross V is chance, not a fault.** Its three queues are empty in the save and
each game's computer fills them by dice as the turn opens
([voross-build-queue.md](voross-build-queue.md)). The original drew a warship
(4,139 points), a Magazine and a Marine, the port a Magazine and two Marines
(240). A queue takes no more money than it still needs. With the original's
queue the port gives 941 points, 4,099 AU and a bank of 65,962. Of 300 seeds,
139 drew a warship there, and each gave 941. This planet alone makes the top
bar's 18.8k against 19.6k.

**T201** (production 1322 against 1238, minerals 393 against 375). The minerals
are where a forced labourer went, by dice: rolls that put one in region 5's
mine give the original's 392.54, others 374.70. Production moves the same way
with one in region 6's factory (industry 567.73 against 527.42), but depends on
the queue as well and was not reproduced to the point.

**Left**: military and recreation figures were compared by reading the code and
over the turn 201 save, not seen in a picture. The original matches a port to
its entry by species alone, the port by empire and species, which could only
differ on a planet whose ports belong to two empires.
