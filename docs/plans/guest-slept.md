# Plan: a woken guest never hosts a second game (row 4.18)

A guest whose computer slept was given up by its host. On losing the connection it asks **once** whether the host is still
there (`Successor::host_is_there`) and otherwise takes over the game. Read in the code while the woken host was
fixed ([plan](host-knock-answered.md)), not tried.

## Causes to show first, with the old code

1. **The network is not back yet.** The one question fails at once, and the guest hosts a second copy.
2. **Only the old host is asked.** With three players, if the host left while a guest slept, another player hosts now. The
   woken guest finds the old host gone and, if it comes first in the line of successors, hosts beside the new one.
   If it comes later it knocks at the new host's door as one taking over, is not understood, and hosts alone after 15 seconds.
3. **Through a relay** the question only asks whether the room is there. A relay that cannot be reached yet looks like no host,
   and a room whose host is asleep looks like a host.

## Steps

1. Tests for 1 (by address and through a relay), 2 (first and later in the line), run on the old code.
2. Ask as the woken host does: every half second for 15 seconds from when there is a network, a minute at most. One
   that heard nothing but did not sleep asks once, as now, when it has a network.
3. Never cut across a take-over: with other players left, a woken guest opens the game as soon as now and goes on asking
   while it waits for them, so they find it as before. If another machine answers and nobody has come, it closes
   again. A new host that has already gone on tells it so.
4. Through a relay the room decides: only one machine can open it. If it cannot be opened, a host's answer there counts.
5. Tests that a guest whose host has really gone still takes over, alone and with a third player, first and later in line.
6. Many runs under load, protocol document, plan row, handoff.

No message changes, so `PROTOCOL` stays.
