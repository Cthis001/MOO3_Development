# Handoff: computer empires' infrastructure late in a game (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/late-infrastructure.md). Network protocol 140; 141 is free.

* **The gap in infrastructure was three rules**, and it is gone: -0.09% to within chance on turns 200 to 250, and nearly every planet now has the original's figure exactly. The gap in taxes collected went with it.
* What bombs destroy (government areas, seats, a region's infrastructure buildings) counts once more in the original (`PastRules::fallen_areas_idle` has the old rule; [bug 231](../../original-bugs.md), kept).
* A planet with a government area works by the people it had before the battles (`factors_after_battles`).
* The port counted government areas once too often, to plan gifts (`areas_counted_again`).
* The four single turns this began with were not the cause: one was our measurement, two are chance, and one is a colony the original founds and the port does not.

## Left, as leads

* **The colony at `h3_3` turn 221** (empire 9, ten regions): none of 40 dice founds it.
* **Region ecosystem** -0.11% (z -6): not looked at. A region's destroyed ecology building may count once more too (`0x6bd500` against `refresh_ecosystem`).
* **An empire that falls apart** in the original on turn 358 (`g3_4_350`, empire 2) and not in the port.
* Task forces +0.8% (z 5.7), ship queues +0.4% (z 6.4), region queues +1.0% (z 5.4), people who move +0.9% (z 3.7), of the shares of planets' spending the fourth -0.7% and the sixth +0.6%.
* What [the thread on FLEETS by Size](../../handoffs/fleets-by-size/handoff.md), [the one on the bombed planet](../../handoffs/bombed-only-in-the-port/handoff.md), the threads before it and those they name list under "Left" stands, but for infrastructure and taxes.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Look at how many planets match exactly, not at the mean of the empires alone: a small gap spread over many planets is a rule, and a big one on a few turns is often chance.
* `MOO3_RE/infra140` has the tools: `one.sh` (single turns), `cmpall.py` (old against new), `cmpn.py` (planet by planet), `keep/zz_infra.rs` (what one planet has and builds, in both games).
* Late games in `MOO3_RE/research137/games` and `figures138/games`: always `MOO3_IDLE=1 MOO3_LOADED=1`.
