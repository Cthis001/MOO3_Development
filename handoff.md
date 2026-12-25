# Handoff: first contact as the original makes it (row 9.101), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(the combat scheduler in a network game) is in
[`docs/handoffs/combat-scheduler-network/`](docs/handoffs/combat-scheduler-network/handoff.md):
its "Left" still stands, as do the older handoffs it names.

## What this thread did

Plan and outcome: [`docs/plans/first-contact.md`](docs/plans/first-contact.md).

* An attack by an empire you never met is right: nothing in battle makes
  contact in the original, and an empire without a record is an enemy.
* Empires now meet through wormholes as through lanes, two links at most.
  Off-road links still do not count.
* Contact is made after the colony ships land and before migration and the
  ownership check, so a new colony brings contact the turn after.
* Whom an empire sees is worked out afresh each turn: two empires that stop
  being near each other, and do not both sit in the Senate, lose contact.
* `PROTOCOL` is 38. The rule before is `PastRules::contact_by_lanes`.

## Left

* Losing contact by distance rests on the program's code alone. No pair in the
  original's saves 30 to 100 lost contact.
* Tests that need an earlier build's rules should find the entry of
  `PastRules::ALL` by its field, not by its place, which moves with each rule.
* `git status` can hide a new `rules-N.moo3save` (cthis's PC ignores `Saves/` in
  any case of letters): add it with `git add -f`.
