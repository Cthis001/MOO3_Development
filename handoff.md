# Handoff: colony and outpost target lists (row 8.10), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before is
`git show 940d67d:handoff.md` (the Planets tab's filters and buttons); what it
and the ones it names list as left, next or for the next QA still stands,
except its first two leftovers, which are done here.

## What this thread did

Plan: [`docs/plans/colony-outpost-targets.md`](docs/plans/colony-outpost-targets.md).
Rules: [`ai.md`](docs/reverse-engineering/ai.md), "Colony and outpost targets";
[`ui-layouts.md`](docs/reverse-engineering/ui-layouts.md), "What shows a pick".
All of it was read in the original's code; none was watched in play.

* Send Colony Ship and Send Outpost Ship put a planet on the empire's list or
  take it off (`Command::SetColonyTarget`, `SetOutpostTarget`, tags 126, 127).
  At the start of each turn the military sends free ships to listed planets
  (`moo3_sim::targets`, `ai::send_settlers`), with the Colonization policy on
  or off.
* The lists are read from the original's saves. Save version 18, network
  protocol 20. Games with empty lists hash as before.
* The Planets tab shows picks: the button pressed and a mark on the line, for
  migration too. The star system screen's SEND COLONY and SEND OUTPOST use the
  same lists, or send the picked ship.
* Original faults kept: rows 146 to 148 of `docs/original-bugs.md`. Row 149 is
  not kept, because it would differ between machines.

## Left

* The star system screen cannot call a task force back from a planet.
* The pressed button's words do not move 2 right and 2 down.
* An idle task force that still has stars on its route is left alone; what the
  original does there is not traced.

## For the next QA

Nothing was looked at on screen. In both games: list a free planet with no
colony ship, end turns until one is built, and see it go; list one for an
outpost; take one off while its ship is under way (it should go on); and
compare the marks and pressed buttons.
