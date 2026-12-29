# Handoff: a woken guest and a slow relay (row 4.20), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and causes](../../plans/silent-relay.md). Client `net.rs` only; no message or turn rule changed, so the protocol number stays.

* `a_woken_player_finds_its_room_late` failed once in 60 repeats of the build's tests. **The game was at fault**, only through a relay: a
  relay slow to answer used up the 15 seconds a woken guest looks for the others, and it went on alone.
* The 15 seconds now count from when the relay answers (a minute at most), and the question in the room is repeated
  every 3 seconds. The woken host looks the same way.
* If the relay itself is gone, a woken player waits up to a minute before going on alone, as without a network.
* Play by address did not have these faults.

## Left

* Why connections on one PC stayed unanswered for 10 seconds under load is not known. If a network test times out again, look
  at the time in its message first.
* What [the woken guest](../../handoffs/guest-slept/handoff.md) lists under "Left" still stands, a real sleep between two PCs first.

## Traps

* A question left waiting in a room is answered in its turn: a stand-in host in a test has to serve every caller, not two.
* Work on all processors, and even the lowest priority, did not bring this out. A relay that says nothing (`woken_in_a_room`) does.
