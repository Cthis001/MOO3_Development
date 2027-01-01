# Plan: tribute is paid and received in 1.3 (row 10.7)

cthis chose it for 1.3 on 2026-12-31 ([original-bugs.md](../original-bugs.md) rows 92 and 93). How the original does it:
[diplomacy.md](../reverse-engineering/diplomacy.md), "Tribute (9.5)". A game of the original's keeps every step of that.

## The rule

* A tribute in force is one kept between two empires in contact that both live: a promised or demanded `Pay Tribute`, or the one an
  accepted surrender carries while its peace lasts. Several at once add up.
* The tributes in force as a turn opens are what the ledger and the forecasts show. After that turn's orders each is paid once:
  out of the payer's treasury, into the receiver's. So one agreed this turn is shown and paid from the next one, and one
  ended this turn is still paid as shown.
* A promised tribute pays the amount it was weighed at (the giver's worth over 18), whoever asked for it.

Chosen here, as the row leaves it open:

* A payer in debt pays all the same and goes deeper into debt, as with its other fixed costs. The receiver gets it whole.
* If one of the two is gone when it is time to pay (it resigned this turn), neither treasury moves.
* War between the two ends a tribute for good. The original only forgets the flags by which it can be ended, and it is paid on.
* `Command::TributeBudget`, the adviser's order for item 7, changes nothing: nobody sets what is paid.

## How

No new state. 1.3 works the figures out from the messages kept (`GameState::tributes`); `Empire::tribute_paid`, `tribute_received` and
`tribute_item`, the original's figures (this turn's amounts, not totals as we thought then: [early-budget.md](early-budget.md)), stay untouched. The ledger, `cash_flow` and the adviser ask
`GameState::tribute_item` and `tribute_received`, which give those in a game of the original's.

## Steps

1. Failing tests (`crates/moo3-sim/tests/tribute.rs`): both versions, several turns, both directions of a deal, several tributes, debt,
   the dead, endings, war.
2. The rule, and `PastRules::tribute_adds_up` for games of 1.3 begun on protocol 145 to 147.
3. Protocol 148, the kept save, the lines in `past-battles.txt` and `past-ruins.txt`, and a first kept save of a 1.3 game.
4. Older saves (`MOO3_RE/saves134/go.txt`), `driver.sh parity`, format, Clippy.
5. Plan row, original-bugs.md, diplomacy.md, handoff.
