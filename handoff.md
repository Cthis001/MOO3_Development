# Handoff: the Finance ledger and the top bar's figures (row 7.14), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 33fa0da:handoff.md` (SitRep events, links and the
High Council), `git show 65d445e:handoff.md` (the Victory screen),
`git show 201aa30:handoff.md` (the ORION SENATE tab),
`git show 8a1ec29:handoff.md` (QA round 15 screens) and
`git show 6dbbf4b:handoff.md` (SHIP TASK FORCE finished, the star panel):
their "Left" and "For the next QA" still stand, as do the older ones they
name.

## What this thread did

Plan: [`docs/plans/finance-ledger-look.md`](docs/plans/finance-ledger-look.md);
write-up: `docs/reverse-engineering/ui-layouts.md`, "How the ledger is
drawn", "The short number writer" and the top bar's section.

* `moo3_client::amounts` has the original's two number writers: `grouped`
  (`1,857,562`) and `short` (`1.9M`).
* `moo3_client::ledger` draws the LEDGER tab's rows from the layout's own
  template: black 14 point, figures right-aligned with ` AU`, income rows
  30 apart and expenses 23, the totals set apart.
* The top bar writes every figure short. The treasury is white at 0, and
  the estimate follows the treasury's real width.
* No amount changed, and nothing in the sim. Bug 123 recorded.

## Left

* The top bar's research shows no estimate; the original adds one in
  brackets (`0x6774c0`, not ported). The treasury does not flash in deep
  debt.
* The original's totals count lines below 0 that it leaves out; the port's
  do not.
* The budget tab's commas, and the short figures on the system screen's
  economics panel and the planets list, still differ
  (`amounts::grouped` and `short` are ready for them).
* On a loaded save the ledger's beginning balance is 0 until a turn is
  played: the "planet AU figures" work has the last ledger from the save.
* `tests/original.rs`: nine tests fail with the install as it is, on main too.
  They expect the turn-1 game's autosaves, and `AutoSaveHistory` now holds a
  KLACKON game at turns 196 to 200.

## For the next QA

Compare the LEDGER tab and the top bar in both games at turns 200 and 201 of
the KLACKON game, and the top bar of a small empire (figures below 1,000 are
whole; a lone digit has a space before it).
