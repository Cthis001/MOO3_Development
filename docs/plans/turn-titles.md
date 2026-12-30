# The titles while a turn is worked out (7.14, 2026-12-29)

**Goal.** From END TURN to the map the port shows the original's titles, in
its order, in no more time than its turn takes now. Drawing only: no turn
rule, no message, no protocol number.

## What the original does

Traced in [ui-layouts.md](../reverse-engineering/ui-layouts.md), "The titles
of a turn", and filmed twice (QA's T1 and T100 on the Linux PC, KLACKON T200
on this one).

## Steps

1. `turn_titles.rs`: which title shows, by the time since END TURN and the
   time left, with tests.
2. `Hud`: draw it (`WaitBase`, `WaitPlyr`, the scheduler's `waiting`), and
   take the panel down when its time is up.
3. "Resolving Remaining ..." pulses, as its layout says.
4. Film the port's window; set each title beside the original's picture.
5. Notes, plan row, `handoff.md`, PR.

## Time

The port plays the whole turn at once, on its own thread, and then showed the
panel for 0.8 seconds. The titles share that time: none is waited for while
the turn is still being worked out, and the last are over at the latest 0.8
seconds after it is.
