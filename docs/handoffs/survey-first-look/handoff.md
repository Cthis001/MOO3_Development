# Handoff: Pinell V's most people in SURVEY (row 7.14), 2026-12-31

## What this thread did

[Plan and evidence](../../plans/survey-second-look.md), its last part. No code and no rule changed; the protocol stays at 136 (138 was set aside for this and is free).

* **45 / 66767 in the port and 45 / 69979 in the original is no fault.** Both games show both figures: 69979 on the first look at the planet after loading QA's save, 66767 on every look after it. QA's two pictures are of different looks.
* Seen in both running games with the same clicks: SURVEY of Pinell V, FORCES, SURVEY again. The port was QA's own build, d8dbb9cf.
* It also settles what PR 602 left open: SURVEY of another empire's planet with an ecosystem, empty regions and two moons matches the original to the last digit.

## Left

* SURVEY of the Guardian's planets has still not been watched in the original.
* What [the thread on Energy](../energy-late-turns/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* To compare SURVEY of another empire's planet on an original save just loaded, load the save anew in each game and take the first look in both. Going to FORCES and back, picking another planet and back, or having the planet's line in view in the Planets list already makes the next look the later one.
* The original's window comes up minimised, or black with "DirectX surface unavailable", when several other copies start at the same moment. Stop your own copy and start it again.
* `MOO3_RE/dead138` has the scripts (`live/look2.py` for the port, `look.py`, `look2.py` and `look3.py` for the original), the pictures and a probe that prints both figures for every species.
