# Handoff: what each DEA makes on PLANETARY INFRASTRUCTURE (row 7.14), 2026-12-25

Plan and result: [`docs/plans/dea-output-figures.md`](../../plans/dea-output-figures.md).
Trace: `docs/reverse-engineering/ui-layouts.md`, "What stands beside an area".

## What changed

* `Region::kept` (`economy::AreaFigures`): what each area made on its last turn.
  The turn writes it (`planet_ledger`, `planet_industry`, `push_areas`, the
  spaceports' trade) and the original's saves are read into it. It is not
  hashed. Government figures are worked out on loading, as in the original.
* `structures::makes` and `economy::shown_calm` show it, in the original's order.
* One turn rule: the governor judges a farm or mine it may scrap by that figure
  (`PastRules::scraps_by_estimate`, network protocol 39). Older saves load.
* `original.rs`, the gift to the Devin: on turn 202 they now and then declare
  war, by dice; `BaseCore` is checked only when they do not.

## Checked and not a fault

Voross V's 240 production points against 941: its queues are empty in the save
and each game fills them by dice. Expect production, expenses and ending bank to
differ on any planet whose queue has a free place in the save.

## Left

* Military and recreation figures were not seen beside a picture of the original.
* A port is matched to its goods by empire and species, in the original by
  species alone: differs only where one planet's ports belong to two empires.
