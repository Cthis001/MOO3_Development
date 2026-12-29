# Handoff: a new game's report on turn 1 (rows 8.8 and 8.12), 2026-12-29

## What this thread did

[Plan and figures](../../plans/turn-1-sitrep.md).

* **A new game opens the SitRep on turn 1 when there is news**, as the original does. The port always worked the news out
  while it made the game, but nothing opened the report; only its button did. With MASTER'S NOTES on, the original does
  not open it on turn 1, not even after the note's CLOSE, and nor does the port (`Hud::opening_news`, `Hud::galaxy_opens`).
* **The odds are the original's.** 118 fresh games of the original (small cluster, three computer players) against 600 of the
  port: news for the player in 52% and 57%, pairs of empires in contact 1.28 and 1.44 a game, leaders 16% and 16%, a found
  technology 6% and 10%, a second colony 3% and 3%. All within chance.
* **A technology an event gives is told once**, by the event's own line. The port also told it as a finished project
  (`0x55fdf0` with 0), on later turns too.
* **A splinter colony of the finder's own people becomes the finder's at the next ownership check**, which tells of the
  new colony. In the home system that is turn 1: the colony starts with no output and the empire's planet tax rate, as in
  the original's first saves. Protocol 96, `rules-96.moo3save`; earlier games keep the old rule
  (`PastRules::splinters_join_at_once`).

## For QA

New games on a small cluster with three computer players, auto-run 0:

* **MASTER'S NOTES off:** the SitRep opens on turn 1 in about half the games, with contact, a leader, a technology or a new
  colony. The others stay on the map; that is right.
* **MASTER'S NOTES on:** it does not open on turn 1, nor after CLOSE. Its button shows the lines.
* **"While exploring a new system the ... technology has been discovered"** comes alone, without a second line that the
  project is complete. Later random events that give a technology too.
* **A second planet in the home system** (about 1 game in 30): the report tells of the new colony, and it has no output on turn 1.
* The same in a network game, for each player, and when a turn 1 save is loaded.
* A save from before this build still loads.

## Left

* Nothing of this goal. The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Three games say little: the same set-up gives contact in none or in several. Count at least 50.
* The original remembers the number of computer players between games, so a script that clicks START NEW GAME must set it
  each time. Scripts that make many new games in the original: `MOO3_RE/turn1news` (`run.sh`, `t1.py`).
