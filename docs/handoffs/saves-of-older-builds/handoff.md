# Handoff: a save of 40ec0b2 loads again (row 7.1), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before
(waiting orders in saves) is in
[`docs/handoffs/waiting-orders-in-saves/`](../../handoffs/waiting-orders-in-saves/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/recruits-past-rule.md`](../../plans/recruits-past-rule.md).
Rules for the next change: [`save-format.md`](../../decisions/save-format.md).

* A player's turn 52 save of a new game stopped at turn 1. It was whole: 40ec0b2
  (#553) wrote it, and #557 then changed how new ground units train. #557, #558
  and #563 all changed turn rules without raising `PROTOCOL`.
* `PastRules` now keeps the rules back to 40ec0b2 (`before_old_claims`,
  `gifts_cost_giver`, `recruits_train_twice`), one entry for each build. New
  turns play as before, so `PROTOCOL` stays.
* `rules-22-40ec0b2.moo3save` is a kept save of that build.

## Left

* Games begun from an original save load back to 7d02dc3 (#563) only: the start
  itself changed there, and a start has no past rule.
* Saves from before 40ec0b2 do not load: #553 moved when a person's tax rates are
  set, and before 17b8b17 (#554) the state's hash was another.
* The game shows only COULD NOT LOAD THAT GAME; the reason is on the console.
* Any open pull request that adds a field to `PastRules` must set it in every
  entry.
* Not looked into: with auto-run switched on, the orders a person gave that same
  turn seem to be thrown away. In the player's save the whole turn 1 set is
  refused with `IssuerIsAi`, as the hand-over to the computer is applied first.
