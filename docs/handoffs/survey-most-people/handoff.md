# Handoff: SURVEY's most people on planets nobody owns (rows 7.14, 9.26), 2026-12-25

Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before
(hand-set taxes and spending) is in
[`docs/handoffs/kept-orders/`](../kept-orders/handoff.md): its
"Left" still stands, as do the older handoffs it names.

## What this thread did

Plan and outcome: [`docs/plans/survey-most-people.md`](../../plans/survey-most-people.md).

* SURVEY asks for the planet's owner, so on a planet nobody owns the player's
  technologies do not count (`GameState::survey_room`). Drakka I, II and V on the
  turn-200 save match the original.
* `PlanetLists::terms` now holds the original's rule for everyone who asks on
  a planet nobody owns: an empire's `MaxPop` and `MnMaxPop` count in the moons'
  shares alone. This changed growth and migration of the regions empires hold
  there. The original's saves prove it
  ([`population.md`](../../reverse-engineering/population.md)).
* `PROTOCOL` is 36, with a kept save and `PastRules::holders_limits_whole`.
  `PastRules::ALL[0]` is now protocol 35's rules: code that wants an older
  build's rule should look for its field, not its place in the list.

## Left

* Four askers still differ from the program, not proved on the saves
  ([`population.md`](../../reverse-engineering/population.md), "Who asks, and what the
  port does"): the colony value of computer players' targets, an empty region's
  moons, whose technologies count where migrants look for a place, and damage to
  a region on a planet nobody owns. A change to any raises `PROTOCOL`.
* For QA in the original: SURVEY of another empire's planet, and of Alahain-B II
  just loaded and after one turn.
