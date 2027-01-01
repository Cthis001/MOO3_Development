# Two planets whose ring is a step too far (rows 7.4, 7.14)

From one original save of turn 217 of the long KLACKON game, all 39 planets of the player have the same rings in
both games. A turn later Bleoberis II shows 6 steps in the port and 5 in the original, Que II 2 and 1, with any dice.
It was first taken for infrastructure.

## Plan of execution

1. Compare the exact figures in the original's saves of turn 218 with the port's after one turn.
2. Find the cause in the original's code, and check it on other empires, games and turns.
3. A test that fails without the fix, then the rule behind a `PastRules` field, network protocol 150
   (147 to 149 belong to open pull requests).
4. Measure the same turns again.
5. Tests, all kept older saves, parity floors, documents, plan row, handoff, pull request.

## What was found, 2026-12-31

**Infrastructure is right.** Every region of the player's other 38 planets has the original's figure (the 39th, Achird
IV, is bombed, and that is chance). The ring shows the planet's value (`+0x168`), a step for each 50 points:

| Planet | Original | Port |
|---|---|---|
| Bleoberis II | 297 | 306 |
| Que II | 97 | 100 |

17 of the 38 were 3 to 11 points too high. Only these two crossed a step.

**The cause.** A planet's value has up to 350 points for economy areas that hold every building their owner knows
(`0x6a6cf0`). An area's own cost (`0x66a6f0`, slot 40 of every kind of area) is asked of its buildings' `Cost`
entries, and added up with `0x418260`, which takes `+` and `-` entries only. All 135 `Cost` entries in the game's
sheets are `=`, which `0x4181f0` adds. So an area always costs 0 and no planet ever gets a point
([original bug 233](../original-bugs.md), kept). The port added the `=` entries.

**Measured again.** One turn from six of the original's saves, every planet with an owner, against the next save:

| From turn | Planets | Exact before | Exact now |
|---|---|---|---|
| 60 | 97 | 65 | 92 |
| 90 | 156 | 95 | 144 |
| 198 | 452 | 212 | 431 |
| 217 | 458 | 203 | 436 |
| 242 | 148 | 44 | 143 |
| 249 | 146 | 45 | 141 |

Of the 756 planets that got such points in the port none had the original's value. The 70 still off are spread over all
owners and saves, 30 of them by 3 points or less.

Computers read the value too: for garrisons, where a capital moves, which planet to assault and what a war cost. So this is a
turn rule. Older saves keep the old one (`PastRules::full_areas_add_worth`).

**Older saves and parity.** All 247 older saves still load, and `driver.sh parity` is at or above every floor.
