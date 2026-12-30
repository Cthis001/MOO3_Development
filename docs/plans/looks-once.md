# Plan: a host that was held up looks for its players once (row 4.17)

On build 99c93d67, with the PC at full load, `who_comes_back_hears_how_the_turn_stands` failed in 1 of the first 6 repeats: the host was not told
within 20 seconds that a player who had come back was gone again (`no [Left { empire: 2 }] in [Open, Back { empire: 2 }]`).

## Cause, read in the code

`Open` just before `Back` says that the host's door had been shut and opened again. Only a host that takes itself for one that stood still
does that (`Door::went_on`, 4.17): it has lost its last player, and looks for 15 seconds or more whether the players went on without it.

It asks whether it stood still for 11 seconds or more at some time in the last minute (`Awake::just_back`), whoever has come and gone since. So:

* it looked once, found nobody and opened again; a player came in, and left; it looked a second time for the same stop;
* a host that stood still with nobody at its table looked too, once a player had come in and left.

In play: for 15 seconds or more after such a player leaves, the host is not told, and that player cannot come back in, as the door is shut. Whoever
came in after the stop has not given the host up, so there is nothing to look for.

## Steps

1. A test that fails on the old code: a woken host whose player left takes a player in, who leaves and comes back.
2. While a host has nobody at its table, whatever stop it had is settled (`Awake::settled`): either it has looked for its players, or it had none.
   A stop with somebody still at the table counts as before.
3. The old test plays a host that was there all the time, so that is set (`Awake::always`, as in PR 820, word for word) and not left to how busy the PC is.
4. The old and the new build with the thread that watches for a stop frozen, and repeats under load.
5. Protocol document, plan row, handoff.

No message and no turn rule changes, so `PROTOCOL` stays.

## Outcome

A search takes about 17.5 seconds on a free PC, and the test waits 20. The old code with a host set to have just stood still, 12 copies on two
processors beside two busy loops of high priority: 6 of 12 failed, one with the reported words and five at the first search. The new code: 12 of 12
passed, and the new test 6 of 6. The new test fails on the old code. Freezing the watching thread (step 4) was not needed: setting the stop shows the same.
