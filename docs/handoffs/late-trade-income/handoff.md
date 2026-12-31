# Handoff: trade income and research after turn 200 (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/late-trade-income.md). No rule changed; `PROTOCOL` 141 was not used and is free.

* **The player's trade income rising faster in the port was chance.** It climbs in both games while the three trade partners stay and falls when one of them declares war, which is dice. 60 port games and 12 of the original from the same save spread alike.
* **No more treaties or partners in the port, and research is not higher.** It follows the planets the player loses, not the trade income.
* **Wormhole trade (138) and the late research rules (137) are not behind it**: without either or both the spread is the same.
* Over 14 other late games agreements end as often in both (0.80% and 0.77% of turns).

## Left, as leads

* **One strike from a big fleet kills too many people in the port. Next to take up.** From kl200, 8 games each, stars 50 and 52: the first strike on a planet of 42 to 49 million leaves 4 to 13 in the original and mostly 0.01 in the port. The original needs two or three turns to empty a planet, the port mostly one. It is not the size of the fleet: star 52's first planet, struck on turn 201 by the same 26 task forces of empire 8, goes from 47.42 to 4.46 in the original and to 0.01 in the port (die 10; `MOO3_RE/trade141/strike.py` lists them all). Measured before `PROTOCOL` 140 (infrastructure) was in, so measure once more first. Not traced; it may also make the player's research a little lower in the port (z -1.4 on turn 214).
* What [the thread on who hosts](../../handoffs/new-host-noticed/handoff.md), [the one on infrastructure](../../handoffs/late-infrastructure/handoff.md), the threads before them and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **A probe that plays on a save of the original must call `state.fleets.relist()` after loading**, as the client does (bug 104). Without it big fleets stay at home that leave at once in the original.
* Two QA runs of the original from one save start with the same dice: here they were the same up to turn 202. They do not count as two.
* A save holds no order of the turn being played, so no agreement ends on the first turn after a load, in either game. Count from the second turn on.
* `MOO3_RE/trade141` has 11 games of the original from kl200 (turns 200 to 215, `games/`), `zz_trade.rs` (agreements, orders sent, owners, task forces turn by turn) and the scripts (`cmp.py`, `sum.py`, `ends4.py`, `ownb.py`).
