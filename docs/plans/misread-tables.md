# Plan: every number of its tables the original reads as something else (row 7.4)

The thread before found that the original takes -1.5 in a spies' table for -15 ([spy-fates.md](spy-fates.md)). Its reader of whole numbers (`0x6e70c0`) takes
every digit in a cell and passes over anything else. Other tables go through the same reader.

## Steps

1. **Record what the running original reads.** A copy of it writes down every number it reads from text, with the code that asked, and every cell it looks up,
   there or not. That finds the misread cells whatever file they are in, and the cells it looks for in the wrong place.
2. **Check that nothing was missed:** the places in the program that call the readers, less those that ran, are looked at by hand; and the port's own
   readers print each cell where the two ways of reading differ.
3. **Set each beside the port**, and beside the original's memory and saves.
4. **Correct those a rule uses**, behind protocol 132 with the older reading kept in `PastRules`. List all in `original-bugs.md`.
5. Before and after with `driver.sh parity`, and a test of each rule on the original's own turns. Then `planet_screen` tests, old saves, the lines in
   `past-battles.txt` and `past-ruins.txt`, plan row, handoff, one pull request.

## Outcome

The recording ran over a new game and seven turns, with every number read from text and every cell looked up. The port's own
readers, asked for each cell where the two ways of reading differ, name the same tables.

| Table | Cells | The file says | The original uses | The port had | Used by |
|---|---|---|---|---|---|
| `GovBaseRel` (`BaseRelations.txt`) | 5, Despot's | -2, -5, -4, -3, -3 | +2, +5, +4, +3, +3 | 0 | how governments like each other |
| `PopGrowth` (`Population.txt`) | 14 | 1.17 to 3.32 | 117 to 332 | 1 to 3 | where a region's growth settles |
| `DeploymentCenterPriority` (`MilitaryAI.txt`) | 3, looked for in the wrong place | 5, 2.0, 40 | 10, 2.0, 10 | 5, 2.0, 40 | computer empires' mobilization centers |
| `MiscMissionRollMods` (`SpyMissionDieMods.txt`) | 4 | -1.5, 0.5 | -15, 5 | as the original | spies in prison (PR 840) |
| `LeaderStats` (`LeaderBonus.txt`) | 1 | (-2:2) | 22 | not loaded | nothing |

`PopulationPerEmancipatedFlu`, 0.1, is not among them: the game asks for the table by a name spelled differently, never finds it and uses 0, as
the port does. The other cells it looks for and does not find are blank or past the end of a table, where the port has the same.

**Against the original's own games:**

* Governments: all 16 relations found between a despot and a later corporate empire are stored as +2 (0 before). All 11,895 relations looked at, in 632 saves, are as the new table has them.
* Settling: 22 idle games, every sixth turn, the regions settled by exactly the growth that left another region of the planet. Where a planet had regions of both kinds, those the
  misreading favours were settled 67 of 70 times; the new table expects 68.5, the old one 40.6. Over all cases the log likelihood is -148 now, -183 before and -186 with
  every region as likely.
* Mobilization centers: the four figures in the running game's memory (`0x95c36c`), not counted in saves.

**Parity** ([floors](../parity/floors.md)): no figure below its floor, and none moved by more than chance; over all 119, 98,077 match (98,086 before). The corrections
change which region or relation, not totals.
