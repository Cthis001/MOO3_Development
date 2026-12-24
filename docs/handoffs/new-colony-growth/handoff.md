# Handoff: a new colony's growth and landing report (QA 134, 135), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before are
`git show 3eb36678:handoff.md` (casus belli after a gift) and the ones it
names; their "Left" and "For the next QA" still stand.

## What this thread did

Plan and outcome: [`docs/plans/new-colony-growth.md`](../../plans/new-colony-growth.md).

* The SitRep lists a report once when several of one kind read the same, as the
  original: three colony ships landing on one planet are one line (134).
* A new colony's fast growth (135) and the migration mark that stays a turn
  longer (134b) are luck: migrants, not a wrong rule. Nothing changed there.
* `crates/moo3-sim/tests/new_colony.rs` measures small planets on real saves
  (ignored tests, run by hand).

## Left

* The original's people of Drakka I read 1 lower than the port's usual game on
  each turn (1067, 1089, 1111, 1134 against 1068, 1090, 1112, 1135). Rounding
  down explains three of the four. Not traced.
* Drakka I's most possible people on turn 202: 43090 in the original, 43420 in
  the port, equal from turn 203. Not looked into.
* The original keeps every report on a second list as well (`0x587b30`, `+0x44`);
  who reads it is not traced.
* QA 136 (a ship missing from Tarsin II's queue after loading) is not part of
  this work.

## For the next QA

* Send colony ships to Drakka I from the KLACKON turn 200 save: turn 202 tells
  of the landing once.
* Judge a colony's growth over several games with different orders, or by
  opening the original's autosave and playing one turn; one run each says
  little.
