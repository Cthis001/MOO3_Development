# Handoff: what a big fleet's bombardment leaves (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/big-fleet-bombardment.md). Network protocol 141; 142 is free.

* **A rule, not chance: only the task forces that were in the battle bombard, ten a side at most.** The port bombed with every fleet at the star. Star 52's first planet now keeps 3.5 to 4.4 of its 47.4 million (4.1 to 4.9 in the original, 0.01 before).
* Of 104 other strikes by more than ten task forces 20 leave fewer than 0.1 million now, 19 in the original, 67 before; many are the original's to the hundredth. Strikes by ten or fewer are as they were.
* The same ten land troops, and the bombardment page counts only them. Older saves keep the old rule (`PastRules::idle_fleets_bombard`).

## Left, as leads

* QA could look at the bombardment page with more than ten task forces at a planet a person won: Allied Strength counts those in the battle only. Read in the code, not compared with a picture.
* `p6_1_101_d1` turn 205, star 26: 14.6 of 59.7 million left against 36.4; one die, fewer ships there after it in the original. Not looked at.
* What [the thread on trade income](../late-trade-income/handoff.md), the threads before it and those they name list under "Left" stands, but for the big strike.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* When fleets are counted at a star, ask whether the original goes by the star's list or by the battle's.
* `MOO3_RE/strike141`: `zz_strike.rs` with `run.sh` plays one turn from every save of a game by both rules and lists each planet bombed; `cmp.py` sets them against the original.
