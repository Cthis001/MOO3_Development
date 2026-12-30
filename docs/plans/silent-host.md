# Plan: a host that stops answering is named, and soon (row 4.21)

QA, two windows on one PC, build 639a41e6 (2026-12-30): with the host's process stopped, the guest waits 62 seconds on
"Empire Turn Commands" with no word. Then it is told "Network connection lost." and "The others play on without you: this computer did
not answer", though it was the host that did not.

## Causes, read in the code

1. A guest that has heard nothing for a minute asks whether the host is still there, since it may be this computer that was cut off
   (4.15, 4.20). By address the question is only whether the port takes a connection. The system takes one for a stopped
   program too. So a stopped host counts as one that plays on, and the guest as the one given up.
2. With three players each of the two others is told so, and nobody takes the game over: three games, each alone.
3. Nothing says that the host is silent before the minute is over, though its "still here" comes every 2 seconds.

## Steps

1. At a port the game has to answer too, as in a relay's room (`Knock::Taken`: the port took the call, the game said nothing). A guest
   that was there all the time does not count that as a host, and takes over as when the host is gone. A computer that slept counts
   it, as before.
2. The words: "this computer did not answer" is only for a computer that stood still. One that did not and still finds the others
   playing is told that it lost touch with the host. One that cannot take over because the host still holds the room or port is told that.
3. After 10 seconds without a word (five missed signals) the guest is told that the host is not answering: a line in the chat panel, and
   beside the host's name on the waiting screen. If the host comes back, that is said too. The minute stays.
4. Tests: one and two guests with a silent host, in a turn and between turns; a guest that was cut off; the notice and its end.
5. Two windows with the host stopped, old build and new. Protocol document, plan row, handoff.

No message and no turn rule changes, so `PROTOCOL` stays.
