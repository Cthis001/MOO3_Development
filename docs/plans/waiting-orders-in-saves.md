# Plan: a save made before END TURN keeps the turn's orders (row 7.1)

Found by PR 569: a task force made this turn is gone after a save and a load.
`SaveGame` holds the orders of the turns played, and nothing of the turn being
planned: those orders are in `Session::queued` only. The original does an order
at once, so its saves were thought to hold them. They do not (seen 2026-12-29,
bug 217 of [`original-bugs.md`](../original-bugs.md)); the port keeps them all the same.

## Steps

1. `SaveGame::waiting`: the orders given since the last turn, as the
   `CommandBuffer` END TURN would send. Save version 20; older versions load
   with none. The replay does not play them. A turn recorded clears them.
2. Every save the client writes goes through `Session::save`, which puts the
   queue in; every record a game starts from goes through `Session::keep`,
   which takes the orders back out into the queue and works out
   `Session::view` once.
3. Network games. Orders stay secret until everyone has committed, so a
   player's machine knows its own only:
   * a save holds the orders of the player who made it, and by their issuer
     whose empire that is. LOAD GAME opens on that empire (it always opened on the
     first person's, so a guest came back as the host);
   * RESUME GAME hands them to the player who takes that empire, and to
     nobody else: another guest's `Resync` goes without them;
   * a turn that fails because the host is lost gives its orders back to the
     queue, as the game "goes on here alone; save it to keep it".
4. `moo3-headless --load` plays them with its first turn, and keeps them when it
   saves without playing one.
5. The layout changed, so `PROTOCOL` goes up with a kept save (a `Resync` carries
   a save). No turn rule changed: no `PastRules` entry.
6. Tests: round trip, version 19 bytes, session save and load with a new task
   force and a design, the resume over loopback with two players, headless.
7. In the running client on the real install: a task force and its move, a
   design, a planet's queue, taxes, research and a message; save, quit, load,
   look at each, end the turn, and compare the state with a game not reloaded.
8. Why `moo3-headless --load` refuses the KLACKON turn-203 save: same cause or not.
9. Decision record, plan row, handoff, PR, merge on green Windows and Linux.
