# The star map's place, and presses and drags on it (row 7.14)

QA (build ff0380a, both games at 800x600) found the port's map a few pixels
off, by another amount in each save, and presses that act only as a click.

## What the original does

Read in the program and measured in the running game (its own memory, KLACKON
turn 200 and HUMAN turn 1).

1. **Place.** Going to a star (`0x570a70`: a game's opening, `h`, `s`, the
   Planets list's LOCATION) centres the map on the star's place with its
   fraction cut off: Voross at (43.742, 10.565) gives (43, 10), Unuk at
   (-4.341, 67.891) gives (-4, 67). So the star is up to 6 pixels from the
   middle at 6 pixels a parsec, away from the galaxy's middle. Going to a ship
   picture (`f`, `0x570ea0`) uses its exact place.
2. **Presses.** `0x567c00` acts as the left button goes down: a star's panel,
   the fleet panel, a send, closing both on empty space, and the system screen
   on the second press. Letting go only sends a ship picture held since the
   press to the star under the pointer. Names and lanes take no press: only the
   distance to a star or a ship picture counts, under 16 pixels.
3. **Farthest zoom.** 1 pixel a parsec, in both games. QA's original took 13
   notches to get there, on this PC 23, the port 20: a notch hangs on the
   frame rate. No limit to change.
4. **Right drag.** 0.03 x `MapScrollingSpeed` x the fourth root of the zoom as
   far as the pointer: 2.35 times at the closest zoom. By whole steps a
   picture; what is over is lost, so a slow drag does nothing.
5. **Where the map stops.** The box round the stars, cut to whole parsecs, is
   held against the middle's place with its sign turned: the box is mirrored.

## Steps

1. `camera.rs`: `look_at_star`, a mirrored `keep_in`, `drag`; tests with the
   measured figures.
2. `main.rs`: every way to a star goes through `look_at_star`; one
   `Hud::press_map` for the window and `--click`; the release only drops a
   held ship picture; tests.
3. Compare star places with the original's memory, and pictures, at 800x600
   and 1280x800; press and drag in a running window.
4. Write-up, original bug, plan row, handoff; checks; PR; merge after 702, 707
   and 708.
