# Handoff: a woken player and a slow relay on a busy PC (row 4.20), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and causes](../../plans/slow-way.md). Client `net.rs`; no message or turn rule changed, so `PROTOCOL` stays. Three tests failed on a PC at full
load; two showed faults of the game, only in games through a relay:

* **A host's answer was forgotten.** An answer counts once it is given again a second later. When the relay was too slow for that second
  question, the first answer was dropped, and after a minute the woken player went on alone though the host had answered, several times over.
* **A player who had been there all the time waited a minute** for a silent host, not some seconds, when the relay took over 3 seconds to
  let them in: that was taken for a network that was away. Only a question that fails counts as that now.
* `a_room_counts_as_taken_when_its_host_answers` gave the relay 6 seconds, which says nothing about the game. The tests now ask again
  until the relay lets them in, and check that no question is given up before the relay's own 10 seconds are over.
* The stand-in host of these tests stopped at the first caller who had left again; the game passes over them, and so does it now.

## Checked

The seven sleep, wake, room and rejoin tests and six more, among them those above: 60 of 60 each, 20 programs at once with 40 busy
loops, the PC at 100%. Under processors starved on purpose, where the old code failed (3 of 15, and 3 of 3 for the silent host), `asks_again_when_cut_off` passed 18 of 18.
`a_host_in_a_turn_answers_a_knock`, repeated as well, failed 40 of 60 at first: its other player never said that they were there, as a real one
does, and was given up after 15 seconds. Now 60 of 60.

## Left

* A relay that says nothing for over 10 seconds still counts as out of reach, and a player then looks for up to a minute.
* A real sleep between two PCs is still to be tried ([the woken guest](../../handoffs/guest-slept/handoff.md)).
* The [last thread's](../../handoffs/battle-intensity/handoff.md) "Left" still stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Busy loops of the same priority hardly ever show these faults (0 of 168 runs). Two loops of **high** priority on two processors, with 5 to 10
  copies of the test on the same two, show them at once: every trip then takes 2 to 10 seconds. `MOO3_RE/tools_scratch/starve.py`.
