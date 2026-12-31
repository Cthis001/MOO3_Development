# Handoff: original or 1.3 on the home screen (row 10.0), 2026-12-31

## What this thread did

[Plan](../../plans/version-list.md). Network protocol 144, save version 24; 145 is free.

* The version at the foot of the main menu opens a list, Original or 1.3. The pick is remembered (`gameVersion` in
  `Settings.ini`) and counts for new games, those a player hosts too.
* A game keeps its version in its save. Older saves are the original's. In a network game everyone plays the host's; the lobby
  says so when it is 1.3.
* **1.3 changes no rule yet.** Rows 10.1 to 10.6 ask `GameState::edition` (`moo3_sim::Edition`); how is in
  [save-format.md](../../decisions/save-format.md), "The game's version".
* `--rules original|1.3` starts a game of either version from the command line, client and headless.
* No remembered settings changed: the scheduler's time and "Don't show Master's Notes" stay as they were, as cthis asked.

## Left, as leads

* Rows 10.1 to 10.6, one per thread, after cthis has gone through the original's bugs.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A 1.3 rule must ask the game's edition, never the player's setting: a loaded or joined game may be of the other.
* The edition is in the state hash and the stored state only when it is 1.3. Keep it so, or every older save falls back to a replay.
