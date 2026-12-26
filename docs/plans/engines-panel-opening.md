# Plan: what Ship Design's item panels open on (part of row 8.7)

QA, KLACKON turn 200 save, SHIPYARDS, SHIP DESIGN, then only ENGINES pressed:

| | Original | Port before |
|---|---|---|
| Technology | Thrusters | Hydrogen Fuel Cells |
| Select Speed, Maximum Speed | 1500 | 2100 |
| Statistics | empty | Cost 30 AU, Space Used 0.23 |

## Found

The write-up had the panel open on the design's own engine (`+0x118`). It reads
`+0x4b4`, the engine **last put in**, which is none until CONFIRM or AUTO-BUILD puts
one in. STATISTICS shows the engine the designer has made, and it makes none before
a speed has been set. Traced in `ui-layouts.md`, "Ship Design: the item panels (8.7)".

| Panel | Opens on | Port before |
|---|---|---|
| WEAPONS, three tabs | the first of each | the same |
| ENGINES | engine or warp drive last put in, else the first | the design's own |
| DEFENSE, armor | the design's own | the same |
| DEFENSE, shields | shield last put in, else the first | the design's own |
| SPECIALS | the first | the same |

## Steps

1. `LastParts` in `design_panels`: the parts last put in, kept while SHIPYARDS is
   open, and the last engine's speed, forgotten with the design.
2. CONFIRM and AUTO-BUILD write it; ENGINES and SELECT SHIELDS open on it.
3. STATISTICS follows the engine made (bugs 186 and 187, kept).
4. Tests, and pictures of the panels on the KLACKON save.

No turn rule, order or save changes, so the protocol number stays.
