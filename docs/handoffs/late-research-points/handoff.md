# Handoff: research points from turn 200 on (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/late-research-points.md). `PROTOCOL` is 137.

* **Empires gained about 3% fewer research points a turn late in the game, and that was a rule, not chance.** Two causes, both corrected; five late games not used to find them go from -3.2% (z -8.6) to +0.05% (z +0.5).
* **Terraforming** is wanted for the people with the most on a planet, not for the owner's race, so planets of other races keep more money for research.
* **The empire's research capacity** also counts the regions its star systems list besides its planets, which makes the budget's additional research cheaper.
* Older saves keep both old rules (`terraforms_for_owner`, `listed_regions_idle` in `PastRules`).
* Over 25 turns, the measure the lead came from, the gap from turn 200 to 400 goes from -6.8% (z -2.3) to +0.4% (z +0.2).

## Left

* The player's empire buys up to 6% less additional research in late games where auto-run was switched on after loading a save. In games on auto-run throughout it is not behind, so it looks like the switch; not traced in the original's code.
* What [the thread on Pinell V](../survey-first-look/handoff.md), the threads before it and those they name list under "Left" stands, but for the lead on research points.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Compare the computers and the player apart: my late games have auto-run switched on by hand, and the player's budget is off for it.
* Means of per cent are thrown about by empires with few points. Weigh by points, or look at the median too.
* The list of regions in a save (`references`) is star, orbit, moon and region, a byte each from the top.
* `MOO3_RE/research137` has 14 late stretches of the original with a save every turn (`games/`, from turn 101 to 200 up to turn 176 or 251), the scripts (`one.sh`, `src.py`, `noplayer.py`) and the tables. `crates/moo3-sim/tests/research_compare.rs` is the tool.
