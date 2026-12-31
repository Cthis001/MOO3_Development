# Handoff: the New Orions' treasury late in a game (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/orions-late-treasury.md). No turn rule changed; `PROTOCOL` stays 138, so 139 and 140 are both free again.

* **The New Orions' missing money is a bug of the original that we correct on purpose** (205 in [original-bugs](../../original-bugs.md)), not a rule we lack. Once a save is loaded, the original no longer knows which warships the New Orions began with, scraps them past 200 in reserve and keeps the money. The late games we compare with were all loaded.
* Games of the original that were never loaded keep those ships (173 on turn 264); in loaded ones all that can be scrapped are gone by turn 251.
* With the bug copied for a test the gap goes from -2.33% to -0.16% (z -0.5) on turns 200 to 250, and from -10.94% to -0.05% (z -0.1) on turns 250 to 385.
* `empire_compare.rs` has `MOO3_LOADED=1` for such games.
* The multiplayer document was already right about a defeated host (PR 847); nothing to correct.

## Left, as leads

* **A planet bombed only in the port**: game `h3_5`, star 24, orbit 2, bombed on 31 of 51 turns and never in the original. It alone puts empire 3 2% short of people and 6% of farms.
* **Infrastructure** -0.10% (z -11): on some single turns it rises by about 10 in the original and with none of the port's dice (`h3_6` turn 219 empire 2, `q4` 200 empire 2, `p5_3` 207 empire 9, `h3_3` 221 empire 9).
* `p5_3` empire 9: 1.4% fewer people and 4.6% fewer government areas after a turn. Its empire 1 has 2% more people.
* Taxes collected -0.065% (z -4.8), task forces +0.7%, ship queues +0.4%.
* What [the thread on research shares](../../handoffs/turn-1-research-shares/handoff.md), [the thread on late empire figures](../../handoffs/late-empire-figures/handoff.md), the threads before it and those they name list under "Left" stands, but for the New Orions' treasury.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Every late game in `MOO3_RE/research137/games` and `figures138/games` was loaded and played on. Whatever the original keeps out of its saves is lost there. Look at the unbroken games in `MOO3_RE/whole92/games` (a save every 25 or 50 turns) before calling a gap a rule.
* Compare the New Orions' money with `MOO3_LOADED=1`, or it comes out short.
* `MOO3_RE/treasury140` has the scripts (`one.sh`, `gap.py`, `led.py` for the ledger turn by turn, `zz_orion.rs` for ships by design) and the tables.
