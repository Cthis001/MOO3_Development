# Handoff: one source of truth for project status (2026-12-18)

Two PRs: 406 (the plan and this file) and 407 (the project folder's old
`handoffs/` notes folded in here, in `tools/re/README.md` and in
`docs/parity/observed-original.md`, so that folder can go).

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
* **Project folder notes folded in (PR 407):** the Linux PC's Wine setup,
  its script (`tools/re/moo3-wine-setup.sh`) and the 4.11 commands are in
  `tools/re/README.md`; the original's screens as a checklist for 7.8 are in
  `docs/parity/observed-original.md`; the rest is below.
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

## Known differences not on a plan row (review of 2026-12-14, not rechecked)

From a read-only compare of the port with the original. Most of its gaps
were closed since (5.9, 5.10, 6.9, 6.10, 4.8); these were not checked again:

* The sim's default difficulty is Hard; the menu's is the original's. Any
  path that skips the menu (headless, tests) plays Hard.
* A second colony ship in one task force fails, as the owner is set at once
  (`ships-and-task-forces.md`, "Still open").
* Ground battles stop after the rounds; what follows them (`0x5978a0`) is not
  ported, and region owners sit on a siege list as a guess (`ground.rs`).
* Power ranking leaves out school levels, ship sizes, planet shields and
  bases; random events and the AI read it (`events.rs`).
* The Antaran expedition countdown approximates the path finder (`antarans.md`).
* Host migration is a fix the original lacks but is not listed under "Fixed
  rather than kept" in `docs/original-bugs.md`.
* Options kept but unused: help speed, animation speed, cursor, graphic detail.
* Stale "not ported" module comments were seen in `diplomacy.rs`, `spies.rs`,
  `designer.rs` and in `breakaway.md`, `victory.md`, `diplomacy.md`, `new-orions.md`.

## Standing rules and lessons

* Never write the owner's name in the repo, commits or PRs; use "cthis". PR
  bodies leave out the "Requested by" line. Git history was left as is (2026-12-13).
* When a stack of branches is squash-merged, restart every branch above it
  from the new main; GitHub's "conflicts" on the old ones are squash artifacts.
* Remote branch deletes run from cthis's PC (the cloud proxy blocks them).
* CI's Clippy is newer than a local Rust 1.97, which flags `needless_range_loop`
  where CI does not; keep such loops clean anyway.
* Keep cthis's main checkout on `main`; an old branch there shows old docs.
