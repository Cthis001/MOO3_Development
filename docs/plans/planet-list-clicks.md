# Plan: clicks on planets as the original's (row 7.14)

QA (main47, the KLACKON turn-200 save): in the Planets list a single click on
the picked line of an own planet opened it; in the original only a double
click does.

1. Read the original's click handlers for the list's lines and for the planets
   of the star system screen.
2. The list: a click picks, a double click on an own planet opens it.
   With LOCATION showing it goes to the planet's star on the map.
3. The star system screen: take away what the original does not do (a second
   click on a picked planet settled it or landed troops).
4. Tests, then both screens in the running game on the Windows PC.
5. `ui-layouts.md`, the handoff, merge on green Windows and Linux.

## A second round: a double click lost on a slow computer

QA (65ed096, a slower Linux PC) double clicked lines with LOCATION showing and only
picked them. The port timed the two presses when it saw them; a picture that takes
over half a second to lay out and draw between them made two single clicks of them.
LOCATION is worst, as its turning marker has the whole screen laid out every 66 ms.

1. Show it on the fast PC with a delay in the layout (done: 6 of 6 lost).
2. Count a press from the earliest it can have come (`double_click.rs`). Tried: the
   double clicks held, but with the program always busy most slow clicks became double
   ones. So Windows' own time of each press goes first (`moo3-press-time`, the one crate
   with an `unsafe` call), and this is only for systems without one.
3. The same delay in a live window: double clicks hold, slow single ones stay single.
