# Handoff: late empire figures and trade through wormholes (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/late-empire-figures.md). `PROTOCOL` is 138.

* **Of all the empires' figures but research, what planets earn by trade was furthest off on turns 200 to 250, and that was a rule.** Computers were 0.33% short, the New Orions 1.17%, single empires up to 9.5%.
* **The original's spaceports trade through wormholes too**, besides lanes and off-road links. Corrected; a tenth of the gap is left (-0.03% and -0.10%). On turns 250 to 385, not used to find it, the median empire goes from -0.09% to -0.05%.
* Older saves keep the old rule (`wormholes_untraded` in `PastRules`). The 247 older saves all load to their last turn.
* **A fifth parity set**, turns 241 to 251 (`MOO3_RE/floors_late`), which fails with the old rule. All floors now watch trade as well.
* Row 230 in [original-bugs](../../original-bugs.md): resumed network games that swap empires.

## Left, as leads

* **The New Orions' treasury** is 2.3% short on turns 200 to 250 (z -5.1) and 10.9% on turns 250 to 385 (z -7.9). The largest one left; not traced.
* **A planet bombed only in the port**: game `h3_5`, star 24, orbit 2, bombed on 31 of 51 turns and never in the original. It alone puts empire 3 2% short of people and 6% of farms.
* **Infrastructure** -0.10% (z -11): on some single turns it rises by about 10 in the original and with none of the port's dice (`h3_6` turn 219 empire 2, `q4` 200 empire 2, `p5_3` 207 empire 9, `h3_3` 221 empire 9).
* `p5_3` empire 9: 1.4% fewer people and 4.6% fewer government areas after a turn. Its empire 1 has 2% more people.
* Taxes collected -0.065% (z -4.8), task forces +0.7%, ship queues +0.4%.
* What [the thread on network messages](../../handoffs/plain-network-messages/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A mean gap of 0.3% can be a whole rule missing at a few stars. Look at the worst empires, then at their planets, before calling it chance.
* Leave the player out: auto-run was switched on by hand in these games, and the player's figures are off for it.
* From turn 250 on wars throw the sums about. Use the median empire.
* `MOO3_RE/floors_late` must stay as it is, like the other four parity folders.
* `MOO3_RE/figures138` has the scripts (`one.sh`, `gap.py`, `odd.py`, `oddp.py`, `star.py`), the tables and 17 stretches of the original between turns 250 and 386 with a save every turn (`games/`). `crates/moo3-sim/tests/empire_compare.rs` is the tool.
* About half the copies of the original started together stay blank; play the missing ones again.
