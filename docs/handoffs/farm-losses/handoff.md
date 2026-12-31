# Handoff: hydroponic farms lost by computer empires (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/farm-losses.md). No rule and no code changed; the protocol stays at 137 (138 was not used).

* **Computer empires lose as many hydroponic farms as in the original.** On 28 games not looked at before: 393 in the original, 380 in the port (z -0.6).
* Most farms go when a planet is bombed. On planets bombed in both games the port destroys as many farms (-0.01 a planet, give or take 0.07) and as many buildings in all (-0.08, give or take 0.08).
* The gap in the older games (226 against 198 with four dice, z -2.1 by planet, -1.6 by game) comes from which planets happened to be bombed, not from how many farms a bombed planet loses.

## Left

* What [the thread on late research points](../late-research-points/handoff.md), the threads before it and those they name list under "Left" stands, but for the lead on farms.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A hint among some 40 kinds of building needs turns not used to find it. More dice on the same turns kept this one; other games did not show it.
* Do not pick turns because the original bombed there and then compare the totals: the port then looks 20% short. Compare only planets bombed in both.
* Farms are the region's `buildings`, not `area_buildings`.
* `MOO3_RE/farms138` has the probe (`zz_farms.rs`, `run.sh`), which plays on from the save already loaded and so needs one load a turn, the counts (`cmp.py`, `how.py`) and the tables. 28 games from turn 25 take 15 minutes on a busy PC.
