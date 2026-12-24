# Handoff: the SitRep's links finished (row 8.8), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 3d571bc:handoff.md` (the Finance ledger),
`git show 33fa0da:handoff.md` (SitRep events, links and the High Council,
PR 500), `git show 65d445e:handoff.md` (the Victory screen) and
`git show 201aa30:handoff.md` (the ORION SENATE tab): their "Left" and "For
the next QA" still stand, as do the older ones they name.

## What this thread did

Plan: [`docs/plans/8.8-sitrep-links-finish.md`](docs/plans/8.8-sitrep-links-finish.md);
write-up: `docs/reverse-engineering/sitreps.md`, "Links".

QA asked for underlined names in SitRep lines, from a run on 65d445e. PR 500,
newer than that build, already underlines and follows them. Set against QA's
captures of the original, two things still differed, now fixed on top of it:

* A bill's name is a link only while the bill is proposed or seconded; in a
  failed bill's and an adopted law's report it is plain.
* The underline (and the part that takes a click) runs on under the one
  character after the name: "Onnahee VII.", "Tania III!", "Diplomacy ".

## Left

* Both rules come from the captures, not from a trace of the exe. A name at
  the end of a wrapped line has not been seen in the original.
* The original's underline seems to start a pixel to the right of the name
  for some letters; not settled, left as it is.
* Not compared on screen: the container has no install, so the port's own
  SitRep was not captured with these changes.

## For the next QA

On a build with this change, compare a SitRep that has a pending Diplomacy
line, a finished building and a failed bill.
