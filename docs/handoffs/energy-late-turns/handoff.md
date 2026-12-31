# Handoff: Energy from turn 200 to 250 (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/energy-late-turns.md). No rule and no code changed; the protocol stays at 136.

* **Energy a third of a level behind from turn 200 to 250 is chance.** Its part of the points gained there is the same as in the original, and from turn 250 to 400 its level is too.
* The research points are shared out as in the original: Energy's share is off by 0.02 points of 100 over 23,668 single turns (z -1.1), and by 0.008 (z -0.4) over the turns not looked at first.
* Nothing of the Antaran field is in the original's saves, so none of it is left after loading one.

## Left

* From turn 200 on the port's empires gain 6.8% fewer points in all fields together over 25 turns (z -2.3, but only 4 games, and empires that collapse weigh heavily). Not looked into; it may be chance.
* Single turns were compared up to turn 101 only: the original's later games have a save every 25 or 50 turns.
* What [the thread on star 17](../star-17-product/handoff.md), the threads before it and those they name list under "Left" stands, but for the lead on Energy.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* More dice in the port do not make more games of the original: 16 dice left the gap as it was, since the original has one run of each. Look for other games or other turns instead.
* With seven fields and several stretches of turns, one figure at z 2.7 is no surprise. Test it on turns not used to find it.
* `MOO3_RE/planets135/games` has 28 games with a save on each of turns 1 to 102; the best data for a rule of a single turn. All of them take about 9 minutes with two dice.
* `MOO3_RE/energy137` has the scripts (`every.sh` and `every.py` for single turns, `steps.sh` and `steps.py` for stretches) and the tables.
