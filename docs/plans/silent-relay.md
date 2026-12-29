# Plan: a woken guest and a relay that is slow to answer (row 4.20)

`net::tests::a_woken_player_finds_its_room_late` failed once in 60 repeats on a busy PC (commit 64c3482e): the woken guest
went on alone, though its host was in the relay's room. In another repeat the relay, on the same PC, left the test's own first
question unanswered for 10 seconds.

## Causes, each shown with the old code

1. **A relay that takes connections but says nothing** used up the 15 seconds: 10 for opening the room and 10 for the
   question. The guest then went on alone, with the same message as in the failure. A first
   fix that only restarted the clock when a connection failed left 2 seconds when the relay woke at 13; one run in 40 showed it.
2. **The time counted from when the PC had a network**, not from when it reached the relay. If that came late, 3
   seconds were left for the answer.
3. **The question was asked once.** One lost answer used up all the time that was left.

Why the PC left the relay's connections unanswered is not known. 360 runs beside 30 busy programs did not show it (slowest answer
1.3 seconds), nor did 20 runs at the lowest priority. The output of the failure has no times, so that it was the first of the
three is likely and not proven.

## Steps

1. A test for each of the three.
2. A relay that is not reached, or does not answer, counts as no network yet: the time for an answer starts when a question is in the
   room. The relay itself is waited for a minute at most.
3. In a room the question is asked again every 3 seconds, and the ones before go on waiting.
4. The tests say when a guest went on, and their own room is opened again if a busy PC holds it up.
5. Runs under load, protocol document, plan row, handoff.

No message changes, so `PROTOCOL` stays. The woken host looks in the same way (`Way::knock`), so this helps it too.
