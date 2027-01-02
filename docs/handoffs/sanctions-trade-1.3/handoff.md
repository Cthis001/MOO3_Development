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

* **Sanctions come first, the agreement after** (corrected 2027-01-02). An agreement makes the two treaty partners, and `Impose Sanctions` and
  `Impose Embargo` are listed under Pronouncements only against an empire one has neither a treaty nor an agreement nor an agreed peace with, or
  one the Senate punishes that way while one sits in it. The same in the original. So: pick a neutral empire in contact, send `Impose Sanctions`
  and `TA: Economic` in the same turn. If it accepts, the agreement pays 60% (10% under an embargo, not 1%).
* While both hold, `End Sanctions` is not in the list either; ending all trade agreements brings it back a turn later.
* Add an open border to an economic agreement: that one agreement pays 1.3 times as much, whichever came first. The ledger's
  Inter-Civilization Trade is the sum over all partners, and each agreement's value moves by up to 5 hundredths of its size a turn, by dice and relation.
  So two games played on do not show it. Compare one turn: the agreement's size x value (cut to whole AU) x 1.3 is its part.
* With an embargo of your own on an empire you get on with, Exchange Items lists the promises to end and to ease it on your side, no longer on theirs.
* Spaceport trade changes by a few percent only. Not a fault.
* In a game of the original's none of this changes.

## Checks on the Windows PC

All passed on da61d675: 77 saves of 1.3 and 247 older ones with unchanged hashes, parity, 46 original-save tests, 58 planet screen tests.

Three of the 46 print "skipped" and count as passed when their saves aren't found: they lie outside the original game's folder. Run again with
`MOO3_COMPARE_DIR` set (it takes one folder), all three found them and passed:

* `MOO3_RE/longrun`: `a_loaded_planet_has_the_unrest_factors_the_original_shows` (`AutoSave_00100.gam`)
* `MOO3_RE/custom_picks/qa`: `a_saved_empire_keeps_its_custom_picks` (`qaB_std_t1.gam`, `qaB_cust_t1.gam`, `_t2`, `_t4`, `_t5`) and
  `a_saved_empire_has_what_its_ruins_give` (`qaB_cust_t1.gam`, `_t2`, `_t4`, `_t5`)
