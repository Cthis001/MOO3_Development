# A notch of the wheel goes as far as the original's (row 7.14)

QA, KLACKON turn 200, Voross III's REGIONS AND STRUCTURES, build 63dc8ac: one
notch is about 5 rows in the original, three about 17, six reach REGION 4.
In the port six are about 8 rows, as six clicks on the arrow. The arrows are
right.

## What the original does (read from the program)

* `0x706c10`, the bar of every list that scrolls by pixels: a notch moves the
  thumb 5 pixels **times `0x6ed930`**, which gives back `MouseWheelSensitivity`
  of `Moo3Prefs.ini` (`0x41dc40` reads it, 4 when missing; `0x4c5272` hands it
  to `0x6ed920` as one byte, with no limit; the readme says 1 to 10). So 20
  pixels as shipped, four clicks on the arrow. The earlier trace left the
  factor out. Voross III: 2,263 pixels in 276, 216 for the thumb to go, so 184
  pixels a notch: six rows of 30, and 18 for three notches.
* Only the sign of the turn counts, once a frame (as traced before).
* `0x7075a0`, the bar of a list of whole lines (Planets, FLEETS, Combat
  Scheduler, End Game): one line, whatever the setting. It calls `0x6ed930`
  and drops the answer.
* An open drop-down's bar is the pixel one (`0x6fedc0` makes it with
  `0x706750`), without arrows: 20 pixels of its thumb too.
* The bar asks only whether the pointer is in its list's box, so every list
  with one takes the wheel.

## Steps

1. `Options::wheel` (`MouseWheelSensitivity`, 4), kept in `Settings.ini`.
2. The window's wheel event gives pixel lists the notch times the setting, as
   so many clicks on the arrow, and lists of lines the notch alone. The map's
   zoom takes the setting too (it had 4 written in).
3. An open drop-down: its thumb goes 5 pixels times that; the lines follow.
4. The wheel over what had none: the Technology panes and matrix, the
   encyclopedia, Master's notes, the new game's blurb, and the galaxy map's
   fleet panel and the network games list, whose bars are the same kind.
5. Tests for each; a check in the running client on Voross III.
6. `ui-layouts.md`, row 7.14, `handoff.md`; PR; merge once Windows and Linux
   pass.
