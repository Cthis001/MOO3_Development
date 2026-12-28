# Handoff: how many people leave a planet (rows 7.4, 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/emigration-spread.md). The figures: "How many leave a planet" in
[`migration.md`](../../reverse-engineering/migration.md). A turn rule changed: network protocol 74, with
`PastRules::migrants_stop_at_old_systems` for older saves and the kept save `rules-74.moo3save`.

* QA saw more people leave Achird I in the port on three turns. That is chance: over 17 turns 5.05 people left in
  the original and 6.06 in the port's mean (z -1.5), and all KLACKON planets together are level (36.90 and 36.85).
* Over every empire the port sent about 2.4 percent too few. Its walk between stars left out wormholes and the
  systems an empire holds without a planet. Both are in now, and the long game's sum is within chance.

## Left

* Quinnipiac 2 in the KLACKON saves sends more in the original on every turn (0.18 to 0.25 against 0.14 to 0.17),
  with the same growth. The cause was not found. That game's sum over every empire is still 1.2 percent under the
  original's (z +2.9).

## Traps

* Planets of one turn share their dice's course: sum a whole turn for each dice run before working out a spread.
* The saves after the gift hold orders the player gave, which a run of the port does not.
* `crates/moo3-sim/tests/emigration_spread.rs` (ignored; `EMIGRATION_DIRS`, `SEEDS`, `OUT`) writes every
  planet's figures; copies of the saves and the scripts that read the table are in `MOO3_RE/emigration`.
