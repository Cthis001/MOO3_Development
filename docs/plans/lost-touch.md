# Plan: players learn when they lose touch in a network game (row 4.15)

QA, two windows on one PC, build bb7b4d9a (2026-12-27).

## What is wrong

1. **The host leaves.** The guest takes over as host, which is by design, but the only word of
   it is a line in the chat panel, which is shut.
2. **A guest whose computer stopped for a while** (sleep, a frozen process). The host drops it after
   15 seconds of silence and goes on. On waking, the guest finds its connection closed, takes the
   host for lost and hosts a second copy of the game. Between turns a take-over that fails is
   not told at all until the next END TURN.
3. **Master's Notes come back** after a rejoin or a resume. The seen flags come from the player's
   latest save of the game. Autosaves are written as a turn opens, before its notes are read; a rejoin
   writes none. A changed GAME OPTIONS setting also made the saves count as another game's.

## What the original does

* The host is lost: the guest's game ends (`0x4c6ac0`), and a box over the main menu says
  "Network connection lost." (`MMNDISCN`, `NetworkDisconnected_Error`, `0x4bdc00`).
* Another player is lost: a chat line, "... has disconnected. Empire is reverting to AI control."
  (`MLTPLRDC`), and the chat tab blinks.
* Nobody can take over or come back, so it has no words for either.

## Steps

1. Left with nobody to play with, the player gets the original's box, and the chat panel
   opens with what happens now. With others left, the original's chat line for the old host at once.
2. A connection knows whether this machine was away (its own thread woke late) or heard nothing
   for as long as a host waits. If so, and the old host still answers at its address or room, this
   machine was dropped: its network game ends, with the box and how to join again. It does not host a
   second game. A take-over that fails between turns is told at once.
3. Notes read in a network game are kept as they are read, for each game and empire, beside the
   saves. Rejoining, resuming and loading a network save alone use them with the player's own saves.
4. Tests for each; two windows; protocol document, write-ups, plan row, handoff; pull request, merge
   on green Windows and Linux.

No message and no turn rule changes, so `PROTOCOL` stays.

## Outcome (2026-12-27, two windows on Windows 11)

* The old build (bb7b4d9a): the host had ended its turn and the guest was stopped for 22 seconds. The
  host went on to turn 2; the guest stayed on turn 1 with no word, as QA saw.
* The new build, stopped for 20 seconds, with the host waiting and with it idle: the box, and the
  chat panel's three lines. The guest then joined again, and only the note it had not read came up;
  after that one was read, a second rejoin showed none.
* The host's window closed: the box at once. This showed one more fault: a guest who had rejoined that
  turn was no successor, as the computer still held its empire. Now it goes on when nobody else
  is there, and the turn gives it its empire (`host_turn_fought`).
