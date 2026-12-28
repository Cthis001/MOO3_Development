# Plan: an original save keeps its race picks (row 7.5)

QA copy B, 2026-12-28: a game begun in the original as Klackon with custom
picks and loaded in the port plays on with Klackon's own picks (food 32 against 26).

## Cause

`original::empires` reads an empire's race from the header's race tag alone and
takes the race table's picks. The save has more: `SPECIESV` holds each empire's own race
record (`0x6cb3a0`, numbered slot + 4) with its modifiers and the names of the picks taken
(`+0x68`, `+0x74`), written by `0x6cb5c0` for every race, changed or not.

## Steps

1. Make saves in a copy of the original with custom picks, turns 1 to 5, and read their
   records. Read the records of every save at hand: do computer empires ever differ from
   their race's own picks?
2. Read the picks out of the record. Where they are not the race's own, the empire gets a
   `CustomRace`, as a new game with those picks does. Tests first.
3. The turn 1 figures (production, military grants): the same cause, or the viceroy's dice?
   Load with and without the fix, over many seeds.
4. Games begun in the port from such a save before this keep playing by the race's own picks
   (`PastRules`), protocol 81, `rules-81.moo3save`.
5. `driver.sh parity`, the tests, docs, handoff, PR, merge on green Windows and Linux.
