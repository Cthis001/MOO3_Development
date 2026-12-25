# Handoff: the combat scheduler waits in a network game (rows 4.8, 8.1), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(SURVEY's most people) is in
[`docs/handoffs/survey-most-people/`](docs/handoffs/survey-most-people/handoff.md):
its "Left" still stands, as do the older handoffs it names.

## What this thread did

Plan and outcome:
[`docs/plans/scheduler-multiplayer.md`](docs/plans/scheduler-multiplayer.md).

* The Combat Scheduler closed by itself because each machine took its person
  as done 3 seconds after the battles' films would have ended. Now a battle
  starts when everyone in it has committed, and no time runs out, as in the
  original (`moo3_net::battles`, the host's `Table`).
* Everyone goes through space combat, bombardment and ground combat together.
  A player with nothing to do sees the "Resolving Remaining ..." panel.
* Both people's missions count. The host's SCHEDULER TIME LENGTH goes for all.
* `PROTOCOL` is 37 and the save's `VERSION` 21 (`Settings::scheduler`). No turn
  rule changed, so older saves load and `PastRules` has nothing new.

## Left

* Not tested with real clients: two people on one side, a battle only one of
  the two people is in, bombardment and ground phases with two people, the
  clock running out while the other is in a battle, a player leaving while the
  other waits (automated test only).
* Not ported: "WAITING ON OTHER COMBATS" (`SCHDEPEN`), and the scheduler coming
  back over the panel to show a battle resolved after CEDE ALL.
* Chat sent while battles are chosen goes out at once, but a machine shows the
  lines it hears only after the turn.
* In a one-player game with a turn time limit, the next turn's clock runs while
  the scheduler is up. In a network game it no longer does.
* Long lines in the MULTI-PLAYER SETUP chat box run out past its right edge.
* For QA: repeat sections 176 to 178 of copy B on this build.
