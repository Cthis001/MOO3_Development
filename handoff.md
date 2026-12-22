# Handoff: the shared QA build rebuilt from main, 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
combat screens, plan 8.1, whose open points still stand) is
`git show 5833bd4:handoff.md`.

## What this thread did

* Rebuilt the shared folder's `target\release`, which the QA on the Linux
  PC runs, from main at `5833bd4` (pull request 483). It now has pull
  requests 481, 482 and 483; the build before was `e6fbc93` (480).
  `BUILD_COMMIT.txt` there names the commit.
* Brought the shared checkout's `main` up to `5833bd4`; it was 11 commits
  behind.
* No code changed. The release zip was not rebuilt.

## Checked

* `BUILD_COMMIT.txt` shows `5833bd4` with no uncommitted changes, and the
  client, headless and relay exes are from this build (13:01).
* The client loads `Saves\qa_saves_v13\KLACKON_Turn_0200.gam` with the
  install and without `--battle space`: the star map draws at turn 200,
  with the Master's Notes box open over it. The headless exe plays 50 turns.
* No battle was opened and no tests were run in this thread.

## Next

The QA rechecks row 8.1 on the turn-200 KLACKON save, without
`--battle space`: press TURN, and the next turn should have the one battle
at Pinell.
