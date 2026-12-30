# Handoff: diplomacy and spy messages between two players (row 8.4), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/two-player-messages.md). The game did not change: all three of QA's findings are the
original's own. Read in its program, not seen on its screen.

* **A technology gift says "exchange items with us"** in the original too (bug 177). The "a gift of ..." lines are never used.
* **A Peace Accord ends "on these terms: ."** The original has a place for the terms and never fills it (bug 117). An
  armistice and a conditional surrender read the same.
* **One spy captured and slain in one turn** is right: caught by the secret police, then killed under questioning later
  in the same turn. The original tells both.
* New tests: `a_real_peace_accord_names_no_terms`, `a_spy_can_be_caught_and_killed_in_one_turn`.

## For QA

Do not report these three again. A picture of the original showing one is still welcome.

## Left

* What the [last thread](../silent-host/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `%value%` is not an unknown word to the original: it is read from a field (`0x957f84` + `0x118`) nothing writes.
