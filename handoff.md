# Handoff: SitRep events, links and the High Council (row 8.8), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 65d445e:handoff.md` (the Victory screen),
`git show 201aa30:handoff.md` (the ORION SENATE tab) and
`git show 8a1ec29:handoff.md` (QA round 15 screens): their "Left" and "For
the next QA" still stand, as do the older ones they name.

## What this thread did

Plan: [`docs/plans/8.8-sitrep-events.md`](docs/plans/8.8-sitrep-events.md);
write-ups: `docs/reverse-engineering/leaders.md` ("Entourage", "Names") and
`sitreps.md` ("Links").

* An empire is told of a leader it hires (`EntourageLeader`) and of one who
  dies (`LeaderDied`). The hiring itself was right; no dice changed.
* Hired leaders have a generated name of their race (`leaders::christen`,
  on a stream of its own, not hashed), not their row's heading ("Evon 4").
* The LEADERS tab lists the High Council and the picked leader's portrait,
  bonuses and description. It always said the council was empty.
* Names in a SitRep report are underlined links; `Hud::follow` opens what
  they name. A bill opens the ORION SENATE tab's vote panel.
* The star display behind the SitRep is darkened, as the original's is, so
  the stat icons no longer show over the title.
* The Combat Scheduler hides the Combat Action buttons with no mission.

**"Lost contact" is not a missing rule:** it follows from a senate seat
lost. The port does it, 5 turns after a bill for total war, in 12 of 200
games.

## Left

* DISMISS SELECTED LEADER does nothing: it needs an order in the sim
  (`0x4440e0`, `0x443ae0`), and the marked leader's tile and button text.
* After a click on a technology's link, SELECTED ITEM INFORMATION was blank
  for Sub-Light Drives. Not checked whether the matrix does so without the
  link.
* `tests/original.rs`: nine tests fail with the install as it is, on main
  too (see the handoff before).

## For the next QA

Compare the LEADERS tab with a leader hired: the original was not run for
it, so the port follows the code alone.
