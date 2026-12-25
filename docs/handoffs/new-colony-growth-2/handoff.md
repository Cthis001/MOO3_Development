# Handoff: a new colony sends nobody away (QA 144), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before are
`git show 7d02dc3:handoff.md` (fleet routes, #563) and the ones it names;
their "Left" and "For the next QA" still stand.

## What this thread did

Plan and outcome:
[`docs/plans/new-colony-growth-2.md`](../../plans/new-colony-growth-2.md); the
rule is in `migration.md`, "The order systems send in".

* Migration goes through an empire's systems, and its planets in each, in the
  order it gained them, as the original. By star number a new colony could send
  before the homeworld and lost about 2 percent of its people at a time.
* Network protocol 23.
* `new_colony.rs` takes `DRAKKA_MARKS` for QA's different orders.

## Left

* Drakka I's most people on turn 202: 43090 in the original, 43420 in the port;
  and 1067 against 1068 people. Not traced.
* Whether migrants come to a new colony too often is not settled: 30 of 132
  games of the port, none in 8 of the original. No rule was found to differ.
* Replaying the original's own dice, one lot from Voross's third planet still
  goes to another region than in the save.

## For the next QA

* Repeat section 144's runs. Drakka I must never lose people. 1135 on turn 205
  is the usual end; more (1247 to 1739) means migrants came, which is chance.
