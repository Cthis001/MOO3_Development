# Handoff: how long a planet shows as New (row 7.14), 2027-01-02

## What this thread did

[Plan and figures](../../plans/planet-classifications.md), "Turn 15". No network protocol: nothing a turn does has changed.

* **A planet settled, conquered or revolted 14 turns ago shows as New or Newly Conquered for one turn more**, as in the original.
  The planet screen counted the turns as they are while the next turn is played, one too many. QA saw it at the EOLADI splinter
  colony Cephee II on turn 15: New and Secondary in the original, Core and Green Ring in the port.
* The same on a loaded save and in a game played on. What a turn keeps was right.

## Left, as leads

* **QA: look at Cephee II again on the turn 15 save**, and on turn 16 of a game played on, where both games should say Core.
  The fix was not seen in the game window.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **`GameState::original_turn` is right only while a turn is played.** Between turns, for anything a screen asks, the original's counter
  is one less: the number the screen shows.
