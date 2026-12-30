# Handoff: the right reason when the host is lost (rows 4.15, 4.21), 2026-12-30

## What this thread did

[Plan and causes](../../plans/right-reason.md). No message and no turn rule changed. `a_player_the_host_gave_up_is_told` failed because of the game, not only
because of the test:

* A player who lost the host was told "this computer did not answer" whenever the computer had been slow for 11 seconds in the last minute, also if the
  network was what failed. Now only a stop for which the host really gives a player up counts (`Connection::did_not_answer`).
* A host so busy that it took over 3 seconds to answer counted as gone, and its last player hosted a second copy. They wait 10 seconds now.
* The tests around it set whether the computer was there all the time (`Awake::always`, `Connection::pretend`) and do not measure it.

With the "awake" threads frozen for 13 seconds the old build says the wrong thing every time, the new one the right thing. With two busy loops of high priority on the
test's two processors that test failed in 2 of 6 runs before and in none of 166 since.
`a_host_in_a_turn_answers_a_knock` failed there in 3 of 50, as it gave the host 3 seconds to answer; it gives it as long as it takes now. The tests of a busy host let the player wait a minute (`Successor::host_answers`), so the PC's speed does not decide them.

## Left

* A host that comes back after a stop and finds that its players play on is still told "this computer did not answer" after any stop of 11 seconds or
  more, also if its network failed beside that. Not looked into; players leave a silent host only after a minute.
* With more than one player left, the first in line still waits only 3 seconds for a very busy host, since the others wait 15 for the new one.
* QA, two players and a host frozen for 85 s: the last player left also gets the box "Network connection lost." That is by design (4.15): the box says that nobody
  else is there, and the chat panel under it that the game goes on here alone. With three players somebody is still there, so no box comes.
* Not tried between two PCs.
* What [BUILD ITEM on a planet's build list](../../handoffs/build-item-grey/handoff.md) lists under "Left" stands. The ordered list of what comes next is section
  5 of [the plan](../../project-plan.md).

## Traps

* A whole program that is stopped and one thread of it that comes late are different faults. Freezing only the threads called "awake" for 13 seconds showed the
  recorded failure at once, where load showed it once in 30 runs (`MOO3_RE/tools_scratch/stopthread.py`; `stop.py` freezes the whole program).
* `starve.py` with a path that is not there leaves its busy loops running.
