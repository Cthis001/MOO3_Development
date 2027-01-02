# Handoff: the galaxy map in 1.3 (row 10.40), 2027-01-02

## What this thread did

[Plan](../../plans/galaxy-map-1.3.md). The client only: no protocol number, no `PastRules` entry, no new kept save. A game of the original's keeps
all of it as it was. Bugs 199, 202, 203, 204 and "A new task force is not on the star map":

* **Where the map stops** (`Camera::keep_on_stars`, `App::keep_map`): at the outermost star on every side, and a star always shows between
  the menu bar and the tabs, also after zooming, turning, tilting and a new window size.
* **A star is in the very middle** when the map goes to it (`Camera::look_at_star`).
* **A drag counts every pixel**, both ways alike, to the moment the button is let go (`Camera::drag`, `App::drag_on`).
* **A new task force** is on the map, in the fleet panel open at its star and on the `f` key at once (`Hud::list_new_fleets`), and can be
  sent the same turn. In the original's version `b` allows the same orders already, and their numbers are each player's own until the turn
  is played (`Made`, PR 569), so every machine of a network game sends the same force.

## Choices made

* The map still goes 2.35 times as far as the pointer at the closest zoom and `MapScrollingSpeed` 50. Bug 204 is the lost steps, not the speed.
* In the open fleet panel a new task force is not picked, so a click on a star sends what the player had picked. A panel opened anew picks all.

## Checked

Unit tests in both versions. The window itself was driven on a virtual screen without the original's files (stars only): 60 pixels dragged
one at a time move the map 141 and one quick drag back brings it home, where the original's version stays and then jumps; corners, zooming
out and in again keep stars in view. The ship pictures were not seen: that needs the original's files.

## QA, in a new 1.3 game and the same in an Original game

1. As the game opens, and after `h`: 1.3 has the home star in the very middle of the window; Original up to 6 pixels beside it (in the 800 x 600 picture).
2. Hold the right button and move slowly, a pixel at a time, 60 pixels right: 1.3 goes along at once; Original hardly moves. Then 60 up: the
   same distance in 1.3.
3. One very fast drag across the window: 1.3 goes the way of the pointer; Original can go back.
4. At the closest zoom, drag, hold the pointer at the window's edge, and hold the arrow keys, toward all four corners: 1.3 always shows at
   least one star, and the last star on each side can be brought to the middle. Original can go all black (KLACKON turn 200: three corners).
   Zoom out in the middle of a gap and in again: still a star in 1.3.
5. SHIPYARDS, put a task force together, ACCEPT, close the screen: in 1.3 its ship picture is on the map without `b` or END TURN. Click it,
   click a star: the route shows. END TURN: it is under way. In Original it shows only after `b` or END TURN.
6. The same with the fleet panel open at that star before SHIPYARDS: the new one is a line in it, not picked.
7. Two players over a network in 1.3: both put one together and send it the same turn. Each sees their own leave, with no desync.

## Left, as leads

* On a tilted map the star gone to is off the middle by its height above the plane, in both versions.
* A star's box that is open keeps its count of ships until it is opened again, in both versions.
* A gap with no star wider than the view (133 parsecs at the closest zoom) can't be crossed there in 1.3: zoom out, or go round it.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* `App::on_map` is false without the original's files, so a window in the cloud takes no drag unless that is changed for the test.
