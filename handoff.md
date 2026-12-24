# Handoff: a second QA copy of the original (Linux QA PC), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 345925b:handoff.md` (Planets list figures and gifts, 9.65); its "Left" and
"For the next QA" still stand, as do the older ones it names.

## What this thread did

Plan and outcome: [`docs/plans/qa-second-copy.md`](docs/plans/qa-second-copy.md).
Tools and documents only; no game code changed.

* Copy B of the original and of the port is ready on the Linux QA PC, on its own
  invisible screens. Commands: [`tools/re/qa-copies.md`](tools/re/qa-copies.md).
* Copy A (`~/.wine-moo3`, the desktop) is as it was.

## For the next QA

* Two QA threads can work at once: one on copy A with `hc.sh`, one on copy B with
  `qa_copy.sh`. Give each its own rows and its own folder for pictures.
* Seen on the way, NEWGAME T2 to turn 3 (main5 build): the original's SitRep has the
  leader offer (Othusi of Meditation) and "Sir, we've been contacted by other
  Empires. You can respond through the Diplomacy Screen."; the port has no leader line
  (known) and says "You have pending Diplomacy messages." instead.

## Left

* Judge the port's blending and speed on the desktop only: copy B draws on the processor.
