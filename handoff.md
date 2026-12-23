# Handoff: section 9 discovery, star lanes, loaded saves and blockades, 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (SitRep
messages) is `git show d0218be:handoff.md`.

## What this thread did

Branch `claude/project-thread-lky2vw`, PR 488.

* Compared the original with the port from row 9.2 on. Plan:
  [`docs/plans/9-discovery.md`](docs/plans/9-discovery.md); evidence:
  [`docs/parity/verification-9.md`](docs/parity/verification-9.md).
* Fixed what cthis asked for: computer fleets keep to the star lanes (9.63).
* Fixed what a loaded original save lost (9.62, 9.64) and the save tests (9.55).
* Built blockades (9.2).

## What is next

9.35 with 9.11. Then 9.3 and 9.4:
computers still send about twice the original's colony task forces and get half
its research areas.

## How to measure again

The probes are in `C:\Users\c_thi\MOO3_RE\disc9\probe` (outside the repo; their
paths point at this thread's worktree, so change `Cargo.toml` if it is gone).
`census START TURNS` compares totals after a long run (set `NOEXPL=1`: the port
now loads exploration itself), `offroad START TURNS` counts legs, `turn` and
`sit` compare single turns, `blkturn FROM TO` blockades. The save tests want
`MOO3_COMPARE_DIR=C:\Users\c_thi\MOO3_RE\savegames_backup`.

## Not done

* The other open rows of section 9, and all its Screen and Assets rows, which
  need both games on the desktop.
* 9.12, 9.13 and 9.29 wait for cthis's battle play-through (8.1).
