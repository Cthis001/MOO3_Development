# Handoff: why a computer empire earned less on some single turns (row 7.4), 2026-12-30

## What this thread did

[Plan and figures](../../plans/computer-product.md). Protocol 134 (133 is unused).

* **It was a rule.** When an entourage leader dies, or is struck down by an assassin or an event, the original still counts what the leader does
  while the planets work that turn. The port took it away first, which cost that empire 3 to 14% for the turn. A leader hired at the end of a turn now
  also counts from the next orders on, not while the turn is open ([`leaders.md`](../../reverse-engineering/leaders.md), "Effects").
* The turns that no dice could explain because of a leader now match. The computers' shortfall after one turn went from 0.08% to 0.03% of their product, and
  their people grow 0.15% less instead of 0.20%. Of the rest, what I looked at was technologies found by luck; they come as often in both (1,509 against 1,516).
* **It does not explain the planets.** Played on from turn 1 the computers still hold 98 planets at turn 100 against 103 (z 2.6), though their product there is
  now 1.7% short instead of 2.9%.

## Left

* The 98 against 103 planets, from ten games. No single turn shows a cause, and from turn 80 on both agree. More games of the original would say more than
  another look at these ten.
* One odd turn the other way: `h2_1` turn 120 empire 5 makes 12% less in the original than with any of 12 dice, all of it at star 17. Not looked into.
* What [the thread on people under auto-run](../auto-run-people/handoff.md), the threads after it and those before it list under "Left" stands, but for the lead on single turns.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `people_compare`'s `one_turn` changes the dice after the save has loaded. For one odd turn change them in the save's bytes instead, as the probe does.
* When every planet of an empire is off by a like share, compare its leaders and technologies before its planets.
* Technology effects of a loaded save stand in another order than in a game played on: compare them as sets.
* `MOO3_RE/product134` has the probe (`zz_product.rs`: `empires` for leaders and effects, `product` for planets, `MOO3_WANT=game:turn:empire`),
  the tables (`one.tsv`, `final/on1.tsv`) and scripts (`emp.py`, `pl.py`, `z.py`).
