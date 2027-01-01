# Handoff: older saves open faster (row 7.1), 2027-01-01

## What this thread did

[Plan, causes and figures](../../plans/old-saves-open-faster.md). `PROTOCOL` (160), `VERSION` (24) and the turn rules are as they were.

* **Cause:** a load plays the last turn again, and an older save's turn was tried by every earlier build's rules, the newest first, about 4 s
  each late in a game. So each new rule made every older save slower.
* **Saves from now on tell their rules:** 12 bytes of `SaveGame::build` that nothing read note how many entries `PastRules::ALL` had, with a
  check sum. A later build tries those rules first. A damaged note counts for nothing. Older builds open such saves.
* **Saves of before tell only their format.** The search starts at the newest rules that format can hold (`NEWEST` in `save.rs`), skips
  rules that cannot play the turn differently (`PastRules::in_a_turn`), and tries two at once.

## Left

* A save without a stored state (formats before 22, or a state this build cannot read) plays every turn again, as before.
* What the threads before this one list under "Left" stands.

## Traps

* **One entry in `PastRules::ALL` for each changed rule,** in front, never removed or merged: saves count them.
* A field that only one version's games ask, or only the making of a first state, also goes into `PastRules::in_a_turn`. Forgotten, it costs time
  only. Put there wrongly, it stops saves: `rules_no_turn_asks_change_none` plays games by every entry to catch that.
* Every machine of a network game must try the rules in the same order, so the guests' record takes `build` from the host's save
  (`Joined::build`), not from their own build.
