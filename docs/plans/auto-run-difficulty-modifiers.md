# Plan: no difficulty modifiers for a person's empire under auto-run (rows 9.100, 7.8)

On Medium and harder the original gives a person's empire played by auto-run no `DifficultyModifiers`; the port
gives it the computer players'. Found by the comparison of whole games
([whole-games-auto-run.md](whole-games-auto-run.md)). On Easy the row does nothing.

1. Read in the original's code who gets them: a computer empire, a person, a person under auto-run, and in network
   games a person who left.
2. Failing tests for each case, then the port does the same. The state has to know that the computer plays a
   person's own empire: a mark on the empire (`Empire::auto_run`), made with the game and gone once the empire is given to
   anyone.
3. The start of an auto-run game changes, not a turn's rules: the next `PROTOCOL`, a `PastRules` field about the
   start, tried in `SaveGame::replay_started`, and a kept save that starts under auto-run.
4. Notes, `original-bugs.md`, plan rows, handoff; all tests, `driver.sh parity`; merge on green (Windows and Linux).

## In the original

`0x685450` fills every empire's modifiers. It adds the difficulty's row when the slot is not the local
player's (`[0x9d8d94]+2`) **and** its type in the player table (`+4`) is 3 or more. The types: 0 empty, 1 a person not set up yet,
2 a person, 3 a computer this machine runs, 4 one that another machine runs (`0x4adaf0`, `0x4adbf0`; guests have every
computer empire as 4).

| Empire | Type | `DifficultyModifiers` |
|---|---|---|
| Computer player, New Orions, one that broke away | 3 (4 on a guest) | Yes |
| A person playing | 2 | No |
| A person under auto-run | 3 (`0x4aab60`) | No: the local slot, on turn 1, between and on the auto-run turn |
| A person back from auto-run | 2 (order 100, `0x61cda0`) | No |
| A person who left a network game | 3 on the host (`0x4c6ac0`) | Yes, on the host |
| A save of a network game loaded alone: the other people's | 3 (`0x4ac6c0`) | Yes |

Two cases where the original's machines disagree, so that they fall out of step on Medium and harder:

* **A player drops with two or more others left.** Only the host changes the type; no code was found that tells the other
  guests, for whom it stays 2 (read from the code, not seen running). So the host's game gives the empire the row and theirs does not.
* **Auto-run in a network game** (`0x4aab60`: type 3 on the player's own machine, 4 on the others). Theirs gives none, the
  others give it. The box is hidden in network games, so it does not come up.

## In the port

`Empire::auto_run`, set by `StartGame::new_game` for a person whose empire starts as the computer's. `SetController`,
`HandOver` and a `ShareTurn` that ends the auto-run clear it. A player who left has their empire handed over by
`SetController`, on every machine in the same turn, so all of them follow the original's host. The first of the two
faults is therefore not copied: it would stop the game. `PastRules::auto_run_gets_bonus` is the start as it was.
