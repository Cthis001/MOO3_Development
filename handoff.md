# Handoff: computer fleets that stayed home after a load, 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show b883b68:handoff.md` (SitRep technology links), before it
`git show a83be52:handoff.md` (save lists) and `git show acfa810:handoff.md`
(FLEETS tab); what they left still stands, but the latter's
"Next: Pinell" is done here.

## What this thread did

Plan and outcome: [`docs/plans/8.1-pinell-fleets-stay.md`](docs/plans/8.1-pinell-fleets-stay.md).

* Turn-200 KLACKON save, Pinell's Enemy Strength: 37 on main, 19 now, as the
  original's, on 20 of 20 seeds. PR 488 broke it.
* Cause: saved troops were put on the wrong task forces for every empire after
  one with an Antaran expedition out (`original::ground_forces`). It touched
  every loaded original save of that kind, not only Pinell. The military AI is
  unchanged. No save version, protocol or state hash change.
* Tests: `saved_indexes_do_not_count_expeditions` (runs anywhere) and
  `saved_troops_are_aboard_their_own_task_force` (needs the install and saves;
  fails with the old loader).

## Left

* `crates/moo3-sim/tests/original.rs`, run with only the turn-200 save in
  `MOO3_COMPARE_DIR`: 5 of 26 fail, with the same values without this fix. Not
  looked into: `the_map_comes_from_the_save`, `a_save_plays_on`,
  `saved_spaceports_follow_the_rules`, `saved_task_forces_keep_their_heading`,
  and `a_turn_1_save_forms_the_starting_task_forces` (wants a turn-1 save).
* Not seen on screen: the 19 is the sim's figure for the scheduler. QA can look
  at it on the next build.

## Gotcha

`Fleets::task_forces` holds expeditions too. Never turn a saved index into a
place in it by counting; use `original::in_sectors`.
