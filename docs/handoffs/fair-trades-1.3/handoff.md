# Handoff: computers judge whether a trade is fair in 1.3 (rows 10.10 and 10.20), 2027-01-01

## What this thread did

[Plan, with the design and the trial games](../../plans/fair-trades-1.3.md). Network protocol 161.

* In a game of 1.3 a computer empire weighs a first offer of an exchange (`exchange::judge`): it must get at least the share of `MinTradeAmt` for
  what it gives, by how the two get on. Below that it asks for what makes it fair (`exchange::make_fair`) or refuses.
* A demand sours the relation by its size and is accepted less the more it asks for (`diplomacy::demand_size`). The tone of a message counts.
* The five smaller faults of row 10.10 (bugs 58, 61, 62, 64, 65) are put right.
* A game of the original's is as it was: same hashes, same dice, same saves. 1.3 games begun before protocol 161 load by
  `PastRules::trades_unweighed`.

## For the next 1.3 threads

* **Ask `GameState::weighs_trades`.** The rules of diplomacy are handed about without the game, so the one place that needs it there reads
  `DiplomacyRules::demands_sour`, set for the turn in `GameState::diplomacy_turn`.
* **The tone's figures** are `DiplomacyRules::tone` and `tone_missed`. `emphasis` and `missed_by` stay 0, as the original reads them.
* **`trade_values.rs`** compares trades in whole games, and puts the same offers to both rules with the same dice (`put_to_both`). Use the second for
  what a rule does by itself: two sets of games differ by more than the rule does.
* **A new entry of `PastRules::ALL` goes first**, so a test must find the entry it means by its field, not by its place.

## Left, as leads

* Close friends still swap at four for one, because computers also offer no more than that to them (`MinTradeAmt`). If a player finds
  friends too easy to milk, that table is the figure to change, for both sides at once.
* To declare war on a third empire counts as 110 to 200 AU, the relation between the two who deal. That is cheap late in a game.
* Planets with people of their owner's kind are worth more now as gifts too, so such a gift warms its receiver more.
* Empty land of a planet still counts nothing.
* A computer picks the tone of its own messages by dice, not by what would work.

## What QA can check

In a new game of 1.3, offer a neutral empire your cheapest technology for its dearest: it should never say yes, and now and then ask for something
more. Offer about as much as you ask for: it should accept now and then, and more often on better terms. Ask it for a planet as a demand: the
relation falls at once. In a game of the original's nothing changes.
