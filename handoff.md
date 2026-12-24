# Handoff: the home battle that seemed to come back (row 8.1), 2026-12-24

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show e79e711:handoff.md` (military grants),
`git show 0cf7f1a:handoff.md` (the Orion Senate over turns),
`git show 1beb248:handoff.md` (SitRep links),
`git show 3d571bc:handoff.md` (the Finance ledger),
`git show 33fa0da:handoff.md` (SitRep events, links and the High
Council), `git show 65d445e:handoff.md` (the Victory screen) and
`git show 201aa30:handoff.md` (the ORION SENATE tab): their "Left" and "For
the next QA" still stand, as do the older ones they name.

## What this thread did

Plan and outcome:
[`docs/plans/8.1-home-combat-recurs.md`](docs/plans/8.1-home-combat-recurs.md).
Documents only; no code changed.

* QA had seen the same enemy in the original's combat scheduler every turn
  from 26 to 35, and once in the port. It was one screen pictured again and
  again: END TURN does nothing while the scheduler is open. Replayed with
  CEDE ALL, the original's battle does not come back either.

## Left, for when the battle work (8.1) is taken up again

* **Scouts get away in the original; the port's was destroyed.** In the
  original's autosaves both scouts that met our home fleet (7 ships against
  1) retreated. In the port's run the one scout (6 against 1) was shot down.
  Retreats are rolled, so three battles prove nothing. Measure it: play the
  original's saves of turns 30 and 35 (project files
  `recur81_AutoSave_00030.gam`, `_00035.gam`) in the port under many seeds
  and count how often the scout gets away.
* Three differences read in the exe while looking, none known to show in
  play and none checked a second time:
  * choosing missions clears the target of a scout exploring that star
    (`0x49bf50`); the port skips it;
  * the draw between attacking and holding squares its weights in the
    original, not in the port;
  * the original removes a task force whose last ship is destroyed; the port
    keeps it, empty.

## For QA

On the original's scheduler press CEDE ALL (or COMMIT) before END TURN, and
check that the turn number went up between two pictures.
