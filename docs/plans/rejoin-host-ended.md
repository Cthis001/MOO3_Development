# Plan: a returning player is let in while the host waits for the others (row 4.12)

QA on two PCs (build 54b16c51, three players, untimed game): while the host had ended its turn and another player had
not, a returning player stayed at "Waiting for the host to start" until the next turn opened, 2 min 5 s later. With the host's turn
still open they were in after a second.

## Cause

* A host's game runs on one thread (`NetTurns`). Between turns it asks the door every 30 ms whether somebody is there
  (`Door::admit`). Once the host ends its own turn, the thread is inside `host_turn_fought` until the turn is over, and waits in
  `gather_commits` for the other players. Nothing there asks the door.
* The door's own thread (`Doorman`) still takes the connection and the greeting, so the connection is open and nothing says no.
* When only a guest has ended the turn, the host is still between turns, and the door is asked.

## What letting them in during the turn needs

* Who has ended the turn: between turns this is in the seats (`Seat::held`). In the turn those commits are taken out of there, and the
  host's own was never in it. The newcomer must be sent them.
* A player who ended the turn, left and came back has an old commit at the host. Kept, their new orders would not match it, and the
  turn would stop as a cheat. It goes as they come in.
* The others, and the host's window, hear "is back" now, and not once more after the turn.
* The host's goodbye must reach the newcomer too if the host leaves during that turn.
* Only while somebody's orders are still missing: once all are in, the turn goes ahead, and who comes then gets the next one.

END TURN cannot be taken back in a network game, so the host's commit stands. A turn's time limit is counted by each machine from
when its own turn opens: the newcomer gets the whole time, as when let in between turns.

## Steps

1. Tests that fail on the code as it is: the host ends its turn, a player leaves and comes back before the third ends theirs; the
   same for one who had ended it, and for one gone since an earlier turn; the same and the host leaves.
2. `BattleSide` gets a call for the host's wait, in which the client lets in who is at the door.
3. fmt, clippy, tests of both crates; three real windows, old build and new.
4. Plan row, handoff, PR.

No message, `PROTOCOL` number or turn rule changes: a returning player already reads all of this.
