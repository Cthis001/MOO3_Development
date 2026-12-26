# Plan: a save from late in a long game loads quickly (row 7.1)

QA, 2026-12-25 (build 787f9cf): the turn 230 autosave of a large game with eight computer
players took 89 seconds to load. The file is 4 KB.

## Cause (measured 2026-12-25, main 494e69b, release build)

Loading plays every turn again. QA's save takes 87.7 s on the Windows PC; a new game of the
same size is on screen in 3.0 s. The turns get slower as the empires grow, so the wait
grows faster than the turns do (`moo3-headless --seed 3 --time`, eight computers):

| Galaxy | 50 turns | 100 turns | 200 turns |
|---|---|---|---|
| D, 50 stars | 2.0 s | 7.3 s | 34 s |
| E, 100 stars | 2.3 s | 8.3 s | 54 s |
| A, 150 stars | 3.5 s | 12.9 s | 67 s |

A player who comes back into a network game waits for the same replay, and says nothing
meanwhile: the host drops them after 15 seconds (`DROP_AFTER`).

## The fix

A save keeps its start and orders as now, and also the state before its last turn. Loading
takes that state, plays the last turn, and compares both hashes with the saved ones.

* **Before** the last turn, not after: a loaded game opens with the last turn's reports, which
  need the turn, and the turn proves the state right by the check there already is.
* **The orders stay the save.** A state that does not read is passed over and the turns are
  played again as before. So a new field in the state costs one slow load, never a save.
* **No version number to keep.** The state names its fields, and what is read must give the
  very same bytes again. A build whose state is laid out another way finds out by itself.
* Not chosen: faster turns alone (the wait would still grow with the game); a state every so many turns
  (more to write, and still turns to play); keeping old layouts readable (a second history
  beside `PastRules`, for a state that changes most days).

## Steps

1. `GameState::to_snapshot` and `from_snapshot`; a test that a played game comes back equal in
   every field, and that a state with a field missing or added is refused.
2. `SaveGame::stored`, version 22 and protocol 44 (`Resync` sends saves), a kept save. Tests:
   the stored state is used; a damaged, foreign or wrong one falls back; saves of every
   earlier build still load.
3. The client's saves and autosaves: the small file at once, the state added on a thread.
4. Network: a resumed game sends its stored state, and the host makes one for a player who
   comes back.
5. A panel with the turn being played while a load runs, also from `--load`.
6. QA's save before and after; a loaded game played on beside the unloaded one; docs, plan
   row, handoff, pull request, merge on green Windows and Linux.

## Outcome (2026-12-25, release build, the PC busy with other work)

* QA's turn 230 save: 88 s, as before, but with the window open and counting. The autosave of the next
  turn opens in 6.5 to 10 s, where a new game of that size takes 7 to 9 s at the same time.
* QA's game played on to turn 232 after the slow load, and after a quick load of its turn
  231, wrote the same saves byte for byte, stored states included; so did turn 233 from two quick loads.
* The state is 0.4 MB on turn 1 and 2 to 4 MB late, made and read in 0.1 to 0.6 s.
* Saves of every earlier build kept in `crates/moo3-net/tests/saves/` load as before.
