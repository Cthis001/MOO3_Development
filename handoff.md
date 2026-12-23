# Handoff: section 9 discovery, first batch, 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (SitRep
messages) is `git show d0218be:handoff.md`.

## What this thread did

Branch `claude/project-thread-lky2vw`. Compared the original with the port from
row 9.2 on, on the Windows PC. No game code changed.

* Plan: [`docs/plans/9-discovery.md`](docs/plans/9-discovery.md).
* Evidence: [`docs/parity/verification-9.md`](docs/parity/verification-9.md).
* Rows 9.2, 9.3, 9.4, 9.6, 9.10, 9.11, 9.35, 9.36 and 9.38 updated.
* New rows 9.60, 9.61 and 9.62.

## What matters most

1. **9.61**: computer fleets travel off the lanes and crawl. The original's
   never do. It happens in new games too, and it likely distorts settling,
   war and money, so fix it before tuning 9.3 or 9.4.
2. **9.60 and 9.62**: a loaded original save forgets explored stars, and a
   breakaway empire in it is taken for a person's. Fix both before trusting a
   comparison that plays on from a loaded save.

## How to measure again

The probes are in `C:\Users\c_thi\MOO3_RE\disc9\probe` (outside the repo; their
paths point at this thread's worktree, so change `Cargo.toml` if it is gone).
`census START TURNS` compares totals after a long run, `offroad START TURNS`
counts legs, `turn` and `sit` compare single turns. Once 9.60 is fixed, drop
their own exploration patch.

## Not done

* The other open rows of section 9, and all its Screen and Assets rows, which
  need both games on the desktop.
* 9.12, 9.13 and 9.29 wait for cthis's battle play-through (8.1).
