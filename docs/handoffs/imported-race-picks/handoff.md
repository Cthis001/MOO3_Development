# Handoff: a loaded original save keeps its race picks (row 7.5), 2026-12-28

## What this thread did

[Plan](../../plans/imported-race-picks.md). Protocol 81.

* **A save made by the original keeps the picks a player changed under CUSTOMIZE.** The port read only the race's name
  from the save, so such a player went on with the race's own picks. The save's race record notes every pick
  (`docs/reverse-engineering/save-files.md`); `original::saved_picks` reads them.
* On QA's Klackon game (copy B) the port now has the original's own figures a turn on: food 26.2 (it was 32.0), research
  26.8 (12.5), treasury 166.
* **The turn 1 figures had the same cause**: production 130 and military grants 40 now, as in the original (111 and 44
  before). The production shown after a played turn still goes by the dice.
* **Computer empires were already right**: in 200 saves all of one race have the same picks.
* Games begun in the port from such a save before this play on by the race's own picks (`loads_without_picks`), so their
  replays still hold.

## Left

* Not looked at in a running window: checked on the loaded state and by playing turns on, against the original's next save.
* In a late game of mine (turn 66 to 67) food matches the next save; some research and treasury figures do not. Not
  looked into: it may be dice.

## Traps

* `a_saved_empire_keeps_its_custom_picks` needs `MOO3_COMPARE_DIR` set to `MOO3_RE/custom_picks/qa`, or it passes without
  checking anything.
* `MOO3_RE/custom_picks`: `species.py` prints a save's race records; `own_late/` has turns 63 to 67 of a custom race.
