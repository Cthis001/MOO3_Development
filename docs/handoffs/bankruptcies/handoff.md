# Handoff: do empires go bankrupt more often than in the original? (row 7.4), 2026-12-30

## What this thread did

[Plan and figures](../../plans/bankruptcies.md). No rule was changed, so the protocol stays 132 and 134 is free.

* **They do not.** QA's port game fell to bankruptcy on turn 183 and its original game went on to turn 418; that was chance.
* **The money is the same.** Treasuries against gross product, and how often an empire is in debt, agree at every stage of 35 games of the original.
* **The fall is the same.** Three of the original's own games ended in bankruptcy. Played on in the port, each has the same treasury to the
  last AU and falls on the same turn.
* **It is as rare.** Without orders, by turn 81 at Hard: 3 of 22 games in the original, 5 of 66 in the port. In both the empire had been taken down to its last planet first;
  the debt is the end of a lost war, not its cause. With QA's set-up under auto-run none of 40 port games to turn 200 had a bankruptcy.

## Left

* Under auto-run the player's empire holds somewhat fewer people and planets than in the original from turn 80 on (Cluster Small, Easy, 8 computers; 13 games against 30, about 2 spreads). It is
  one look among many and was not followed; more games of either would tell.
* What [the thread before](../misread-tables/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* An empire that has just fallen stands in the original's last autosave with a treasury of 0 and its planet still there. The debt is in the save before.
* A bankruptcy at a few hundred AU means a gross product smaller than that. Look at when the planets went, not at the money.
* `MOO3_RE/idle121/play/games` are games of a person who gives no orders, not of auto-run. `MOO3_IDLE=1` plays the like in `whole_games`.
* `MOO3_RE/money134` has the tables of all games (`orig_all.tsv`, `port_*.tsv`, `giant.tsv`) and the scripts that compare them (`cmp.py`, `idle.py`, `rank.py`).
