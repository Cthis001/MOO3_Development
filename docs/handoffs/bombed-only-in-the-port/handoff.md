# Handoff: a planet bombed only in the port (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/bombed-only-in-the-port.md). No turn rule changed; `PROTOCOL` stays 139; 140 is free.

* **The bombing was a fault of our measurement, not a rule.** The bomber at star 24 is the player's own empire. In the late games we compare with, auto-run was switched on by hand after loading a save. The original drops that within the turn: from the next one a person has the empire and gives no fleet orders. Our tool let the port's computer play it.
* Played as the original did, nobody bombs the planet, and empire 3 goes from 2.0% short of people to 0.06% over.
* `MOO3_IDLE=1` does that in `empire_compare`, `research_compare` and `technology_compare`.
* **Three more leads were the same fault**: `p5_3` empire 9 (people -1.4%, now -0.03%), its empire 1 (+2.0%, now -0.2%), and the player's budget and research after auto-run was switched on by hand (treasury -15.6%, now -0.07%).

## Left, as leads

* **Infrastructure** -0.09% (z -10): on some single turns it rises by about 10 in the original and with none of the port's dice (`h3_6` turn 219 empire 2, `q4` 200 empire 2, `p5_3` 207 empire 9, `h3_3` 221 empire 9).
* Task forces +0.8% (z 5.7), ship queues +0.4% (z 6.4), of the shares of planets' spending the fourth -0.7% and the sixth +0.6%.
* Taxes collected -0.03% (z -2.6), half of what it was: may be chance.
* What [the thread on Tania's carriers](../../handoffs/carriers-launch-at-once/handoff.md), [the thread on research shares](../../handoffs/turn-1-research-shares/handoff.md), [the thread on late empire figures](../../handoffs/late-empire-figures/handoff.md), the threads before it and those they name list under "Left" stands, but for the New Orions' treasury and the leads above.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Late games in `MOO3_RE/research137/games` and `figures138/games`: always `MOO3_IDLE=1 MOO3_LOADED=1`. The unbroken ones (`MOO3_RE/whole92/games`) were on auto-run throughout and need neither.
* Look at who gives the orders before tracing a rule: the first run here showed no bombing at all, only because it loaded the save as a person's.
* `empire_compare` on nine threads beside another thread's work ran out of memory once and lost a turn; use fewer.
* `MOO3_RE/star140` has `zz_star.rs` (a star, an empire's task forces, raids by the player), `trace.py` with `play.py` (every order of a save played on in the original) and the tables.
