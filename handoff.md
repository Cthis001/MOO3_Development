# Handoff: one source of truth for project status (2026-12-18)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). The old stacked log (every
thread's handoff from 2026-12-12 to 2026-12-18) is in git:
`git show fbb33bd:handoff.md`.

## What this thread did

* **Why cthis saw an old plan:** the main checkout on cthis's PC
  (`MOO3_Development`) was still on branch `claude/title-turn` (PR 384,
  merged), so its `docs/project-plan.md` was days old. On main, 4.11, 4.12,
  5.10 and 5.11 were already right. The checkout is now back on `main`.
* **Plan, section 3 (phases):** rewritten to match the WBS. Phases 0 to 3
  done; multiplayer in progress (4.12); M5 "playable by a human" **not met**:
  the game is not playable yet. New row **7.8, a playable game**.
* **Plan, section 5 (next up):** was from 2026-12-12; now 7.8, 4.12, 7.4.
* **Row 7.4:** stays In progress; its status now says up front what is left.
* **Redundant files:** this file was a 160 KB log that repeated the plan; it
  is now this short note. README and the `run-moo3` skill point to the plan
  as the one status source and say to replace `handoff.md`, not append.
* **Old builds:** none are tracked in git. The old `dist\MOO3-0.1.0-windows-x64.zip`
  in cthis's checkout was deleted (`tools/package/package.ps1` rebuilds it).

## Next

1. **7.8:** play from the main menu, list what stops play, fix one PR each.
2. **4.12:** the five LAN bugs in the row.
3. **7.4:** make the compare, battle and landing probes assert counts as
   floors; fix or relax `every_section_reads_exactly` for new turn-1 saves.

## Open technical leads (carried from the old log)

* Bombardment after a punishment strike is about 1.6 times the port's: read
  `0x475bd0`'s callers `0x4869b4`, `0x4b6cef` (7.4, 7.7).
* 5.10 classes, 46 of 533 misses: the original's per-star list of empires
  present (`tStar +0x130`) holds more than planet owners; trace who adds a
  `tSystemImp` (`tSector_v73`, `tEmpire_v90`, `tEmpire_v341`).
* The ruler may be rolled with the wrong ability table (`leaders.md`,
  "Open: the ruler's table").
* Nebula drawing: the light's scale (projection `+0x14`) and blend mode
  `0x84` are not traced; the galaxy background dust is not drawn at all.
* Master's notes: screens the port lacks ask for no notes yet.
* Measuring: the install's `AutoSaveHistory` was overwritten; compare with
  `MOO3_COMPARE_DIR` at `MOO3_RE/longrun` or `MOO3_RE/savegames_backup`.
