# Plan: a host that leaves on purpose says so (row 4.20)

Left over from [the player's goodbye](goodbye-after-a-stop.md). In a game by address, a player's computer stood still for some seconds and the host then
quits. The player is told only after up to 15 seconds.

## Cause, read in the code

A host that quits only closes its connections. To a guest that stood still in the last minute that looks the same as a host that gave it up (`Role::look`), so it
looks for the others' game for 15 seconds before it goes on. And if the old host's program is at that port still, since its player went on to another game there,
the guest takes that for its own game played on without it and stops, with the wrong reason.

## Steps

1. Tests that fail on the old code: a guest that has just gone on, whose host leaves, is told at once and plays on, between turns and in one, also while another
   program answers at the old host's port.
2. A connection knows whose machine is at its other end, and takes that player's own `PlayerLeft` for the end of it, on both sides (until now only `Seat` did).
   Nothing more is written to a machine whose goodbye waits to be read, as that can lose it on Windows.
3. A host whose player leaves shuts its door, says goodbye to every player at once, and waits until they have closed (2 seconds at most each step). It looks for
   nobody any more.
4. A guest that heard it does not look for the old host. With a third player it still looks for *them*: they may have taken over while it stood still. With
   nobody else left it goes on at once.
5. The open question of PR 835: old and new test programs side by side under load, enough pairs to tell 9% from 16%.
6. Two windows, the host quitting after the guest's stop, and killed (which still costs the search). Network tests under load.
7. Protocol document, plan row, handoff.

No turn rule changes, so `PROTOCOL` stays.

## Not part of this

* A host that gave the guest up (15 seconds of silence) and quits later: no connection is left to say goodbye on. The guest looks, as before.
* A host that crashes or is killed. A relay's room gets the same code, but is not measured (relay play is on hold).
