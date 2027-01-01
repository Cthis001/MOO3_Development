# Plan: the hints still missing or different (9.21)

**Goal:** the controls below show the original's mouse-over hints: the same
words, place and size. Follows [the budget sliders' hints](finance-slider-hints.md).

Display only: no rule of the turn, no `PROTOCOL`. All words come from the
player's own files at run time.

## What is wrong

Set by the game as it runs, missing in the port:

1. Diplomacy: the kinds of a message and the answers to one (`0x432460`, `0x434370`).
2. A Senate bill's vote (`0x438f20`).
3. A planet's specials (`0x4ca660`).
4. The items of `0x514310`, which show words and not a key.

Seen by QA side by side (turn 217 of one save, build 0d6185e2):

5. FLEETS, the ships of a task force: a row shows its design's name; the port nothing.
6. Victory, HISTORY: the list's own hint shows over the tick boxes; the port shows
   a hint for the tick box.
7. Planets, LOCATION: no hint over the map; the port leaves a list hint there.

## Tasks

1. Trace each function: which rect, which key or words, when it is set or taken off.
2. A failing test for each, then the fix.
3. Pictures of the port at 800 by 600, beside QA's for 5 to 7.
4. Record: `ui-layouts.md` "Help text", plan row 9.21,
   `docs/handoffs/remaining-hints/handoff.md`; pull request, merge on Windows and
   Linux green.

## Added while the work went on (QA, planet screen)

8. Resting on the planet's picture and its ring: the original says what the
   picture and the ring are; the port shows nothing.
9. Resting on the square diagram of the Environment panel: the original
   explains the rings and the central dot; the port shows nothing.

Same rules: the text from the original's files at run time, its place and
size, and a test for each.

## What came of it

* 1, 2, 8, 9: as planned. ENVIRONMENT's second map has help of its own, and
  an open side panel takes the help off the planet and its figures.
* 3: the original gives a region's special the help of another, or none. Kept.
* 4 and 5 are one thing: `0x514310` is the row of FLEETS' ship list.
* 6: the tick box does have its own help in the original. QA came straight down
  the list, where the list's own wait was long over. The cause is that each
  control waits for itself; the port had one wait for all.
* 7: the help of the list's rows is now cut where the map begins.
* Found on the way: three boxes in 26 were a line too tall.
