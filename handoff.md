# Handoff: research shares stay at 100 percent (row 7.14), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show d37e99c:handoff.md`. What it and the ones it names list as left, next
or for the next QA still stands.

## What this thread did

Plan: [`docs/plans/research-shares.md`](docs/plans/research-shares.md). Rules:
[`research.md`](docs/reverse-engineering/research.md), "The RESEARCH tab's
sliders".

An arrow moves a school's share one point (it was five), and the others make
room at once: the first in the list that is not locked and not at 0 gives.
Held, it goes on after a second. The orders go out as the screen closes or the
turn ends, all six, as the original's.

## Left

* The lock button does nothing. The original writes the lock without an order,
  so the port needs an order of its own for network games (a protocol change).
  Locks in original saves are kept and respected.
* The thumb cannot be dragged, and a press on the track does nothing.
* The arrows do nothing without research points, but are not drawn greyed.
* A held arrow steps every 33 ms; the original's is a point a frame, and its
  frame rate was not measured.

## For the next QA

* In the original: press up on Social Sciences five times, close the screen,
  open it again. By its code the shares differ from those shown before closing
  (original-bugs.md, row 144). The port does this; nobody has seen it in the
  original.
