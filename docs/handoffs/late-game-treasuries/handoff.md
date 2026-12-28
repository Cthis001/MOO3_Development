# Handoff: the computers' money late in a game (row 7.4), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and numbers](../../plans/late-game-treasuries.md). A turn rule changed: network protocol 75, with
`PastRules::orions_keep_all` for older saves and the kept save `rules-75.moo3save`.

* The question was whether the computer empires pile up more money late in a game than the original's. They do
  not: over turns 30 to 100 and 196 to 217 their treasuries are 11 to 15 percent of gross product in the port, 14 to 15
  in the original, and the big totals of long games come from big output.
* One difference was found: at Easy and Medium the original's New Orions scrap warships past 200 and 500 in
  reserve, for half their price (`0x639640`). The port kept them all. It now scraps the same ships
  (`military_ai::spare_reserves`; [`new-orions.md`](../../reverse-engineering/new-orions.md)).
* The original forgets which designs the New Orions began with once a save is loaded, and then scraps those
  too. The port always spares them (original-bugs, 205).

## Left

* The original's saves end at turn 217: the KLACKON game is lost at turn 220, when a rival becomes president of the
  Orion Senate. From turn 300 on the big game's treasuries reach 17 to 20 percent of gross product, and nothing of
  the original's can say whether its own would too.

## Traps

* The KLACKON saves from turn 200 on come from a game that was loaded, so the New Orions' treasury there
  (431,800 AU at turn 205) holds the price of starting ships the port keeps.
* An empire's race number does not lead to the New Orions' race row: use `RaceRules::race_for`.
* `crates/moo3-sim/tests/treasury_growth.rs` (ignored; `MOO3_FROM`, `MOO3_TURNS`, `MOO3_EVERY`, `MOO3_DICE`)
  plays saves on and writes every empire's treasury, planets, gross product and spending.
