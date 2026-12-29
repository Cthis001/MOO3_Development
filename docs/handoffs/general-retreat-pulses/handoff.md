# Handoff: "GENERAL RETREAT!" pulses from the click (part of row 8.1), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/battle-words-at-once.md), after [the big words](../../plans/battle-words-pulse.md) (PR 756). Client only: no
turn rule, order, protocol or save change.

* **"GENERAL RETREAT!" pulses from the click on.** QA saw it hold for 1.2 seconds first: the window stood still while the
  turn was played again with the retreat. That now runs on its own thread (`Session::begin_replay`). The battle
  holds its moment until the outcome is in, and the words pulse on (`View::held`).
* A press or key meanwhile waits for the outcome first, as before. The other battle orders and the scheduler's
  missions still hold the window while the turn is played again.
* **The words are not narrower than they were.** A 1280x800 window shows the 4:3 screen with bars at its sides; made 800x600
  for comparing, everything in it is squeezed to 5/6 across and keeps its height. The words measure 602 that way (QA: 600)
  and 723 in an 800x600 window (the original: 718). To compare widths, cut the bars off first or use a 4:3 window.
* **VICTORY!, DEFEAT! and DRAW growing in is the original's own** (`0x4d8af0`): full size after 0.25 seconds. QA's film at 10
  frames a second showed VICTORY! at full size at once; leave it unless a faster film says otherwise.

## Left

* The words end some 5 pixels further right than the original's (757, not 752): a few letters, "T!" most, stand closer there.
* The countdown's pulse in its last ten seconds is tested, not looked at in a running window.
* The Combat Scheduler's timer turns red for its last seconds and does not pulse. Whether the original's does was not read.
* From the thread before: a watched battle at Tania may be over too soon, and our fleet stops on its way there
  ([its handoff](../../handoffs/general-retreat-at-tania/handoff.md)).

## Traps

* `W89=800x600 python MOO3_RE/battlectl/live.py EXE words89 words89.py --load .../k200.moo3save --battle space` presses GENERAL
  RETREAT and prints the words' red and place over time, in a window of the size given.
