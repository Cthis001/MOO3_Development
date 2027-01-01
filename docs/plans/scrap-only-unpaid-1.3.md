# Plan: an empire scraps only what it cannot pay for in 1.3 (row 10.13)

Bug 30 of [`original-bugs.md`](../original-bugs.md), chosen for 1.3 by cthis (2026-12-31). Games of 1.3 only: the original's
games and every older save play as before, with the same dice and the same hash.

## Today

When the maintenance budget is more than 1 below what an empire's units cost, its military scraps forces until they cost that much
less (`force_cuts::cut`, [`ai.md`](../reverse-engineering/ai.md), "Scrapping forces"). Once the reserves are gone it counts too little
for each ship: one in service costs 0.005 of its price a turn, but is counted at the reserve's 0.001. So five times the ships needed go.
A unit in a formation is counted at the reserve's rate too, whatever its formation's. And a task force that lost ships loses every
unit the rest cannot carry, even when nothing is owed any more.

## The rule in 1.3

1. **A ship counts for what it costs**, as `fleet::maintenance` charges it: price x the rate for where it serves, half for system ships
   and orbitals. `GameState::unit_upkeep` multiplies what ships cost by the senate's `FltMaint`, so what a scrapped one saves is too.
2. **A unit counts for what it costs**, as `ground::upkeep` charges it: the rate of its formation's kind (`ground::upkeep_row`), on a
   planet or aboard. One in the pool keeps the reserve's rate.
3. **Troops the ships left cannot carry** are scrapped one at a time only while something is still owed. The others go back to the
   empire's pool, to regroup as from a force that broke up (`ground::REGROUP_TURNS`), also when no ship is left.
4. **The shortfall is what is short now**: the smaller of what the units cost as the turn opened and what they cost when the cut is
   made, less the budget. Between the two come the orders and the reserve ships the player marked to be scrapped. Forces they
   ended or sent away on an expedition cost nothing any more, so nothing else has to go for them. New costs of the turn's orders are not
   held against a budget set before them, as today.

As today: the refunds, the reserves first, the even draws between lists, rings, ships and units, each force cut once, the margin of
1, and the one report.

## Where

| Place | What changes |
|---|---|
| `force_cuts::cut` | takes a `Counting`: the original's, or 1.3's with the law's factor; the pool as a `Vec` |
| `GameState::cut_forces` | which of the two, and point 4 |
| `GameState::force_cuts_fit` | asks the edition and the past rule, once for both |
| `PastRules::force_cuts_overshoot` | 1.3 games of protocol 145 up to the one before ours |

Nothing is added to the state.

## Steps

1. Tests first: `force_cuts.rs` by both ways of counting, and whole turns in `crates/moo3-sim/tests/scrap_only_unpaid.rs` in both
   versions and by the rule before.
2. The rule and its past rule.
3. A shortfall in the kept 1.3 game, and a test that a 1.3 game begun by the earlier rule loads.
4. Plan row, bug row, `ai.md`, `save-format.md`, handoff.
5. When protocols 154 and 155 are on main: take it in, our entry in front in `PastRules::ALL`, protocol 156, its two kept saves, and the
   lines in `past-battles.txt` and `past-ruins.txt`.
6. Before the merge: the whole test suite, the older saves, parity, and the client's planet screen tests.
