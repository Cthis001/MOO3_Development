# Handoff: an empire scraps only what it cannot pay for in 1.3 (row 10.13), 2026-12-31

## What this thread did

[Plan](../../plans/scrap-only-unpaid-1.3.md), with the rule's four parts. Network protocol 156.

* In a game of 1.3 a ship or unit scrapped for want of money counts for what it costs, not for what it would cost in reserve
  (`force_cuts::Counting`). Troops the ships left cannot carry go back to the pool once nothing is owed.
* What is short is worked out when the cut is made: a reserve ship marked for scrapping or a task force sent for Antarans the same turn
  costs nothing any more, so nothing else goes for it.
* A game of the original's is as it was, and draws the same dice. 1.3 games begun on protocol 145 to 155 load by
  `PastRules::force_cuts_overshoot`.

## For the next 1.3 threads

* **When it comes up.** Only a computer empire deep in debt falls short: a person's adviser always sets the whole amount, and no screen
  sends another. Once it comes to that, the cut of the budget is at least about twice the turn's net (`finance_ai::debt_cut`), so a test
  needs forces that cost more than that (`carriers` in `crates/moo3-net/tests/saves.rs`).
* **Staging in the kept game.** All empires share the dice, so a new event on its first turn can undo an older one (the planet that breaks
  away, the landed troops). `a_changed_rule_or_layout_raises_the_protocol` checks each; change a number in the staging when one fails.

## Left, as leads

* A task force marked to be scrapped (order 77) or to break up ends just after the cut, so it still counts in the cost then. An empire
  that is short and marked one the same turn can lose something more for it. Only a person who takes over from auto-run in such a
  debt could meet it.
* With the original's data a unit in reserve (0.004 of its price) costs more than one in a division (0.003) or a corps (0.002). So troops sent
  back to the pool can cost a little more than before, a thousandth or two of their price each. It is not scrapped for.
