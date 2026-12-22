# Handoff: the shared QA build rebuilt from main at ef6426d, 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (the
battle view's recheck, plan 8.1, whose open points still stand) is
`git show ef6426d:handoff.md`.

## What this thread did

* Rebuilt the shared folder's `target\release`, which the QA on the Linux
  PC runs, from main at `ef6426d` (pull request 484, the battle view
  finished). The build before was `5833bd4` (483). `BUILD_COMMIT.txt`
  there names the commit.
* Brought the shared checkout's `main` up to `ef6426d`.
* No code changed. The release zip was not rebuilt.

## Checked

* `BUILD_COMMIT.txt` shows `ef6426d` with no uncommitted changes, and the
  client, headless and relay exes are from this build (13:45).
* The client loads `Saves\qa_saves_v13\KLACKON_Turn_0200.gam` with the
  install, without `--battle space`, and draws the star map at turn 200.
  The headless exe plays 50 turns.
* TURN opens the scheduler with one battle, Pinell, 11 against 19. Control
  Combat and COMMIT open the battle view: outlines, health bar, command
  panel, and the save's own timer (10:00, and 9:20 after 40 seconds).
* Not seen in those pictures: shots, hits and damage numbers. The battle
  was not played to its end, and no tests were run in this thread.

The route into the battle for a picture, with Master's Notes off in the
settings file (`showMastersNotes=0`):

    moo3-client --mute --no-movies --load KLACKON_Turn_0200.gam --size 800x600 --click 751,10 --click 118,164 --click 718,169 --battle-time 40 --screenshot battle.bmp

## Next

The QA rechecks row 8.1 on the turn-200 KLACKON save, without
`--battle space`: timer, command panel, shots, hits and damage numbers.
