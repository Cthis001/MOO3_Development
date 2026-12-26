# Handoff: a planet just conquered, in the original's saves (part of row 7.14), 2026-12-26

Status lives in [`docs/project-plan.md`](../../project-plan.md). Plan, findings and causes:
[`docs/plans/conquered-planet-import.md`](../../plans/conquered-planet-import.md).

## What this thread did

* QA's save of turn 203, Pinell IV: Subjugated, Newly Conquered and Frontier, Tax Income
  56 and the rings of the people who live there, as in the original.
* A region is judged for a farm or a mine by who lives there. That is a turn rule: network
  protocol 50, `PastRules::owners_judge_sites`, kept save `rules-50.moo3save`.
* `crates/moo3-sim/tests/conquered_planet.rs` (ignored) measures it on the real save:
  `MOO3_INSTALL_DIR=... CONQUERED_SAVE=... cargo test --release -p moo3-sim --test
  conquered_planet -- --ignored --nocapture`.

## For QA

The area being built and Production Points can still differ from the original on that save:
which area comes first is chance (about 1 in 3 is research). Not a fault.

## Left

* A planet **given** to an empire shows as Newly Conquered in the port. The original
  leaves its turn of settling and both marks alone (seen on star 21, planet 3, given on
  turn 201). `GameState::new_rates` calls `Standing::taken` for gifts too. A turn rule.
* The loser's system still counts the lost planet's product in its tax for that turn in the
  original; the port leaves it out.
* The farm and mine figures of a region still read the port's region and planet lists, where the
  original reads fewer ([economy-turn.md](../../reverse-engineering/economy-turn.md),
  "Whose farm and mine").
* Not checked: `homeworld::colony_regions` judges by the owner's race too.
