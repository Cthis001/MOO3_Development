# Plan: a fallen player holds nobody up (rows 4.7, 4.6)

QA, two windows on build 58fa6d51 (2026-12-30, `qaB_r97_siege_5df7509f`, turn 96, about 14 turns on): a beaten guest gets the end screen and
leaves, and the host plays on. But the game is still listed as "1 of 2, in play", the beaten guest can join it again, lands on the map of a
dead empire, and every turn then waits for them.

## The original

A fallen player leaves the network game as the end screen comes up (`tGameStateEndGame`, `0x4b9970`; victory.md), and a dead empire's slot is
emptied (`0x4ae1b0`), so no list of players has it. There is no way back into a running game at all. So there is nothing to copy for
the return; the port's own rejoining has to leave the fallen out.

## Causes, read in the code

1. `Door::admit` calls every person's empire without a seat free, and `Door::list` counts all the people the game began with.
2. A new host uses the same door, so it lets them in too. As a host is lost, the others also count a fallen empire whose player has just left as
   one who plays: they wait for it, or try to join it first.
3. A resumed save wants as many players as the game began with, the fallen one too, and gives that empire to somebody.
4. The host waits for every seat it has. A fallen player's seat goes only as their window leaves the game.
5. An empty slot can be taken by an empire that breaks away. A fallen player who comes back would get that one.

## Steps

1. `moo3_net::turn::fallen(state, empire)`: dead, or its slot taken by another since. One rule for all the places below.
2. The door: a fallen empire is neither free nor counted, and its player is told that it has fallen. With somebody fallen, a name that is no
   free empire's is not given the only free one, since it may be theirs.
3. The turn: the host lets go of a fallen empire's seat before it waits for anyone. A machine whose own empire fell says goodbye by itself as
   the turn is over, host or guest, whatever its window does.
4. A lost host: the fallen are not among those who go on.
5. A resumed save: the lobby loads it first, on its own thread, and only the living have seats. If one is left, they can go on alone.
6. Tests for each, the fallen host included; then QA's save in two windows. Network tests under load. Protocol document, plan row, handoff.

No message and no turn rule changes, so `PROTOCOL` stays.
