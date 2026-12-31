# Handoff: the fastest ships leave the reserve first (row 7.4), 2026-12-31

## What this thread did

[Plan and figures](../../plans/fastest-ships-first.md). Network protocol 143; 144 is free.

* **The colony of turn 221 (`h3_3`, empire 9) is a rule, not chance.** Whenever the original forms a task force it takes the
  fastest ships of the reserve first; the port took them as they stood there. The original's colony ship was fast enough
  to land the same turn. Now every one of 12 dice founds the colony (none of 40 before).
* Two more colonies of the same game come with it, and a third with some dice. Over 667 late turns the port founds none the original lacks
  that it did not found before, and its number of task forces is 0.45% above the original's (0.83% before). No parity floor fell.
* It holds for all task forces: warships, scouts, colony, outpost and transport ships. Older saves keep the old order
  (`PastRules::ships_as_listed`).

## Left, as leads

* `h3_4` turn 228, star 7, planet 2 (empire 2): 1.014 million people in the original, 0.995 with every die in the port, so no
  colony. The people landed or their losses that turn differ by 2%. Not looked at.
* The network test `two_players_whose_host_stands_still_play_on_together` failed once on Linux in PR 870's checks ("this computer
  lost touch with the host": one of the two took the game for gone on elsewhere). That PR does not touch the code. Cause not
  found: 12 of 12 runs on two starved Windows processors pass, and calls that meet themselves are guarded. Not looked at: another test
  given the same port at 127.0.0.1, as the test holds it only at 127.0.0.2.
* What [the thread on a player just back](../../handoffs/rejoined-player-new-host/handoff.md), [the one on a big fleet's bombardment](../../handoffs/big-fleet-bombardment/handoff.md),
  the threads before them and those they name list under "Left" stands, but for the colony of turn 221.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A count that is even over all turns can hide a rule: look at the cases no die reaches, one by one.
* `MOO3_RE/colony221`: `founded.py` lists the colonies founded in one game only; `zz_colony.rs` with `cases.sh` follows one planet in both games;
  `zz_taken.rs` with `score.py` tells which waiting ships the original sent.
* On a full PC `nice -n 15` in Git Bash means Idle priority and a build hardly moves; `nice -n 8` is BelowNormal.
