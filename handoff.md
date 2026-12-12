# Handoff: project plan work (2026-12-12)

* **CI is blocked.** Since 2026-12-12 GitHub Actions refuses to start jobs ("recent account payments have failed or your spending limit needs to be increased"). Clay said to keep working locally and not merge until CI is green again.
* **Merged so far:** plan items 3.1 to 3.11, 4.1 to 4.7, 4.9, 4.10, and the first five steps of 5.1 (PRs 59 to 63: combat rules, weapon fire, what a hit does to shields, armor and hull, design weapons, design defenses).
* **Waiting to merge, in order:**
  1. PR 64, branch `claude/auto-resolve`: provisional auto-resolve of a battle (`moo3_sim::battle::resolve`).
  2. Branch `claude/find-battles` (pushed, no PR yet; stacked on `claude/auto-resolve`): find battles each turn, then fight them in the turn's space combat step, with designs carrying their combat weapons and defenses.
  3. Branch `claude/missiles` (stacked on `claude/find-battles`): missile racks launch, missiles fly and fire their warhead.
  4. Branch `claude/fighters` (stacked on `claude/missiles`): fighter bays launch fighters every 90 seconds; fighters fight and can be shot down.
  5. Branch `claude/ground-combat-notes` (stacked on `claude/fighters`): notes only, scoping plan 5.2 in `docs/reverse-engineering/ground-combat.md`.
  6. Branch `claude/ground-units` (stacked on `claude/ground-combat-notes`): ground unit tables loaded (`rules::ground`), the AI's troop mix and its pick of the next troop, the militia an invaded planet raises, a unit's stats, a whole ground battle (`moo3_sim::ground::fight_invasion`), bombardment's toll on troops and people, ground forces on planets and task forces, the empire's unit pool, the `LandTroops`, `LoadTroops`, `GarrisonTroops` and `RecruitTroops` orders (recruits come from the planet's ground unit queue), and ground battles in the turn's ground combat step (`fight_ground_battles`). The state hash gained a `ground` part, so the golden hashes changed on this branch.
* **To resume once CI runs:** `gh run rerun <run id>` on PR 64 and merge when all four checks pass on its head. Then for each branch in order: rebase it onto main (`git rebase --onto main <previous branch's old head> <branch>`), open its PR, wait for green, merge. Because each branch includes the ones before it, merging only the last branch's PR (rebased onto main after PR 64) also works and saves CI runs.
* **Provisional parts of 5.1:** one engagement distance (4500) for every shot, three-minute time limit, random targets, planets do not fight, every pair of different empires is hostile (no diplomacy yet). Missile and fighter speed is a guess (the chassis's first extra value, 800), point defense does not target missiles, one fighter per launch, fighters never return. The original's ship placement, movement and AI targeting (`tSCAI_*`) are not decoded. Notes in `docs/reverse-engineering/combat-and-columns.md` (passes 12 to 17).
* **Still open in 5.1:** planets in combat (needs planetary buildings), point defense against missiles, movement and targeting. 5.2 next: a task force's troop capacity (`0x462340`, `0x49ba50`), the AI's recruiting (it uses `0x6c3ec0` and the AI planet's queue checks), bombard orders (`tQuery_BombardmentStrength`, planet slot 316) and the damage to buildings, regions keeping their own owner (the port keeps them on `Siege::held`), and plan orders for a side. Notes in `docs/reverse-engineering/ground-combat.md` (passes 21 to 42). Then 5.3 onward, and 4.8 (played battles in multiplayer).
* RE output stays in `~/MOO3_RE`, never in the repo.

# Handoff: graphics library decision (2026-12-12)

* Decided: Clay chose **wgpu + winit** (2026-12-12). Write-up in `docs/decisions/graphics-library.md` (status Accepted).
* Plan updated: decisions table and item 6.1 (Done) in `docs/project-plan.md`.
* Not done (on purpose): no dependency added. wgpu/winit go only in `moo3-client` when phase 6 starts; core and sim never depend on them.
* Next: plan item 6.2 (`moo3-client` crate) when phase 6 begins.
