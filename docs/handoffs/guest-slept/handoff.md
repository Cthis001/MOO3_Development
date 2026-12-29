# Handoff: a woken guest never hosts a second game (row 4.20), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan and causes](../../plans/guest-slept.md); how it works is in
[multiplayer-protocol.md](../../design/multiplayer-protocol.md). Client `net.rs` only. No message and no turn rule
changed, so the protocol number stays.

It could happen, in three ways, each now a test that failed on the old code:

* **The network was not back yet.** A woken guest asked once, at once, and then hosted a second copy, by address and through a
  relay. It now looks as the woken host does: 15 seconds from when it has a network, a minute at most.
* **Another player had taken over while it slept.** It asked only the old host. First in the line of new hosts it hosted
  beside the new one; later in the line it was not understood by the new host, and hosted alone after 15 seconds. It
  now asks the others' machines too, and a new host that has gone on ends its search.
* **A relay's room counted as a host** even when its host slept. Now a host has to answer in it.

A woken guest with other players left opens the game after one knock, as before, because they wait only 15 seconds for it, and goes
on asking while it waits. A guest whose host has gone but which did not sleep itself still asks once.

## Left

* A real sleep of a guest, or of a host, between two PCs is still to be tried with this build.
* **A network away for more than a minute** after the sleep, or one that seems to be there but passes nothing for over 15
  seconds, still ends in a second game. So does a break between two PCs that are both awake: neither can tell it from the
  other having gone.
* A woken guest that finds itself alone waits about 15 to 18 seconds before it is told, where it waited 3 at most.
* In a relay game of three whose host sleeps, the room stays held on the relay, so the other two cannot open it: one is told that
  the others play on, and the other may play on alone. Read in the code, not tried.
* What [the woken host](../../handoffs/host-knock-answered/handoff.md) lists about home routers still stands.

## Traps

* On one PC every player has the same address, so a knock at the old host's port can reach a new host. `take_over` does not
  knock at an address where a player before it in the line may be waiting. Tests that need two machines use 127.0.0.1 and
  127.0.0.2 (Windows and Linux only) with `Successor::open_at`.
* `moo3-net`'s `saves` tests take over ten minutes in a debug build. They do not hang.
