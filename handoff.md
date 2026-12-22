# Handoff: the combat screens as the original's (QA row 8.1), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (Pay
Tribute, plan 8.4) is `git show e6fbc93:handoff.md`. Battle strengths and
the battle list (also 8.1, pull request 482) went in at the same time; that
thread's notes, whose open points and gotchas still stand, are
`git show e0a6f61:handoff.md`.

## What this thread did

Branch `claude/project-thread-2kzaez`. Plan:
[`docs/plans/8.1-combat-screens.md`](docs/plans/8.1-combat-screens.md), two
pull requests.

* The scheduler (pull request 481): combats left, star pictures, COMMIT on
  each row, the CEDEALL question, and after a battle the scheduler again
  with the row finished. "Combats per turn" is in the game's settings now
  (save version 9, protocol 11: both ends of a network game need it).
* The battle view (the second): the original's camera, outlines, one health
  bar a group, countdown, damage numbers, end words and command panel. How
  the original does each is in "How a battle is drawn" in
  `docs/reverse-engineering/combat-and-columns.md`.
* The film of a battle has a new event, `Happening::Hurt`, for the numbers.
  It changes no battle, save or state hash.
* For pictures: `--battle-time SECONDS` shows a battle that far in;
  `--click X,Y` in a battle picks or works the panel, and
  `--click X,Y,right` closes it.

## Not done

* Detection: the original hides the health bar of an enemy not yet seen.
* Picking several task forces at once, and the camera following them.
* SYSTEM VIEW for the selected battle stays grey. The bombardment and ground
  versions of the scheduler are not ported.
* Whether the original's "left" counts ships that retreated was not traced.
  The port counts them as left.
* Neither part was played between two machines.

## Checked

* fmt, clippy and the workspace tests pass without the install; the client,
  data and net tests pass with it. With the install, the same six tests of
  `moo3-sim/tests/original.rs` fail as before this work (row 9.55).
* Screenshots on the QA's turn-200 KLACKON save next to its pictures of the
  original: `MOO3_RE/combat81/shots`.
