# Handoff: Pay Tribute in Gift and Exchange Items (QA row 8.4), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
diplomacy exchange screens, plan 9.18) is `git show 15e51f6:handoff.md`; its
open points and gotchas still stand.

## What this thread did

Branch `claude/project-thread-m3ctjn`, one pull request, not merged (merging
needs cthis's yes). Plan:
[`docs/plans/8.4-saved-power-places.md`](docs/plans/8.4-saved-power-places.md).

* QA saw Pay Tribute in the player's column where the original's was empty.
  The rule (`0x5babd0`) was ported right. The places in the power ranking it
  reads were wrong: loading a save worked them out again with a formula that
  lacks terms, instead of taking the newest entry of the save's power graph.
* `Events::keep_history` now takes that entry's power and places. A save
  without any still has them worked out.
* On QA's save (Human against QX-214-ZEID) the saved places are 7 and 4, too
  close for tribute with ten empires, so both Gift lists are empty.
* The original does offer Pay Tribute to an empire placed far enough above.
  In that same save QA saw it in the original for Vasta (place 2, with Spinal
  Mount) and the New Orions (place 1), and nothing for QX-214-ZEID. The port's
  Gift lists match all three.

## Not done

* The formula's missing terms (row 9.35). Once a turn is played the port's
  own places are used again, and Pay Tribute can be listed for the wrong
  empire. A game started in the port has the same fault from turn 1.
* The ambassador's words (row 9.58).
* Gift toward Elishos in QA's save has the right two rows, but "Impose
  Sanctions: QX-214-ZEID" wraps in the port and not in the original. The
  row's width (150) is the layout's; the port draws the condensed font about
  5% too wide. That touches every screen, so it is its own row (9.59).

## The QA build

Main `15e51f6` (PR 479) was built into the main checkout's `target\release`
on 2026-12-22 08:19 local. It does not have this fix. It was built from a
worktree with `CARGO_TARGET_DIR`, so the main checkout's own files are still
at `9185f13`; `BUILD_COMMIT.txt` says what the exes are.

## Checked

* `cargo fmt`, clippy and the workspace tests pass. A new game's state hash
  (seed 7, 50 turns) is the same as main's.
* With the install, the same six tests of `moo3-sim/tests/original.rs` fail
  with and without the fix (row 9.55).
* One turn against the autosaves (`longrun`): total differences move by 2% or
  less either way.

## Next

After the merge: a new QA build, then QA goes on with row 8.4 (treaties,
punishments).
