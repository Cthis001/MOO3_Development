# Handoff: row 9.8, unrest and revolts (2026-12-21)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the RE
audit that wrote plan section 9, PR #468, and the Shipyards SHIP DESIGN and
FLEETS tabs, 8.7, PR #469) is `git show 41ca1e9:handoff.md`; read it for
the section 9 row list and the audit's working files.

## What this thread did

Plan row 9.8 (plan `docs/plans/9.8-unrest-revolts.md`), from the audit cthis
asked for. Branch `claude/project-thread-qgkamb`, one PR to main, not merged.
No player build.

- **The revolt** (`0x6be950`, the tail of region slot 3): a peopled region in
  revolt rolls two `[1, 51)` dice on the galaxy stream and calls region slot
  64 (`0x6c0620`), the bombardment's collateral damage, with class 2, that
  strength and empire -1 (no attack event). Planet slot 359 (`0x699630`)
  sums the counts and posts `RevoltDestroyBuildings` (planet, count) to the
  local player. Ported as `government::revolt`, run from `homeworld::produce`
  after each region's unrest update; the report goes to the owner
  (`reports::kind::REVOLT_DESTROY_BUILDINGS`).
- **The viceroy's kept order** (`0x6436d0`): a person's order 4 leaves a
  record on the empire's AI (`tAICommerce`, 10 turns, weight `2 x (ruler
  ability + 5)`, -2 a turn). While one exists the viceroy's step is
  `min(10, max(0, 10 - ceil(weight)))` and the rate stays within it of the
  kept rate. Ported as `Empire::kept_taxes` (`government::KeptTax`, hashed
  only when not empty), kept in `SetPlanetTax`, aged at the start of
  `apply_orders`, read by `government::kept_step`.
- **Unrest re-measured** (new ignored probe `autosave_compare::planet_unrest`,
  on `C:\Users\c_thi\MOO3_RE\savegames_backup\AutoSaveHistory`): 48 of 52 on
  main, 50 of 52 now; every tax rate exact; `compare_one_turn` region unrest
  31 to 33 of 36, all else unchanged. The fix: an area finished this turn
  has no staffing (area `+0x28`, stored by slot 33 before the build queue),
  so a new government area calms nothing until next turn. `homeworld::produce`
  diffs the areas around `spend_budgets` and `gov_areas::Staffing` gives
  those 0 (government, military, recreation and the sharing counts).
- Write-ups: `government-unrest-research.md` ("The revolt", the re-measure
  under "Military and recreation areas", "The viceroy"). Plan row 9.8 Done.
  No new original bug.

## Tests

- New: `planet_buildings::tests::a_revolt_wrecks_its_region`,
  `government::tests::a_kept_tax_order_holds_the_viceroy_back`,
  `systems::real_new_government_areas_calm_from_the_next_turn` (fails
  without the fix); `systems::real_viceroy_switch` now checks the kept order.
- `driver.sh check` with `MOO3_INSTALL_DIR`: see the PR. The six
  `tests/original.rs` failures (saved_task_forces_keep_their_heading,
  saved_spaceports_follow_the_rules, saved_events_rates_and_labourers_carry_on,
  saved_migration_targets_follow_the_governors,
  saved_natives_come_in_and_grow_as_saved,
  saved_colonies_grow_on_the_turn_they_land) fail the same on main: the
  install's AutoSave_00196/197 were overwritten (known).

## Left open

- The last two unrest differences are random event dice (event rows 26 and
  40 striking other planets): row 7.4.
- Where `tAICommerce` slot 15 (`0x61b3e0`, the records' ageing) is called
  was not found; the port ages at the start of each turn's orders, which the
  saves cannot tell apart.
- The original posts the revolt report only for the local player; the port
  posts it to every owner and the client shows its own.
- Ghidra: the main project was locked by another thread, so this thread used
  a copy at `C:\Users\c_thi\MOO3_RE\w98` (`run_script.ps1 -Work`); it can go.

## Next

Plan section 5 "Next up", item 6: the next section 9 row (9.9, 9.5 or
9.10), one row per thread.
