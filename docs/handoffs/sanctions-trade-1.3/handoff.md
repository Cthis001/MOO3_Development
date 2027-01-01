# Handoff: sanctions, embargoes and open borders change trade in 1.3 (row 10.21), 2027-01-01

## What this thread did

[Plan, with the rules and the figures](../../plans/sanctions-trade-1.3.md). Network protocol 169.

* In a game of 1.3 what is in force between two empires multiplies their economic agreement and the trade of their spaceports
  (`diplomacy::Relation::trade_share`): 0.6, 0.1 and 1.3. The empire that has an embargo or sanctions promises their end, and raising
  sanctions has its own row's figures.
* **An addition beyond the row**, which cthis can turn down: each punishment counts once and no longer than it lasts (bug 238). In the original an
  embargo raised from sanctions counts twice and never ends, so the promise would have ended nothing there.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::sanctions_spare_trade`.

## For row 10.30 (spaceport trade), not started

* `spaceports::demand` takes the share of the pair **before** the square root, as the original does. Keep it there: outside, an embargo would take
  90% of the trade, not 68%.
* Goods from other systems count twice today (row 53 of the bugs). Counting them once lowers what other empires' ports bring, and so what
  an embargo costs. Measure the three again after 10.30 with `sanction_games.rs`.
* `homeworld::TurnFacts::relation` is where the share comes in; it asks what is in force as planets trade.

## Left, as leads

* Computers never end sanctions or an embargo, so about half of all pairs in contact end up under one. That is the original's table (weight 0).
  In 1.3 it now costs them trade; whether they should end one is a choice for cthis.
* The sheet's note on an embargo, "Ends all Trade and Research Agreements", is not done, in the original either.
* No text in the game names the spaceports as touched: the help speaks of trade agreements only.

## What QA can check

* In a new game of 1.3, with an economic agreement in force, impose sanctions: from the second turn after, the agreement pays 60%. Raise them to an
  embargo: 10%, not 1%. End it: all of it again. The AU is in the Finance ledger.
* Add an open border to an economic agreement: it pays 1.3 times as much, whichever came first.
* With an embargo of your own on an empire you get on with, Exchange Items lists the promises to end and to ease it on your side, no longer on theirs.
* Spaceport trade changes by a few percent only. Not a fault.
* In a game of the original's none of this changes.

## Checks on the Windows PC, and what they didn't reach

All passed on da61d675: 77 saves of 1.3 and 247 older ones with unchanged hashes, parity, 46 original-save tests, 58 planet screen tests.

Three of the 46 print "skipped" and count as passed, since their saves are not in the original game's `SaveGameFiles` folder. They are older than
this change and say nothing of it until the saves are put there (`crates/moo3-sim/tests/original.rs`):

* `a_loaded_planet_has_the_unrest_factors_the_original_shows`: `AutoSave_00100.gam`
* `a_saved_empire_keeps_its_custom_picks`: `qaB_std_t1.gam`, `qaB_cust_t1.gam`
* `a_saved_empire_has_what_its_ruins_give`: `qaB_cust_t1.gam`, `qaB_cust_t2.gam`, `qaB_cust_t4.gam`, `qaB_cust_t5.gam`
