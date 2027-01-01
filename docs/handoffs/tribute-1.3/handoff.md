# Handoff: tribute is paid and received in 1.3 (row 10.7), 2026-12-31

## What this thread did

[Plan](../../plans/tribute-1.3.md). Network protocol 148 (146 is PR 875's, 147 the Senate laws').

* In a game of 1.3 the tributes in force as a turn opens are paid once after its orders: out of the payer's treasury, into the receiver's.
  The ledger, the top bar's estimate, the turns until broke and the finance adviser show and use that same figure.
* A tribute demanded in a deal pays the amount it was weighed at, as an offered one always did.
* Games of the original's play as before. 1.3 games begun on protocol 145 to 147 load by `PastRules::tribute_adds_up`.
* The kept 1.3 save `rules-148-v13.moo3save` has tribute in it, next to the laws of 147.

## Left, as leads

* No AI empire weighs yet whether a tribute is worth it beyond the original's rules; rows 10.10 and 10.20 are about that.
* The adviser's target for spending goes by taxes, trade and interest, as the original's: tribute received counts in the turn's net, not there.

## Traps

* 1.3 keeps no tribute figure: it is worked out from the messages kept. Read `GameState::tribute_item` and `tribute_received`, never the
  fields of `Empire`, which are the original's (this turn's amounts; until 2027-01-01 we took them for totals over the game).
* A tribute needs both empires alive and in contact. In a test, seat them in the senate, or contact is lost on the first turn.
