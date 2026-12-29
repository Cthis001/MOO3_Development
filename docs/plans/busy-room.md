# Plan: a woken player and a host on a very busy computer (row 4.20)

`net::tests::a_woken_player_waits_for_a_slow_room` failed in 2 of 30 repeats and `a_woken_player_waits_for_a_silent_relay` in 1 of 30 on
a PC at 91 to 100 percent load (commit a0bc3d66): the woken player went on alone after 33 to 48 seconds, though its host was in the room.

## Causes, each shown with the old code

1. **A host in a relay's room had 15 seconds to answer.** Its answer takes several trips through the relay, each of which waits for
   a processor. A host that answers after 20 seconds was left every time.
2. **A question that was cut off counted as "nobody there".** That happens when a busy host does not get through to the relay within
   the relay's 10 seconds.

With 14 copies on two processors and 16 busy loops the old code fails now and then with the messages of the build.

## What tells a host that has gone from one that is slow

The relay closes the room when the host's line closes, and then says that there is no such room. So an open room means a host that is
there, or one asleep or without power whose line the relay has not lost yet.

## Steps

1. A test for each cause.
2. While the room is open the host is waited for, up to the minute a woken player looks at most (`Wait::answer`). Only the relay's
   "no such room" ends it earlier (`Knock::Nobody`); a silent room is `Knock::Silent`.
3. A question that is cut off is asked again. The pauses between questions grow, as a relay takes only 32 who wait in a room.
4. A player who did not sleep, and only stopped hearing the host, waits no longer than before: there it is most likely the host
   that has gone. A test for that.
5. A host that has answered once and is then silent in an open room counts as there.
6. Repeats under full load, protocol document, plan row, handoff.

No message changes, so `PROTOCOL` stays. A player whose host has really left waits no longer than before.
