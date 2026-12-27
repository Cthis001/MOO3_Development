# Plan: a war that has ended still shows as one (rows 7.14 and 8.4)

QA item 325, Trilarian game: "Our war with the Tudu Empire has ended." on turn
36, yet the Foreign Matrix keeps its red line and the in-box its red frame
through turn 50. The Victory screen says No War No Peace on turns 37 to 42 and
At War from turn 43.

## Cause

* The matrix's line and the in-box's frame ask one function (`0x42f1d0`): at war
  by the stance (`+8`) **or** by a declaration of war held (`+0x1c`). Victory
  prints the stance alone. The port reads the same.
* When a war lapses the original sets the stance to 2 and deletes the declaration
  (`0x5b2656` to `0x5b2664`, in the relation's turn `0x5b2420`). The port only set
  the stance, so the declaration stayed for good.
* It is more than a mark. `keep` (`0x5b2b90`) holds no treaty and no trade
  agreement while a declaration is held, so the two could never sign either again,
  and FOREIGN MATRIX went on listing the empire under "I am at war with".

## Steps

1. A failing test: a declared war that lapses keeps no declaration.
2. Drop the declaration as the war lapses, and one an earlier build left behind,
   at the relation's next turn.
3. `PastRules::ended_wars_stay_declared` for turns saved earlier; the next
   network protocol and its kept save.
4. See on QA's save whether a new war began on turn 43.
5. Check the original's autosaves: no pair has a declaration without a war.
6. Parity floors, the tests, before and after pictures of the matrix.
7. Notes, plan row, handoff, PR, merge on Windows and Linux.
