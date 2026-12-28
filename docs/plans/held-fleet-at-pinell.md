# Plan: does a fleet without orders fight as in the original? (row 8.1)

QA, 2026-12-28, save `qaB_landing_orig_t202`, Pinell under Control Combat with no
orders: the original's first shots come 12 to 17 seconds in and VICTORY! at
41; build 1be81305 seemed to stand idle for the 60 seconds filmed. Later QA
found build 6c954e47's ships do fight: first shots at 21 to 27, VICTORY! at 54.

## Steps

1. Read what the original gives a controlled task force that has no orders.
2. Play the battle with many dice by both builds' rules; note the first shot,
   the end and where the fleet starts.
3. Film both builds in a window as QA did, the countdown beside the time.
4. Look at what could delay a battle: LOAD GAME against `--load`, a slow computer.
5. Change a rule only if a time falls outside the dice. Write it down either way.

## Found: nothing to change

* **The rule is the same.** The original gives a controlled task force detection
  and firing at anything in range, and no movement (`0x5434e0`). It does not go to
  the enemy. The base's fighters come to it, and its own go on to the planet. The
  same goes for either side somebody controls, in a network battle too; a side the
  computer leads attacks.
* **The times are chance.** 48 dice each, all won with no ship lost. Seconds:

| | First shot | Decided (VICTORY! 5 later) |
|---|---|---|
| 1be81305, from a corner (25) | 12.9 to 24.4, mean 17.0 | 42.8 to 55.8, mean 46.8 |
| 1be81305, from a side (23) | 8.5 to 15.1, mean 11.9 | 30.9 to 43.1, mean 37.0 |
| 6c954e47, from a corner (25) | 11.7 to 23.6, mean 15.7 | 41.3 to 53.3, mean 44.9 |
| 6c954e47, from a side (23) | 7.6 to 13.0, mean 10.7 | 31.1 to 42.0, mean 35.7 |

  The original's four battles read from its memory on 2026-12-27 had the first shot at
  9.1 to 16.2 and were over at 34.2 to 44.2. VICTORY! by 41 seconds comes in 12 of the 23
  dice from a side, and in none from a corner.
* **The port plays the same battle every time a save is opened anew**, so one save gives
  one time for each build. This one starts in a corner. By the rules of 1be81305 it
  has its first shot at 19.7 and is decided at 55.8, the longest of the 48; by those of
  6c954e47 at 16.6 and 46.1.
* **Build 1be81305 filmed here** the way QA did: shots in the picture only from
  about 21 to 27 seconds after COMMIT, at its left edge, then nothing until
  VICTORY! at about 61. A film of 58 seconds ends before it, and pictures some seconds
  apart easily miss the shots.
* **LOAD GAME and `--load`** open a save by the same code (`load_game`).
* **After COMMIT the turn is played again**, with the picture standing at 10:00: about
  1 second here, about 4 where QA filmed (54 seconds of countdown in 58 of film). That
  is why QA's times are a few seconds later than the battle's own.
