# Plan: saves from older builds open as fast as new ones (row 7.1)

A turn 340 save written by af8b3b25 (protocol 138) took 10 s of processor time to open there, 25 s in 0d6185e2 (145) and
50 s in df588ca1 (153). A load plays the last turn again from the stored state. When it does not come out as saved,
the turn is tried by each earlier build's rules (`PastRules::ALL`), the newest first, about 4 s each late in a game. So every new
rule makes every older save slower.

**Does a save tell its protocol?** No. It holds the format's version (24 covers protocols 145 to today, 23 covers 91 to 144) and a
build id that has never changed. Starting further down the list by the version was not chosen: two rules can give a turn the same hash and
differ in what the hash leaves out, so another order could open a save to another state.

## Steps

1. Measure the save on the Windows PC with main's build: wall time, processor time, memory.
2. Saves of today and before, without touching the order:
   * leave out rules that cannot play the turn otherwise than one tried already (`PastRules::in_a_turn`): those of 1.3 in a
     game of the original's, and those asked only while a game's first state is made;
   * try the rest side by side, four at once, and take the first in the old order that fits.
3. Saves from now on: `SaveGame::record` notes, with a check sum, in the spare end of `SaveGame::build` how many entries `PastRules::ALL` had. A later
   build tries those rules first, and the whole list after them. The layout stays as it is, and so do `VERSION` and `PROTOCOL`.
   In a network game the guests get the same bytes, so that every machine tries the same rules first.
4. Tests: the left-out fields change no turn, by every build's rules; side by side gives the first that fits; a save tells its rules.
5. Measure again. The 247 older saves (`MOO3_RE/saves134/go.txt`) must open, each to the same state as with main's build.
6. Save-format notes, handoff, pull request.
