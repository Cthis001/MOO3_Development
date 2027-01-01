# Handoff: a player left alone always plays on (row 4.20), 2027-01-01

## What this thread did

[Plan, cause and outcome](../../plans/lone-player-clock.md). `a_player_left_alone_opens_the_game_later` failed once in 27 repeats on build ab9716e6.
It was a very rare fault of the game, not of the test. No message and no turn rule changed, `PROTOCOL` stays.

* The last player left tries for 3 seconds to open the game's port and plays on either way. The clock was asked twice in a row, and a player for whom the
  time ran out between the two was treated as one with others to wait for: the network game ended with "The host has left, and another program here
  uses the game's port".
* Now it is asked once. `Successor::open_again` holds that loop, with the clock handed in, and
  `a_player_left_alone_plays_on_whenever_the_time_runs_out` lets the time run out at each look in turn. It fails on the old code.

## How long a lone player can wait to be told

* Whose computer was there all the time: at once if the host left on purpose or its port is free, a few seconds if something holds it, up to
  10 more if the host's computer takes calls and says nothing (`BUSY_HOST`).
* Whose computer has just stood still: about 15 seconds while it looks for the others, and up to a minute only while it has no network. That
  is row 4.20's design, against a second copy of the game, and stays.

## Left

* Nothing of this thread. What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* A wait with more than one outcome asks the clock once in each round and uses that answer for all of them.
