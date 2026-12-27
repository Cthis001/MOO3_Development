# Plan: a planet's Tax Income the turn after loading (row 7.14)

QA (2026-12-27, build 7a10c4e), the KLACKON turn 200 save, END TURN. Tax Income on turn 201,
original / port: Achird I 11927 / 11578 with no orders, 12537 / 12170 with its tax at 21%,
12519 / 12152 with Achird III's at 21% too, and Achird III 11823 / 11388. Gross product and trade
of Achird I are the same in both. Turn 200 matches.

The product and the rate agree, so what differs is the collection multiplier (`gTaxColl`), which
the system's government areas push, or the system's tax that Achird I collects.

## Steps

1. A probe (`crates/moo3-sim/tests/tax_income_spread.rs`): play the turn over many seeds with QA's
   three sets of orders, and list Tax Income with the labourers in the system's government areas.
2. The same figure for every planet of the original's own turn 201 saves against the port's: as
   played, and with the original's labourers put in the port's areas.
3. If the misses go with the labourers, it is chance: write it up, change nothing. If any is left
   where labourers, product, trade and rate agree, trace that rule, with a failing test first.
4. Notes, the plan row, `handoff.md`, one pull request.
