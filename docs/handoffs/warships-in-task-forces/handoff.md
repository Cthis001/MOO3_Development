# Handoff: computer empires' warships in task forces (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/warships-in-task-forces.md); write-up "Scouting" and "Antaran expeditions" in
[ai.md](../../reverse-engineering/ai.md). Three turn rules, `PROTOCOL` 118:

* **The New Orions stay at home.** The port had them send warships exploring from turn 2, which shot the computers' scouts, and Antaran
  expeditions from turn 1. The original leaves empire 0 out of both, and of settling (`PastRules::orions_explore`).
* **Computers' scouts go through wormholes** to a star they do not know, and come out the same turn (`PastRules::wormholes_unscouted`).
* In 48 new games of the port against 13 of the original, task forces and the warships in them now agree within chance at every turn looked at
  (turn 80: 2.4 against 2.8 task forces, 15.3 against 15.8 warships an empire).

## For QA

Nothing to click. It takes no new game to see: in a game carried on, computers' scouts turn up at the far end of wormholes, and the New Orions'
scouts go home.

## Left

* **Computers hold about a tenth fewer planets in new games from turn 100 on** (11.7 against 12.9 an empire). They agree up to turn 80.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* New games against new games hide a small steady fault. Play the original's turn-1 saves on and compare each game with itself
  (`warship_compare.rs`, `played_on`), then single turns.
* A task force's number is not the same in two saves of the original: match by owner, name and mission.
* `real_computer_empires_send_expeditions` passed on an expedition of the New Orions, which was the fault itself. Check whose it is.
