# Handoff: military grants build (row 5.8), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoffs
before are `git show 0cf7f1a:handoff.md` (the Orion Senate over turns),
`git show 1beb248:handoff.md` (SitRep links),
`git show 3d571bc:handoff.md` (the Finance ledger),
`git show 33fa0da:handoff.md` (SitRep events, links and the High
Council), `git show 65d445e:handoff.md` (the Victory screen) and
`git show 201aa30:handoff.md` (the ORION SENATE tab): their "Left" and "For
the next QA" still stand, as do the older ones they name.

## What this thread did

The question was why the original finished a `SystemColony` ship on turn 27
of a save where the port had none by turn 51. Plan:
[`docs/plans/5.8-system-colony-ship.md`](docs/plans/5.8-system-colony-ship.md).

* The order rule was right. Military queues were about a tenth too slow:
  the port paid the military grants (budget item 1) and bought nothing.
* `0x633990` is ported (`crates/moo3-sim/src/military_grants.rs`), for a
  person's empire too. Money it cannot use goes back into the treasury.
  Write-up: `economy-turn.md`, "Military grants"; the ship counts before and
  after are in `ai.md`, "How often system colony ships come".
* Build points against the autosaves went from 0.79 to 0.92 of the
  original's to 0.99 to 1.04. `driver.sh compare` moved by a few matches
  only (gross 120 to 123, taxes in 137 to 138 of 654; none fell overall).
* Bugs 128 and 129 recorded. No golden hash moved: those games have no
  rules loaded. Games with the install's rules do play out differently.

## Left

* The person's empire builds 2 to 4% more than the original in the long
  autosave run. Not looked into; its queues there also hold the person's own
  orders, which the compare does not replay.
* In the other pair of saves (`qa_saves_v13`, turn 1) the original put 13
  and 6 points into the person's Colony Ship and the port 5 and 5.
* The original's turn 27 is one game. The port now does that in 20 of 300.
* `tests/original.rs`: the same nine tests fail with the install as it is,
  on main too (`git show 65d445e:handoff.md` says why).

## For the next QA

From the turn-2 save, END TURN only: the first colony ship should come on
turn 13 or 14 and the second mostly by turn 19, as in the original.
