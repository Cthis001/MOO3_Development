# The wheel on the FLEETS list shows at once

Source: visual QA, 2026-12-24, port 5684954, KLACKON turn 200. Row 7.14.

## What is wrong, and why

QA turned the wheel 40 notches over the task force list and saw no change. The list does
move (`Hud::fleets_wheel`): the window is what stands still. Measured on Windows, 1280x800,
40 notches 30 ms apart: nothing new on the screen in 40 s, a full core busy and memory
rising. At 100 ms apart it keeps up. The Planets list shows its end after 10.7 s.

* Every notch laid the whole screen out and sent all its pictures to the graphics card
  (`App::refresh`), 54 ms of work on FLEETS, though only the last is ever seen.
* The window is drawn only once no input waits, and only a draw hands the card what was
  sent. Till then it piles up, and each notch costs more than the last.
* The animated pictures behind the screens ask for the same work every 66 ms
  (`App::turn_models`). Once one takes longer, it is always due.

## Steps

1. `frame.rs`: what the next drawing has to do first, with tests: many changes, one layout;
   many layouts, one upload.
2. `App`: a turn of the wheel and the animations only note that the screen is out of
   date. It is laid out as it is drawn. A click or a key lays it out first, as it goes by
   what is drawn. Every layout keeps its pictures for the draw, which sends the last.
3. Measure again on Windows as QA did it: 40 notches at 30 ms, read off the screen.
4. Row 7.14, `docs/handoffs/fleets-wheel/handoff.md`, PR, merge once Windows and Linux pass.

## Measured after the fix

Windows, 1280x800, read off the screen, time from the last input to the final picture:

| Case | Before | After |
|---|---|---|
| FLEETS, 40 notches 30 ms apart | none in 40 s | there before the last notch |
| FLEETS, 5 notches 30 ms apart | 3.55 s | 0.18 s |
| FLEETS, 40 clicks on the arrow 30 ms apart | none in 12 s | 0.56 s |
| Planets, 40 notches 30 ms apart | 10.7 s | 0.08 s |
