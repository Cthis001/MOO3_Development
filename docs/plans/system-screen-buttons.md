# Plan: the star system screen's buttons and clicks (row 9.26), 2026-12-24

Goal: the FORCES tab's buttons, the clicks and the star's box work as the
original's. From QA copy B, build 40ec0b2, KLACKON turn 200 (report
`VERIFICATION_B-20261224T144315.md`, points 127 to 132). One thread, one PR.

Not here: which planet a system opens on and the colours of unowned planets'
names (the small screen gaps thread), Voross V's build queue (its own thread).

| # | Gap | Original | Port |
|---|---|---|---|
| 1 | CREATE GROUND TRANSPORT, GO TO TASK FORCE CREATION | grey at Tarsin and Solocka, lit at Drakka, Tania, Jobe | lit at all five |
| 2 | One click on the planet already picked | stays in the system | opens the planet screen |
| 3 | No planet picked: SEND COLONY, SEND OUTPOST, SET MIGRATION | all grey at Drakka and Tarsin; at Hapi and Alahain-B the first two lit, SET MIGRATION grey | all lit |
| 4 | The star's figures | `M8 V (Red Dwarf)`, `2300 deg K`, `9.8 Solar Radii`, `0.1 Solar Masses`, `14100 Million Years` | `MV`, `2300 K`, `9.83`, `0.14`, `14100` |
| 5 | The star's name in its box | centred in the black bar | too high, cut off |
| 6 | The star's box on FORCES | shown, with RENAME in own systems | missing |
| 7 | Double click on Orion | the star's popup, no system screen | enters the system |
| 8 | The question after SEND OUTPOST | under the right-hand panel | over it |

## Steps

1. Trace each row in `moo3.exe` before changing it: `0x58b6e0` (1),
   `0x48fb00` and `0x491bc0` (2), `0x589100`, `0x58a7f0`, `0x58b060` and
   `0x490ed0` (3), the star's box and its filler (4 to 6), `0x4897b0` (7), the
   order of the prompt and the panels (8). The code decides; QA's pictures
   confirm.
2. A failing test for each rule, then the fix.
3. Screenshots on the turn-200 save beside QA's pictures.
4. `driver.sh check`; `ui-layouts.md`, plan row 9.26, handoff. One PR; merge
   when Windows and Linux are green.
