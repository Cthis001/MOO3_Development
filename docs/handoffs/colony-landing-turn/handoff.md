# Handoff: when a landing founds a colony (row 9.72), 2026-12-29

## What this thread did

[Plan and outcome](../../plans/colony-landing-turn.md). No turn rule changed and no new network protocol was needed.

* QA saw a landing in the port found its colony two turns later, with a second landing line, and one in the original
  at once. Both games follow one rule, and each sequence comes out of the port: the planet is the empire's once a whole unit
  of its people lives there.
* **Port's game:** Eta Serpentis I takes 0.5 a pod. One ship landed on turn 28; a second, a SystemColony ship built on
  turn 29 at Eta Serpentis II, landed on turn 30, which made the unit. The second line is the second ship's.
* **Original's game:** Rosa III takes 0.35 a pod, but three colony ships stood at Rosa and landed together: 1.05. The
  SitRep lists equal lines once. The port, from that very save, does the same on the same turn.
* New test: `a_poor_planet_takes_two_colony_ships`.

## For QA

To compare landings, count the colony ships at the star first (three at Rosa) and look at the planet's class for the race.

## Left

* The original's "task force has been formed and assigned to land" line on turn 28 was not in QA's picture, which shows
  the top of the list only. The original's code posts it for the player (`0x6274c0`); scrolling down that list would show it.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Two landing lines for one planet are two ships.
* QA's `port_AutoSave_T30.moo3save` is from a play without the colony order; the pictures are from another.
* `TurnReport::reports` has a turn's reports, `GameState::reports` is empty after `advance`.
* A `.moo3save` of another build reads its stored state only in that build: `git archive` it and run the probe there
  (`MOO3_RE/colony_land`).
