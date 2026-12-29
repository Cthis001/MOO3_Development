# Plan: a woken player and a host that is just leaving (row 4.20)

`net::tests::a_woken_player_takes_over_with_the_others` failed once on GitHub's Windows machine (the run of PR 773): the woken
player, first in line to host, stopped with "the others went on without this computer", though the host had left.

## Cause

A host's turn thread dropped its players' connections first and its door after them. A player who had just woken knocks as soon as it
loses the host. If it came in between, the door still answered, and the player took the host for one that plays on.
On a slow computer players can meet this. Shown with the old code in two ways:

* With 20 ms between the two, the test fails every time (9 of 9 with 20, 100 and 300 ms), at the same place with the same message.
* Without any change, 12 copies on two processors with 4 busy loops: 14 of 36 fail.

## A second failure

`a_host_that_slept_and_was_not_replaced_plays_on` failed once in 28 repeats on the build PC, with the same message, though nobody had taken over.

* Another test at the same port is unlikely: Windows gives out ports in turn, about 900 were used in 85 seconds, and a freed one came back
  after some 16,000.
* A connection to a closed port of the same PC can meet itself: 2 of 13,288 did, with 300 callers at once and busy processors. It
  looks like a host that answers. 56 traced runs of the tests did not show it, so that this was the cause is likely and not proven.

Only a player on the same PC as the port can meet this, so hardly a real game. The second knock would nearly always have caught it too.

## Steps

1. A leaving host shuts its door before it lets go of its players.
2. That does not cover a host whose program is ended from outside. So an answer to a knock counts only if there is one again a second
   later (`STILL_THERE`, in `Way::knock`), for ports and rooms, woken guests and woken hosts. Who is really given up hears it a
   second later than before.
3. A test in which the host takes the knock and is then gone.
4. The other sleep and wake tests read for the same weakness. The tests that open a relay's room
   themselves try again when a busy PC holds it up, and one no longer counts on the relay answering within 3 seconds.
5. A connection that leads to itself is none (`met_itself`), for a knock and for joining a new host.
6. Repeats on two processors, protocol document, plan row, handoff.

No message changes, so `PROTOCOL` stays.
