# Handoff: the money on the turn a revolt starts (row 7.14), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/revolt-turn-taxes.md). Protocol 119.

* **No money was lost on turn 203.** The treasury, the taxes and the budget agree with the original's, one turn from its own saves and played
  through from turn 200. What QA read is the estimate beside the treasury.
* **That estimate forgot planets that left as the turn ended.** The original keeps the gross product its planets made as they worked until the
  empire's next turn; the port added up the planets it still held. It now reads the kept figure: turn 203 gives -3.1k to +5.9k (original
  -2.5k to +4.8k, before -20.7k to -10.1k).
* **Budgets, the turns until the treasury runs dry and the worth of trades read the same figure** (`GameState::gross_product`,
  `PastRules::budgets_by_held_planets`). It matters only to an empire in debt or nearly out of money. No save at hand shows a difference, so
  that part rests on the original's code.

## For QA

At 20% and 30% from turn 200, the change in brackets on turn 203 should be about -3k to +6k, and on turn 204, if the empire lives, about -35k to
-21k. An older save opens with its old budget rule, but shows the new estimate.

## Left

* What the threads before left: fewer planets for the computers from turn 100 on, in
  [its handoff](../../handoffs/warships-in-task-forces/handoff.md), and turn 92 at Ching, in
  [its handoff](../../handoffs/ching-even-battle/handoff.md).
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The figure in brackets is an estimate, not the change of the bank. Compare the treasury itself before looking for money.
* An empire's own sums (`+0x30` to `+0x38`) are of its last turn, not of the planets it holds: `gam` has them as `unit.field_30`.
* `MOO3_RE/revolt119`: `many.py COPY SEEDS` plays turns 200 to 205 at these taxes in a copy of the original (about 100 s a seed, one copy at a
  time: two hide each other's windows), `zz_rev.rs` has the comparisons.
