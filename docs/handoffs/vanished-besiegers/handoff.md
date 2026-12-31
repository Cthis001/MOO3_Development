# Handoff: besieging troops that seemed to vanish (row 4.6), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/vanished-besiegers.md). No turn rule changed, so the protocol stays at 132 and 134 is free.

* **The troops did not vanish.** In QA's save they lost their last region in the ground battle of the turn before the one QA ended. The SitRep of that turn
  said "Your invasion has failed", and the 4 of 5 units left went to the reserve. The original does the same (`0x595400`, `0x5952b0`, `0x59d920`).
* **QA's reader showed the turn before.** A save holds the state from *before* its last turn, and the game plays that turn as it loads.
* **Corrected: a resumed network game opened with an empty SitRep**, so news of the last turn was lost to whoever stopped there. Each player now
  gets their own, as in a loaded game played alone.

## Checked

* QA's save in two client windows: both open on turn 96 with their SitRep, the attacker's with "Your invasion has failed".
* A test of each: `real_besiegers_who_lose_their_last_region_go_to_the_reserve`, `a_resumed_network_game_opens_on_its_last_turns_news`.
* The whole test suite: results are in the pull request.

## Left

* In the original the host's save holds one SitRep, the saver's. What another player sees there after a resume was read from the code, not watched.
* What [the thread before](../bankruptcies/handoff.md) and those before it list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* To read a port save, play its last turn: `SaveGame::replay_started`, not `SaveGame::stored`. The number on screen is the state's turn and one more.
* `troop_pool` has empty places. Count `iter().flatten()`; CREATE GROUND TRANSPORT lists only units that are not regrouping.
* The original's saves say little of besieged planets: of 5,447 read, 10 pairs of turns have troops on an enemy's planet at the start.
* `MOO3_RE/vanish134` has the probes (`vanish.rs` plays a save on and prints its sieges, `sieges.rs` follows those of the original) and `win/`, which resumes QA's save in two windows.
