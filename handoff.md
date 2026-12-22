# Handoff: QA build of main at PR 479, 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (the
diplomacy exchange screens, plan 9.18) is `git show 15e51f6:handoff.md`; its
open points and gotchas still stand.

## What this thread did

Built main at `15e51f6` (PR 479) with `driver.sh build` into the main
checkout's `target\release`, the folder the Linux PC's QA reads over the
`MOO3_Development` share. It replaces the build of `9185f13` (PR 470), so it
adds PRs 471 to 479. No code changed.

`BUILD_COMMIT.txt` there says `15e51f6`, built 2026-12-22 08:19 local.
SHA-256 of `moo3-client.exe` starts `130CE3DF93E4B1BF`.

Checked on the published files: they read back through the share from this
PC; `moo3-headless --galaxy D --seed 7 --turns 20 --verify` finished; the
client loaded `longrun\AutoSave_00054.gam` and drew the FOREIGN OFFICE in-box,
with an empire selected too. The exchange and incoming message panels were not
opened, the full tests were not run, and nothing was launched from the Linux
PC.

## Gotchas

* It was built from a worktree with `CARGO_TARGET_DIR` set to the main
  checkout's `target`. The main checkout's own files were not pulled and are
  still at `9185f13`; `BUILD_COMMIT.txt`, not that checkout, says what the
  exes are.
* The player zip was not rebuilt. The last one is `a7455b6` (PR 462).
* Row 9.18 in the plan still says "PR open"; PR 479 is merged.

## Next

QA row 8.4 (diplomacy) on the Linux PC with this build. Two things only the
original can settle: how View Incoming Messages looks, and whether the row
after a goods name that wraps moves down (the port's overlaps).
