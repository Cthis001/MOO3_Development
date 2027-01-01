# A new network game's start waits for nobody who is not in it (row 4.22)

QA, 2027-01-01: the host and a guest choose their races after LAUNCH, and a third person joins. They are let into the lobby
("Waiting for the host to launch"). Once the two have chosen and the host has pressed START GAME, all three read "Waiting for the other
players to choose their races." for ever. The third never gets a race screen. Only when they press CANCEL does the game start.

## What the original does

Read in `moo3.exe` (GOG v1.25), not played:

* **LAUNCH ends its lobby.** `0x4a88d0` sends the start to the players accepted until then (`tStartUpInfo`, kind 7), one
  time, and puts the lobby into state 6 (`*param_1 = 6`). The lobby's routine (`0x4a86d0`) makes the host's list of players in state
  3 only (`0x4a7be0`, which calls `0x4a7350`); in state 6 it does nothing.
* **Whoever connects later is left out, without a word.** The socket still takes the connection (`0x76ac10`), but nobody puts
  them on the list, no start goes to them, and no text tells them why. They keep waiting; the others do not wait for them.

So they are not given the race screen. The port leaves them out too, and says so, which the original does not.

## Causes in the port

All in `host_lobby` and `join_lobby` (client `net.rs`):

1. The door stays open after LAUNCH, `ChooseRace` goes only to those who were there, and the start waits for every guest's race.
2. Nobody says "still here" before the game starts, and nothing measures a silence. A guest whose computer or network
   is gone without closing the connection is waited for without end; so is such a host by its guests.
3. The lobby's own thread waits for a new connection's first words, up to 10 seconds each, and does nothing else meanwhile.
4. A start that cannot be sent to one guest, who leaves at that moment, ends the game for the host ("Create the game again."), while
   those before them in the list have it already.

## Steps

1. Tests that fail, one for each cause. Tests for the ways that should work already: a guest who leaves before or after
   choosing, and the host leaving.
2. After LAUNCH a newcomer is refused, and the host's chat names them. Somebody who was just coming in as the game started hears it too.
3. Both sides of a lobby say "still here" as in the game (`Connection::stay_heard`). The host drops a guest after
   `DROP_AFTER` (15 s), a guest gives the host up after `HOST_SILENCE` (60 s), as in the game, counted by `Quiet`.
4. New connections are heard on threads of their own.
5. Guests who left are taken out before the start is made. One lost in the very moment gets their seat all the same, and the
   game treats them as a player who left.
6. Three windows: QA's case, old build against new.

`Heartbeat` is an old message that both lobbies already skip, so `PROTOCOL` stays. No turn rule changes.
