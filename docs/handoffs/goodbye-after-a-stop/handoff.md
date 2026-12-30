# Handoff: a player who leaves on purpose says so (row 4.17), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/goodbye-after-a-stop.md). QA: after a stop of the host's computer, a guest who quit was told 16 seconds late, and as if
the host's computer were why. Nobody ever said goodbye: a guest who quit only closed its connection, like one who gives the host up.

* A guest whose player quits or goes to another game now sends `PlayerLeft` for its own empire first (`conn::Farewell`, from `NetTurns`' `Drop`, as the
  program does not wait for its threads).
* The host looks for its players after a stop only if one of those lost since did not say goodbye.
* A guest who is leaving no longer takes the game over for a moment when the host lets go of it.
* No turn rule changed; the protocol number stays 127.

The other thing QA saw (host stopped for 85 seconds, two players) is by design: the guest has the game, and the host is told to join it.

## Checked

* Two windows, host stopped for 12 seconds: a guest who quits after it is told in 1.6 seconds, one who quits during it 0.6 seconds after the host goes on; the
  old code took 19. A guest that is killed still sets off the search (20 seconds), as before.
* Network tests, also with `starve.py` (8 copies on two processors with two busy loops of high priority). The tests
  of a woken player and a relay (`a_woken_`) fail now and then under that load. Side by side the old code failed in 10 of 116 copies and the new in 19, six of
  those in one run. That is taken for chance and not proven: they fail with the same words, at their 15 and 60 second limits, and before a goodbye is said.

## Left

* The other way round is not done: a guest whose computer has just stood still, and whose host then leaves on purpose, still looks up to 15 seconds for the
  host before it goes on (row 4.20). A host does not say goodbye.
* A guest that crashes or is killed after a stop still costs the search. Nothing can tell it from one that gave the host up.
* Under such load a relay takes so long that a woken player's 60 seconds run out, or players who take over miss each other in their 15. It was so before.
* Not tried between two PCs with a real sleep, nor through a relay.
* What [the thread before](../spy-sabotage/handoff.md) and [the one on looking once](../../handoffs/looks-once/handoff.md) list under
  "Left" stands. The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* On Windows, writing to a program that has ended can throw away what it sent before. So no heartbeat goes out while a goodbye waits to be
  read (`goodbye_waits`), and a host reads before it sends a turn's first message (`read_seats`). Only load showed this; `starve.py` did at once.
* `MOO3_RE/goodbye/gb.py CASE TAG` plays it in two windows (test build on port 25811): `after`, `during`, `kill`, `plain`.
