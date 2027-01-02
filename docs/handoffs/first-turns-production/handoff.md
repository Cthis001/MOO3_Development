# Handoff: production in the first turns (row 7.4), 2027-01-01

## What this thread did

[Plan and figures](../../plans/first-turns-production.md). No rule and no code changed; protocol 165 was not used.

* **QA's turn 1 and 2 figures at Ursula IV are chance.** The viceroy queues the home planet's first area by dice as the turn opens, also on a
  loaded save. A mine gives 50 production points and 75 research points, a Government or Military area 86 and 23. Each area is drawn
  as often in the original (630 computer empires on turn 1).
* **Ssla III's jump on turn 81 is chance too, by another cause:** a forced labourer came to its Industry area, and one to a farm of Ssla VII.
* **The player's home planet was in doubt and is not any more.** In 104 new games the original's first pick looked a little too odd (2% by
  chance). The original's own dice, rolled from the seeds in each turn 1 save over the port's weights, give its pick in all 104.
* The original draws it as the turn opens, not when the game is made, so the same save opens with the same area each time it is loaded.
* 99 turns played from the original's saves, each with 30 to 230 dice: every planet figure is among the dice or has a cause that is dice.

## Left, as leads

* The port could take its dice from the original's own generator for a loaded turn 1 save, and would then queue the very area the original does.
  Only worth it if loaded saves are to open alike in both games; later in a turn the two roll differently.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **The original's dice can settle a doubt that more of the port's dice cannot.** `exact.py` in `MOO3_RE/first_turns` does it: the player's
  stream is entry 1 of the table made from the save's seeds, the goals stand in the order of their tags read as little-endian numbers.
* **A planet's figures on one turn say little.** Look first at what its improvement queue holds and at the labourers in its areas, in both games.
* Change the dice before a loaded turn opens, not after: the queues are filled while the save loads.
* A tax rate one turn on is the next turn's: the port has opened it, the original's autosave has not.
* A fall in test tubes with nothing else changed was a random event, not the leader who left on the same turn.
