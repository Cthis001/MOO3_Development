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
  builds, its game shows the rule changes of #553, #563 and #566, and no change
  between the builds in between.
* Network play: #566 raised `PROTOCOL` to 23, so 7d02dc3 and c88841e refuse each
  other. That number is the only thing that keeps builds apart, as the build id
  never changes, and #563 changed rules without raising it: 40ec0b2 to be629e3
  and 7d02dc3 all say 22 and fall out of step if they play together. Builds from
  c88841e on refuse all of them.

## For every thread that changes a rule of the turn

Follow "When a rule changes" in
[`docs/decisions/save-format.md`](docs/decisions/save-format.md): raise `PROTOCOL`,
keep the earlier rule in `PastRules`, write a new kept save.

## Left

* Saves of builds before 7d02dc3 (QA's from 6ca425a, say) still stop, mostly at
  their first turn: the rules and the start before #563 are not kept.
* LOAD GAME says only COULD NOT LOAD THAT GAME; that another build made the
  save is told on the console alone.
* Loading takes as long as playing the turns again. Snapshots of the state would
  end both this and the rule trouble, but nothing encodes the state yet.
