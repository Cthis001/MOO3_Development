# Plan: the speed of ships AUTO-BUILD moves up a size (part of row 8.7)

QA on the Trilarian turn 41 save: AUTO-BUILD's colony and outpost star ships differ from the
original's in size, capacity used and System Speed.

## Found

* Going up to the smallest hull that fits is cthis's choice (bug 185 in
  [original-bugs.md](../original-bugs.md)) and stays.
* For the same hull and parts the port's rules give every figure QA read in the original:

| Design | Used / capacity shown | Speed | Cost |
|---|---|---|---|
| Colony, Starship, Frigate | 217 / 139 | 1080 | 751 |
| Colony, Starship, Light Cruiser | 287 / 284 | 1080 | 927 |
| Outpost, Starship, Frigate | 142 / 139 | 1080 | |
| Long range, System Ship, Frigate | 183 / 185 | | |
| Long range, System Ship, Light Cruiser | 373 / 378 | | |

* System Ships differed only because the size box still said Light Cruiser from the colony
  ship before.
* The gap in speed (180 for 1080) and space is one thing: a design moved up came from the
  computers' `0x506130`, whose engine runs at a tenth of its best speed. The original's
  AUTO-BUILD asks for 60 percent (`MissionShipRules`).

## Steps

1. A design moved up keeps its hull and parts, and its engine runs as fast as the room left
   allows, up to the mission's own speed (`designer::person_design`). An engine costs the
   same at any speed. The speed counts in space battles only, not between stars.
2. Tests: a made-up catalog (runs in CI), and every size and class of a real new game.
3. The computers' designs (`auto_design`, `smallest_design`) are not touched: no turn rule,
   no protocol number.
