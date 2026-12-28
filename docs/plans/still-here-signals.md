# Plan: nobody who is still there is dropped from a network game (row 4.14)

Seen on a Windows PC busy with several builds, each once, each passing alone:

* `a_silent_player_is_dropped_and_a_thinking_one_kept`: the thinking player's connection was
  closed (os error 10053).
* `a_player_who_drops_can_rejoin`: the same error, for the player who came back.
* `real_ambassadors_talk`: over its fixed 30 seconds. Not about the network.

## What the game's limits are

| | Limit | In the tests |
|---|---|---|
| The host drops a player it hears nothing from | 15 s (`DROP_AFTER`) | 1.5 s in the first test, 15 s in the second |
| A player gives up a host it hears nothing from | 60 s (`HOST_SILENCE`) | the same |
| Each says "still here" | every 2 s (`HEARTBEAT_EVERY`) | every 50 ms in the first |

A window being dragged, or a movie, is no danger: the network has a thread of its own. But that thread
(and nothing else) says "still here", so nothing is said while

1. a game loads: from the host's start until the galaxy is made or the save played again. A long
   game whose stored state does not read takes over a minute;
2. that thread works out a turn, on a computer 15 seconds slower than the host's.

The first test has the same hole: its player says nothing while it makes its galaxy.

The error 10053 itself is only how Windows tells a player that the host closed the connection
with words of theirs unread. The question is why the host closed it.

There is one more: the host measures silence by the clock, also over time in which it was not listening
itself. After its computer slept, everyone looks silent.

## Steps

1. Make both failures happen: with the work made longer, and with the processor loaded.
2. A connection says "still here" by itself while the game is busy, from the start of the game
   until it is closed. A machine whose network thread is stuck for good must still be dropped.
3. Silence counts only while the machine listened.
4. The three tests bear a slow machine and prove as much as before; new tests for 2 and 3.
5. Again under load; all tests; protocol document, plan row, handoff, pull request, merge
   on green Windows and Linux.

## Outcome (2026-12-27, Windows 11, debug build)

The fault was in the game. The tests' own limits only made it show.

**Made to fail, before the fix**

| Test | How | Result |
|---|---|---|
| Silent player | 3 s more before the player's turn | 10053, at the same line |
| Rejoin | 18 s more to load | 10053, at the same line |
| Silent player | idle priority on one core shared with three busy programs | 10053, at the same line |
| Rejoin | the same with one busy program | 10053, a turn earlier: as both make their first galaxy |
| Ambassadors | one core shared with six busy programs | the same failure, after 9.4 s |

At normal priority the two network tests bore up to 40 busy programs on their core: Windows favours a
program that waits a lot.

The ambassadors did not run out of their 30 seconds. A movie drops pictures that come late, and on a slow
machine fewer than the ten the test wants were left.

**The fix**

* `Connection::stay_heard`: a thread for each connection sends the heartbeat every 2 s, from the
  start message on. It replaces the four places that sent one between other work. Messages are
  written one at a time, so none lands inside another.
* `STUCK_AFTER`: a game that has not touched its connection for ten minutes is no longer spoken for, so
  the table does not wait for ever on one that hangs.
* `Quiet`: each look for messages adds a second at most to a silence, on the host and on the players.
* The message format and the turn rules are as they were, so `PROTOCOL` is too.

**The tests**

* The silent player's: the other player now does nothing with the connection for twice the limit,
  where before it spoke all the time. The limit is 5 s, not 1.5 s.
* Rejoin: the player who comes back takes 3 s longer to load than the host waits. The waits of
  its lobby are 120 s.
* The ambassadors': the clock goes on a frame for each picture, and every picture of the clip must come.
* New: a stuck game goes quiet and is heard again, a dropped connection closes at once, silence
  counts only while listening.

After the fix all three pass, the network ones at idle priority on a core shared with busy programs too.
