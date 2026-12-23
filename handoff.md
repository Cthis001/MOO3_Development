# Handoff: SitRep messages as the original's (part of row 8.8), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
planet screen) is `git show 41bae9a:handoff.md`.

## What this thread did

Branch `claude/project-thread-7himhn`. Plan:
[`docs/plans/8.8-sitrep-lines.md`](docs/plans/8.8-sitrep-lines.md). Findings:
`docs/reverse-engineering/sitreps.md`.

* A battle for a planet names the planet and says who attacked. The planet
  comes from the turn report's schedule; `battle.rs` was not touched.
* A bill about an empire uses its title string ("Diplomatic Isolation for
  Trghugu"), in the SitRep and the senate panels.
* New reports: projects in sight, available, complete and overrun; every step
  of a spy's life; each finished queue item.
* Spies have the original's names, in the SitRep and the spy list.
* The string reader splits the four shipped lines that hold two strings.
* `gam_dump --turn` prints the reports as the client words them.

## What the comparison showed

* Honeycomb Warehousing available, Institutional Checks and Balances visible,
  Economics & Business level 19 and the bill line match the original's turn 201.
* The unrest line was the same event in another state, not a missing one.
  `gam_dump` gives Tarsin III the state the original has.
* Which spies, buildings and planets appear differs: each game rolls its own
  dice. The original attacked Pinell V; the client, ceding control,
  Pinell VI, and `gam_dump` (no person choosing) Pinell IV.
* The casualties (100 percent against 91) come from the battle itself (one
  ship survived), so they belong to row 8.1, which is on hold.

## Not done

* The rest of row 8.8: leaders, Antarans, message `0x2f`, `LeaderStats`.
* A battle the missions called off tells nothing; the original was not checked.

## Checked

* fmt, clippy and the workspace tests pass without the install. With it, the
  same six tests of `moo3-sim/tests/original.rs` fail as before (row 9.55).
* 120 turns with the install's rules end in the same state hash as the build
  before this branch; two copies and four machines agree.
* The client's own SitRep was looked at after ceding turn 201's battles.
* The original was not run here; its lines are the QA notes'.
