# Plan: a save of 40ec0b2 loads again (row 7.1)

A player's save (PSILON turn 52, a new game, written 2026-12-24) does not load:
"turn 1 came out a73f4fe1e3ba28f6, the save says b875f1a2d4e615ee".

## Cause

The save is whole. 40ec0b2 (#553) plays all its 51 turns. 7297120 (#557) then
made new ground units train once, not twice, on the turn they are made, which
changes turn 1 of a new game. #567 kept the earlier migration rule but not this
one, and `save-format.md` put the turn 1 stop down to #563 alone.

## Steps

1. A save of the test game written by 40ec0b2,
   `crates/moo3-net/tests/saves/rules-22-40ec0b2.moo3save`. It must fail at turn
   1 before the fix.
2. The two builds between them changed rules too, unannounced: 3eb3667 (#558,
   gifts) and 7d02dc3 (#563, people settled over). The player's save uses neither
   but the test game stops on the second, and an entry of `PastRules::ALL` stands
   for a whole build. So three fields, `before_old_claims`, `gifts_cost_giver`
   and `recruits_train_twice`, and an entry for each build.
3. New turns play as before, so `PROTOCOL` stays.
4. Load a copy of the player's save in the real client, and its autosaves.
5. Handoff, PR, merge on green Windows and Linux.
