# Plan: a slow way to the relay (row 4.20)

On build 582bcf55, 2 of 40 repeats on a PC at full load failed, and later 1 of 20 more:

* `a_woken_player_asks_again_when_cut_off`: went on alone after 64.1 s.
* `a_silent_host_is_not_waited_for_long`: took over 30 s.
* `a_room_counts_as_taken_when_its_host_answers`: `NoNetwork`, not `Silent`.

## Causes, each shown with the old code

With two busy loops of high priority on the two processors a test runs on, each trip through the relay takes 2 to 10 seconds.

1. **A fault of the game.** An answer counts only if there is one again a second later, since a host that is just leaving can answer.
   When the second question did not get to the relay in time, the first answer was forgotten and the search began again. The log of a
   failed run has four answers of the host, and then the player goes on alone (64.7 s; 3 of 15 runs).
2. **A fault of the game.** A relay that took over 3 seconds to let the player in counted as "no network yet". A player whose network was
   away waits for up to a minute, so one who had been there all the time did too (3 of 3 runs).
3. **The test's clock.** It gave the relay 6 seconds. The game asks again after `NoNetwork`.

## Steps

1. Only a question that fails says that there is no network. One still on its way is waited for; it ends by itself after the relay's 10
   seconds. So the time for the way (`Wait::network`) goes (`ask_in_room`).
2. After an answer, a second question that fails is asked again, for 15 seconds at least. Then the answer counts, unless the relay says that
   the room has closed (`Way::still_there`).
3. Tests: a relay that is slow each time, one that gets slow after the answer, and one that gets slow while the host leaves. They fail with
   the old rules on any PC.
4. The tests wait for the relay to let them in, and check that nothing was given up before its time.
5. In `a_host_in_a_turn_answers_a_knock` the other player says that they are there, as a real one does; the host gave them up after 15 seconds.
6. Repeats at full load, protocol document, plan row, handoff.

No message changes, so `PROTOCOL` stays.
