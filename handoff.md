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
* Built blockades (9.2), the power ranking and spy risk (9.35, 9.11), the planet
  governor's goals, shipyard hull limits and the computer's ship orders (9.3).
* 9.4: one reserve of ships for a whole empire, scouts and colony ships formed
  from it, task forces filled as the original's, no way through another
  empire's system without a treaty, defence that holds nothing back, attacks on
  shared systems first. Original saves now bring the Guardian, the Antaran
  expeditions and the artifacts.

## What is next

What is left of 9.4 (its plan row lists it), then the open Direct rows of
section 9: 9.10's missing reports, 9.60, and discovery for 9.17, 9.33, 9.34,
9.37, 9.43 and 9.45 to 9.56.

## How to measure again

The probes are in `C:\Users\c_thi\MOO3_RE\disc9\probe` (outside the repo; their
paths point at this thread's worktree, so change `Cargo.toml` if it is gone).
`census START TURNS` compares totals after a long run (set `NOEXPL=1`: the port
now loads exploration itself), `offroad START TURNS` counts legs, `turn` and
`sit` compare single turns, `blkturn FROM TO` blockades. `born START TURNS` counts
new task forces, `def FROM TO` lists them turn by turn beside the original's. The save tests want
`MOO3_COMPARE_DIR=C:\Users\c_thi\MOO3_RE\savegames_backup`.

## Not done

* The other open rows of section 9, and all its Screen and Assets rows, which
  need both games on the desktop.
* 9.12, 9.13 and 9.29 wait for cthis's battle play-through (8.1).
