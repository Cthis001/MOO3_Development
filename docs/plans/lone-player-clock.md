# Plan: a player left alone plays on whenever the time runs out (row 4.20)

In the checks of build ab9716e6 `a_player_left_alone_opens_the_game_later` failed in 1 of 27 repeats, on a PC at 97 % load: after 60 seconds the
player had been told nothing ("not told: []"), and the log said "cannot take over: ... address in use". No other repeat has that line.

## Cause, read in the code

The last player left tries for 3 seconds to open the game's port and then plays on either way. `Successor::host_again` asked the clock twice in a
row: "is the time up, and am I alone?", then "is the time up?", which is meant for a player with others to wait for and ends the network game.
If the time ran out between the two, the lone player got the second answer. So it is a fault of the game and not of the test, and a very rare one:
the two looks are nanoseconds apart unless the PC takes the processor away just there.

In play: the host is lost while its port is still held, and instead of playing on alone the player's network game ends with "The host has left,
and another program here uses the game's port".

## Steps

1. The loop that opens the port becomes `Successor::open_again`, with the clock handed in. A test lets the time run out after the first look at the
   clock, the second, and so on. It has to fail on the old code.
2. One look at the clock for both cases.
3. Look for the same double question elsewhere in `moo3-client` and `moo3-net`.
4. Check the first guess: a computer taken for one that just woke looks for the old host for a minute.
5. Handoff.

No message and no turn rule changes, so `PROTOCOL` stays.

## Outcome

* The test fails on the old code at the second look, with the line of the failed run, and passes now.
* The same double question is nowhere else: every other wait asks once in each round.
* The first guess is not the cause. With a computer that has just stood still the same test ends after 7 seconds with "this computer lost touch with
  the host": a port that takes calls counts as a host there (4.20). It is neither silent for a minute nor does it log that line, and the
  test's computer is set to have been there all the time.
