# Handoff: the big words over a space battle (part of row 8.1), 2026-12-28

## What this thread did

[Plan](../../plans/battle-words-pulse.md). Drawing only: no turn rule, order, protocol or save change.

* **"GENERAL RETREAT!" stands on one line** in the original's rows (270 to 306 of 600), from the same column.
* **It pulses as the original's does**: a tenth of its opacity every 0.05 seconds, from full to a quarter and back, 0.8
  seconds in all. It never goes out. The rule was read in `0x72db40`; reds in QA's frames (66, 90, 123, 140) are steps of it.
* **It comes with the click.** The client draws it before it plays the turn again with the order.
* **The countdown's last ten seconds pulse the same way** (`0x4d9f00`); they went on and off before.
* **VICTORY!, DEFEAT! and DRAW are steady in the original too** (`0x544d10` turns the pulse off): nothing changed there.

## Left

* The words end some 5 pixels further right than the original's (757, not 752): a few letters, "T!" most, stand closer there.
  DEFEAT! would have it too. Not looked into.
* The countdown's pulse is tested, not looked at in a running window.
* The Combat Scheduler's timer turns red for its last seconds and does not pulse. Whether the original's does was not read.

## Traps

* `MOO3_RE/battlectl/live/words88.py` presses GENERAL RETREAT at Pinell and prints the reds; `words88b.py` does so in an 800x600
  window. A debug build takes some 8 seconds to play the turn again.
