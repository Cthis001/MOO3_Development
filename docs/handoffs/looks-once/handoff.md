# Handoff: a woken host looks for its players once (row 4.17), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/looks-once.md). `who_comes_back_hears_how_the_turn_stands` failed once at full load on 99c93d67. It was a fault of
the game (since row 4.17), and the test left it to the PC's speed whether it showed.

* A host whose computer stood still for 11 seconds looks, once its last player is lost, whether the players went on without it. That takes 15
  seconds or more, with its door shut and nothing told. It did so again for the same stop when a player who had come in since left, within a minute.
* Now a stop is settled while the host has nobody at its table: it looks once, and never for a player who came in after the stop.
* The old test plays a host that is there all the time, so that is set and not measured. `Awake::after_a_stop`, for tests, no longer
  notices real stops of a busy PC.
* No message and no turn rule changed; the protocol number stays 119.

Measured with `starve.py` (12 copies on two processors with two busy loops of high priority): the old code, its host set to have just stood still,
failed 6 of 12, one with the reported words; the new code passed 12 of 12, and the new test 6 of 6. On the old code the new test fails.

## Left

* While a host does look for its players (15 seconds, a minute at most), its player is told nothing until it is done. That is row 4.17's design: it cannot yet
  say whether they left or gave it up.
* Not tried between two PCs with a real sleep.
* What [the thread before](../right-reason/handoff.md) lists under "Left" stands.
