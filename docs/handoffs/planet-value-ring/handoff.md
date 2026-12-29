# Handoff: the ring round a planet's picture (row 7.14), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/7.14-value-rings.md). Client only: no turn rule and no `PROTOCOL` change.

* **The Planets list's ring** shows the planet's value (a twentieth for each 50 points), as the original's does, not people over most people.
* **The planet screen's ring** shows the same figure, and both the value as the last turn left it (`planet_value::kept_value`, the figure PR 799
  keeps), not worked out anew. A planet that lost its owner keeps its last value (Alzirr I), natives have none.
* **The star system screen's ring** is the same in both games: 15 pictures that turn, seen at two moments. Nothing changed there.

## Checked

QA's six planets on the KLACKON turn 200 save have the original's rings (a test, and a picture of the list and of Achird I). One turn played from
the original's saves, seven pairs: 1,881 of 2,046 owned planets have the next save's ring, the others are one picture off; all 114 of nobody's match.
That was counted before PR 799 was merged in, with the value kept at the same step of the turn.

## For QA

The six planets of 2026-12-29 in the Planets list, both games, just loaded and after END TURN.

## Left

* The [last thread's](../bombing-order/handoff.md) "Left" still stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Two threads kept the same figure of the original's (`+0x168`) on the same day. Look at open pull requests again before opening one.
