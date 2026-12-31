# Handoff: one star that made less on turn 120 (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/star-17-product.md). No rule and no code changed; the protocol stays at 136.

* **It was chance: a spy.** On turn 120 of `h2_1` empire 2's spy wrecks empire 5's Security building in the government area of its capital, beside both seats of government. That
  takes the area down a level, so every planet at star 17 has 10% less infrastructure that turn and makes 10 to 26% less.
* The port does the same with other dice: the same building goes in 29 of 600, and the empire then makes 52,227 to 53,194 against the original's 52,428.
* Buildings are lost as often in both: 1,192 in 1,600 turns of the original's Easy games, 1,148.5 a run in the port (z 1.0), the Security building 70 against 77.5.

## Left

* Hydroponic farms of computer empires are lost 196 times against 159 (z 2.2), the largest difference among some 40 kinds of building, so it may well be chance. Not looked into.
* What [the thread on technology](../late-technology/handoff.md), the threads before it and those they name list under "Left" stands, but for this lead.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Twelve dice do not rule out chance: something that happens in 1 of 20 is missed by twelve dice more often than not. Take some hundreds for one turn (600 take 45 seconds).
* When every planet at one star is off by a like share and the rest of the empire is not, compare the capital's or seat's government area and its buildings (`area_buildings`, not the region's `buildings`).
* `MOO3_RE/star17` has the probe (`zz_product.rs`: `star`, `without`, `many`, `spies`, `losses`), `flat.py`, which lists every field that differs at a star, and the tables.
