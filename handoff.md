# Handoff: saves from the build before load again (row 7.1), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
structure chart) is `git show d1347ad:handoff.md`: its "To make it again" and
"Left" still stand, and so do the older handoffs it names.

## What this thread did

Plan and cause: [`docs/plans/saves-across-builds.md`](docs/plans/saves-across-builds.md).

* QA: c88841e could not load a save of 7d02dc3. The layout had not changed. A
  save is played again on load, and #566 changed a rule of the turn.
* `moo3_sim::PastRules` keeps the rule as it was, and a replay tries it on a turn
  that comes out different. Saves of 7d02dc3 and c88841e load, and games
  carried on from one build to the next.
* `crates/moo3-net/tests/saves.rs` with a save written by each of the two
  builds. It fails when a rule or the layout changes unannounced; run on older
  builds, its game also shows the rule change of #553.
* Network play was safe: #566 raised `PROTOCOL` to 23, so the two builds refuse
  each other. That number is the only thing that keeps builds apart, as the build
  id never changes.

## For every thread that changes a rule of the turn

Follow "When a rule changes" in
[`docs/decisions/save-format.md`](docs/decisions/save-format.md): raise `PROTOCOL`,
keep the earlier rule in `PastRules`, write a new kept save.

## Left

* Saves of builds before 40ec0b2 (protocol 21 and older) still stop at the first
  turn an older rule decides.
* LOAD GAME says only COULD NOT LOAD THAT GAME; that another build made the
  save is told on the console alone.
* Loading takes as long as playing the turns again. Snapshots of the state would
  end both this and the rule trouble, but nothing encodes the state yet.
