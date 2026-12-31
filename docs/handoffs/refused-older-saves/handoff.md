# Handoff: older saves that the leader rule refused load again (row 7.1), 2026-12-30

## What this thread did

No rule was changed: the protocol stays 134, and 136 is still free (135 is set aside for another thread).

* **#846 made some older saves stop at turn 3.** They were all of games where a leader is hired in the first turns. The loader plays each saved turn by
  today's rules and goes back to older ones when the turn's hash comes out different. The turn a leader is hired comes out alike by both rules, because
  what leaders do is worked out from the rest of the state and is not in the hash. But the game it leaves is not the same, so the next turn was wrong by every rule.
* **The loader now goes back one turn more** (`play_two` in `crates/moo3-net/src/save.rs`). When a turn comes out right by no rules, the turn before it is played by
  each of the others that give its hash, and each other game that comes of that is tried. It holds both ways round: for a save of an older build, and for one that a
  newer build carried on right after such a turn.
* `a_save_loads_when_the_rules_first_differ_unseen` (`crates/moo3-net/tests/saves.rs`) plays such games, and fails without the change.
* **All 247 older saves I know of load** (210 different ones), the refused six among them. A damaged save is still refused at its own turn: 33 s
  for one of 30 turns, against 20 s before.

## Left

* What [the thread on fallen players](../fallen-player/handoff.md), [the one on computer empires' product](../computer-product/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A new rule can change something the hash leaves out. Then the kept hashes of `past-battles.txt` stay right and saves still stop, one turn later. Load real saves of
  the build just before, of a game played from its start, before merging such a rule: #846 was tried on 131 saves and none of them showed it.
* The loader goes back one turn, not more. A rule whose unhashed difference shows only two turns later needs more than that.
* `MOO3_RE/saves134` has the list of saves (`go.txt`), a loader for them (`loadall.exe LIST THREADS`) and one that damages a save (`damage.exe IN OUT TURNS`).
