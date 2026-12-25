# Plan: saves from the build before load again (row 7.1)

QA, 2026-12-25: build c88841e says COULD NOT LOAD THAT GAME to an autosave of
7d02dc3 (KLACKON turn 200, one turn played). Both write save version 19.

## Cause

Not the layout: #566 (c88841e) changed no byte of it. A save holds the
start and each turn's orders, and loading plays the turns again and compares
each turn's state hash. #566 changed a rule (the order migrants leave in), so the
turn comes out different and the load stops (`LoadError::Diverged`). Every
change to the turn's rules does this to every save made before it.
`docs/decisions/save-format.md` had accepted that.

## Steps

1. A game on the made-up rules in which the order of the systems matters
   (`crates/moo3-net/tests/saves.rs`), and a save of it written by 7d02dc3 and
   one by c88841e, kept in `crates/moo3-net/tests/saves/`. The first must fail
   to load on main.
2. `moo3_sim::PastRules`: the rules of earlier builds the turn can still play
   by; the first is migration by star number. A replay whose turn comes out
   different tries that turn by each of them. No tag in the file is needed, so
   the version 19 saves of both builds load, and so does one begun in the old
   build and carried on in the new.
3. The guard: the test loads every kept save, and the newest must load by
   today's rules and be named for today's `PROTOCOL`. A change to the turn or
   to the layout fails it until the numbers are raised and a new save is kept.
4. Network play: check what the handshake compares. (Found: `PROTOCOL` alone keeps
   builds apart. #566 raised it; #563 changed rules and did not, so its build and
   the ones before it, all 22, would play together and fall out of step.)
5. Check on real saves with the original's rules; write-up, handoff, PR, merge
   on green Windows and Linux.
