# Handoff: the original-save tests (row 9.92), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show d37e99c2:handoff.md`; what it and the older ones it names list
as next still stands.

## What this thread did

Plan, causes and outcome: [`docs/plans/original-save-tests.md`](docs/plans/original-save-tests.md).

* The tests in `crates/moo3-sim/tests/original.rs` that failed on real saves were
  sorted into wrong tests and wrong rules. Five rules were wrong and are fixed: ground
  units' waits and training, limits on planets nobody owns, the ownership check (now after
  migration), the people aboard ships, and a planet's own specials on the turn a colony lands.
* These change every game: games go differently from earlier builds, and saves of the port
  made by them stop with "another build or other rules", as after any rule change.

## Left

* The plan's "Not explained" list: natives at star 17 planet 3, star 111 planet 1, star 134
  planet 2, minerals on the turn a planet gains an area (the test leaves those out), and the split of the computers' budgets between grants and military.
* Not seen on screen: a disbanded force's units are free after three turns, though the report
  says 5 (original bug 144). A colony may now hold natives brought by the ship that settled it.

## How to run them

On cthis's PC, `C:\Users\c_thi\MOO3_RE\savetests` has the sets of saves (`sets`) and
`run.sh`. `MOO3_INSTALL_DIR` is the install, `MOO3_COMPARE_DIR` one set; then
`cargo test -p moo3-sim --test original --release -- --nocapture`. A single save compares
no turns, so use consecutive ones. The turn-200 save must keep its name,
`KLACKON  Turn 0200.gam`, or two checks skip.
