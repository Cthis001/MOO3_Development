# Handoff: builds refreshed from main (2026-12-18)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show fbb33bd:handoff.md` (to 2026-12-18) and `git show c1a8499:handoff.md`
(the 7.9 main menu thread).

## What this thread did

No code change. Rebuilt every local build from main at `c1a8499` (PR 419).

* cthis's main checkout fast-forwarded from `bdad1b5` to `c1a8499`
  (`git merge --ff-only origin/main`); worktrees left alone.
* **`target/release`** (`cargo build --release --workspace`, 2m 13s). This
  is also the exe the Linux PC copies: the SMB share `MOO3_Development` is
  the checkout itself, so `HERMES.md`'s
  `smb://192.168.86.242/moo3_development/target/release/moo3-client.exe` is
  this build. Its commit is now written beside it in
  **`target/release/BUILD_COMMIT.txt`** (hash, subject, build time).
* **`target/dist`** and the player zip (`tools/package/package.ps1`, 7m 12s):
  `dist/MOO3-0.1.0-windows-x64.zip` (7.8 MB) and its unzipped folder. Its
  commit is in `target/dist/BUILD_COMMIT.txt`. There was no older zip to
  delete (root `dist/` had been removed earlier); the script overwrites a
  zip of the same version.
* Lesson: after any rebuild, rewrite the `BUILD_COMMIT.txt` beside it, so QA
  can tell which commit an exe is. Nothing does this automatically yet; a
  line in `driver.sh build` and `package.ps1` would.

## Next

1. **7.8:** play from the main menu, list what stops play, fix one PR each.
2. **4.12:** the LAN bugs in the row (the address memory is done).
3. **7.4:** make the compare, battle and landing probes assert counts as
   floors; fix or relax `every_section_reads_exactly` for new turn-1 saves.

## Open leads from the 7.9 main menu thread

* Which game state runs the front-end menus and how its Escape (state
  field `+4` = 4 in `tGameStateTitleScreen_v2` and the like) is handled:
  not traced.
* SEND MESSAGE on MULTI-PLAYER SETUP: `0x4f19e0` calls its slot `0x8c`
  (maybe greyed at the start); not traced.
* The CREDITS and MAIN MENU buttons on the credits screen have the same
  bullets; whether they light like the menu's was not checked.
* QA's screenshots of the original's credits were not to hand: the line
  spacing (entry height from the texts' own heights) is from the code only.

## Older open technical leads (carried)

* Bombardment after a punishment strike is about 1.6 times the port's: read
  `0x475bd0`'s callers `0x4869b4`, `0x4b6cef` (7.4, 7.7).
* 5.10 classes, 46 of 533 misses: the original's per-star list of empires
  present (`tStar +0x130`) holds more than planet owners.
* The ruler may be rolled with the wrong ability table (`leaders.md`).
* Nebula light scale and blend mode `0x84` not traced; galaxy dust not drawn.
* Measuring: compare with `MOO3_COMPARE_DIR` at `MOO3_RE/longrun` or
  `MOO3_RE/savegames_backup`.

## Standing rules and lessons

* Never write the owner's name in the repo, commits or PRs; use "cthis". PR
  bodies leave out the "Requested by" line.
* Keep cthis's main checkout on `main`; work in a worktree.
* CI's Clippy is newer than the local one; keep loops clippy-clean anyway.
