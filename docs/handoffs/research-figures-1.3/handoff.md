# Handoff: the research screen's figures are right in 1.3 (row 10.18), 2026-12-31

## What this thread did

[Plan](../../plans/research-figures-1.3.md). Screens only: no protocol number, no `PastRules` entry, no new kept save.

* **Turns.** `Project::turns_left` takes the game's version and leaves the roll out in 1.3, on the Technology screen and in the reports of
  overruns and sabotage. The roll is still made and kept.
* **Forecast.** `spending::research_estimate_by` adds up what every planet buys and their capacity, as the turn does. On the KLACKON turn 200
  save with 2,000, 10,000 and 40,000 AU of additional research 1.3 is 0.5% off at most; the original says up to 27% too much.
* **Shares.** `main_screen::school_orders` writes the six shares as shown (`raw`) in 1.3, then orders `SplitResearch`. Both orders are old,
  and every build plays them alike.
* A game of the original's shows, orders and plays as before.

## For the next 1.3 threads

* A 1.3 fix that gives other orders of kinds there are already is no rule: an older build plays them the same, and so do older saves.
* `raw` alone writes a share but leaves the turn's points where they were. `SplitResearch` with the empire's research makes them follow.
* A report's text or number is in no hash, message or stored state, so it may differ between builds.

## Left, as leads

* **The turns can still be one or two too few in 1.3**: 20 of 183 projects in the original's saves, 15 of them Hydroponic Farms, where a
  turn's 4.62 points are cut to 4. The original's formula takes the share of the cost before that cut. Dividing by the project's `rate`
  would be exact. The row asks only for the roll to go.
* Sabotage is reported with the turns from before it, as in the original. No row of the SitRep shows that report.
