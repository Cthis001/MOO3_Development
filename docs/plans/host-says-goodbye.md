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

## Outcome

Two windows on one PC, the guest stopped for 12 seconds, from the host's end to the guest's chat tab:

| | Old | New |
|---|---|---|
| Host quits 8 s after the guest goes on | 18.2 s | 1.3 s |
| Host quits during the stop | nothing 3 s after the guest goes on | told within 3 s of it |
| Host is killed 8 s after | not played | 18.5 s, the search as before |

Each time the guest is told that the host has disconnected, that the game goes on here alone and that others can join it.

The new tests fail with the host's goodbye taken out. With it, 8 copies at a time on two processors with two busy loops of high priority (`starve.py`) all passed:
those of leaving, of a leaving or woken host, and of the players' side.

**PR 835 is not why the older tests of a woken player fail under load.** Both programs were run at the same time, each on its own two processors, swapped every
round (`MOO3_RE/hostbye/pairs.py`):

| Set | Without 835 | With 835 |
|---|---|---|
| The first count, in 835's thread | 10 of 116 | 19 of 116 |
| `a_woken_`, 8 copies, 24 pairs of runs | 16 of 192 | 14 of 192 |
| `a_woken_player_waits_` (the relay tests), 14 copies, 6 pairs of runs | 6 of 84 | 18 of 84 |
| The same again, 24 pairs of runs | 122 of 336 | 119 of 336 |
| `a_woken_player_waits_`, 14 copies, the PC far overloaded | 33 of 42 | 33 of 42 |

In the last set of 24 each program did worse than the other in 5 pairs, and 14 were even. Copies of one run pass or fail together, as one hold-up of the PC hits them all, which is
why the smaller sets seemed to say something.

They fail as the load makes a relay or a take-over slower than the 15 and 60 seconds the game gives it. That was so before, and is not mended here.
