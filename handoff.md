# Handoff: the combat scheduler as the original's (QA row 8.1), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (Pay
Tribute, plan 8.4) is `git show e6fbc93:handoff.md`.

## What this thread did

Branch `claude/project-thread-2kzaez`. Plan:
[`docs/plans/8.1-combat-screens.md`](docs/plans/8.1-combat-screens.md), two
pull requests. This is the first, the scheduler:

* The header counts the combats left to control or watch. That is the game's
  "combats per turn" setting, not a number of battles. It is now in the
  game's settings (save version 9, protocol 11: both ends of a network game
  need this build) and is read from the original's saves.
* Rows have the star's picture, the participation icon, computer players in
  green and COMMIT. They no longer give the outcome away. NEXT PHASE asks
  before ceding open battles.
* After a battle the scheduler comes back with the row finished (ships left
  and brought, badge). The port's own results list, where a click watched a
  battle again, is gone; the original has none.
* A screenshot run's right click (`--click X,Y,right`) closes the battle on
  the screen, so the finished row can be captured.

## Not done

* The battle view: outlines, one health bar a group, countdown, damage
  numbers, the command panel. It is the plan's second pull request.
* SYSTEM VIEW for the selected battle stays grey. The bombardment and ground
  versions of the scheduler are not ported.
* Whether the original's "left" counts ships that retreated was not traced.
  The port counts them as left.
* The strengths (180 ships against 19 at Pinell) are the thread "Fix battle
  strengths and combat counts", not this one.

## Checked

* fmt, clippy and the workspace tests pass without the install; the client,
  data and net tests pass with it. With the install, the same six tests of
  `moo3-sim/tests/original.rs` fail as on main (row 9.55).
* Screenshots on the QA's turn-200 KLACKON save next to its pictures of the
  original: `MOO3_RE/combat81/shots`.
