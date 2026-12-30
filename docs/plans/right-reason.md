# Plan: why the host was lost, on a busy computer (rows 4.15, 4.21)

In the gate of build 3906393c, repeat 24 of 30 at full load, `a_player_the_host_gave_up_is_told` failed: the player was told "the others went
on without this computer" (the chat panel: "this computer did not answer"), not "this computer lost touch with the host".

## Causes, read in the code

1. **A fault of the game.** The words went by whether the computer stood still for 11 seconds or more at some time in the last minute
   (`Awake::just_back`). That is the right question for whether to look for the others before hosting, where caution costs nothing. It is not why
   the host is lost. A player whose network failed, and whose computer was slow beside that, was told that the computer was to blame:
   * the host waits 15 seconds, so it gives nobody up for a stop of 11 to 15;
   * the stop can come after the way to the host was lost, as the player notices the loss only after up to a minute;
   * the host can have gone on talking for long after the stop.
2. **A fault of the game.** The thread that says "still here" ends when it finds the connection closed. If the game was busy for 11 seconds after that
   (a long turn), the missing rounds counted as a stop.
3. **A fault of the game**, found by running the old build with two busy loops of high priority on the two processors it had (2 of 6 runs). The last player
   left waits 3 seconds for an answer at the host's port. A host too busy to answer in that time counted as gone: the player was told that it had left, and hosted a
   second copy of the game.
4. **The test's assumption.** It lets 15 seconds pass and takes for granted that the computer never stands still in them.

## Steps

1. The connection itself knows whether this machine is why the other side is lost (`Connection::did_not_answer`): a stop of at least
   15 seconds between two signals, that began while the host was still heard, and after which it did not go on talking. The words go by that. Whether
   to look for the others stays as it was.
2. A thread that has ended leaves no stop behind.
3. The last player left, if there all the time, waits 10 seconds for that answer, as long as a relay has. With others in line it stays 3, as they wait
   only 15 for the new host. A host whose program stands still costs its last player 7 seconds more, after the minute.
4. Tests: each of these cases by the clock's figures, with no waiting; a player who was slow and cut off. In the tests with a player who was there all the
   time, that is set and not measured.
5. Repeats under load, protocol document, plan rows, handoff.

No message and no turn rule changes, so `PROTOCOL` stays.
