# Plan: a player who leaves on purpose says so (row 4.17)

QA, two players, build 6d1cec89 (2026-12-30). The host's computer stood still for 12 seconds. Eight seconds after it went on, the guest quit from the menu.
The host was told 15.9 seconds later (at once without the stop), and then that its own computer "did not answer for a while, and the other players are gone".

## Cause, read in the code

Nobody says goodbye. A guest that quits only closes its connection, and to the host that looks the same as one that gave the host up or crashed.
So a host that stood still in the last minute looks for 15 seconds whether its players went on without it (4.17), also for one who quit.
Looking once for one stop ([looks-once](looks-once.md)) does not help: this is the first loss since the stop.

Hearing the player after the stop would prove little: after a real sleep, what they sent before they gave up can still arrive.

## Steps

1. A test that fails on the old code: a host that has just gone on again, whose player leaves, is told at once, with its door open and no word of its own stop. Between turns and in one.
2. A guest whose player leaves the game (quits the program, or goes to another game) sends `PlayerLeft` for its own empire and then closes. The message
   exists already; until now only a host sent it.
3. The host takes it for the player's end, wherever it reads, and looks for its players only if one of those lost since the stop did not say goodbye.
4. A guest that is leaving does not take the game over when its connection closes under it.
5. Two windows: quitting after the stop, during it, and a guest killed without a goodbye (which still sets off the search). Network tests under load.
6. Protocol document, plan row, handoff.

No turn rule changes, so `PROTOCOL` stays. An older host of the same protocol reads the message between turns and drops the player at the closed connection, as before.

## Not part of this

With two players and a stop of 85 seconds, QA read the two texts as each side telling the other to come to it. They agree: the guest has taken over and is
told that others can join its game, and the woken host is told to join that game. That is row 4.15's design ([lost-touch](lost-touch.md)).

## Outcome

Two windows, host stopped for 12 seconds, from quitting to the host's chat tab (closing the program counts too):

| | Old | New |
|---|---|---|
| Guest quits 8 s after the host goes on | 19.0 s, "This computer did not answer for a while" | 1.6 s, "... has disconnected" alone |
| Guest quits during the stop | not played | 0.6 s after the host goes on |
| Guest is killed 8 s after | the same as quitting | 20.1 s, the search as before |

Under load the first version failed 5 of 8 times: on Windows a message to a program that has ended can throw away what it sent before, and the goodbye with it.
So the host reads before it sends a turn's first message, no heartbeat goes out while a goodbye waits to be read, and the guest waits up to 2 seconds for the
host to close. After that 8 of 8 passed in each of the runs.
