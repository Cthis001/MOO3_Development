# Plan: a woken host always learns whether the others play on (row 4.17)

`net::tests::a_room_counts_as_taken_when_its_host_answers` failed once in 32 runs beside the other client
network tests (commit 1fb44974). It asks through a relay whether a room's host still answers.

## Cause

A woken host shuts its own way in and knocks where its players were (`Door::went_on`, `Way::taken`). Reading
the code shows two faults behind a wrong "nobody plays on":

1. **The answer has 3 seconds** (`KNOCK`). Through a relay it needs about five round trips, and the other host has
   to get to it. Each knock starts anew, so on a line where it takes longer every knock fails.
2. **A host answers at its room only between turns.** The turn thread looks after the door, so while it waits for
   another player's orders, or works out a long turn, nobody answers: the woken host gives up after 15 seconds. The way
   by address has no such fault, as the system itself takes the connection.

By address there is one more:

3. **The network may not be back.** The 15 seconds run from the loss of the players, also while this PC has no network yet
   after its sleep. The machines are knocked at one after another as well, 3 seconds for each that is off.

## Steps

1. Show 1 and 2 on purpose with the old code: an answer held back for 4 seconds, and a host in a turn.
2. The door gets a thread of its own that takes callers at any time, answers a knock at once, opens a shut way in
   again, and keeps those who say hello for the turn thread to seat between turns, as now.
3. A knock at a room waits as long as the woken host looks for its players, not 3 seconds. The machines of a game by
   address are knocked at all at once, 3 seconds each time (one round trip is enough there).
4. The 15 seconds count from when there is a network, a minute at most. With a network the wait stays 15
   seconds, so a player whose friends have really gone waits no longer than now. An answer ends it at once.
5. Tests: the two of step 1 on both ways, a late network, and the old test without its 3 seconds. Many runs under load.
6. Protocol document, plan row, handoff.

No message changes, so `PROTOCOL` stays: a knock is what it was, and gets the same answer.
