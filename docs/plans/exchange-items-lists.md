# Plan: the Exchange Items lists (8.4, 9.18)

**Goal:** SELECT ITEMS TO TRADE offers the original's items in the
original's order, on both sides.

**Before** (QA on the original's turn 200 save, with the New Orions): the
player's planets begin Solocka I, Drakka, Tania where the original begins
Voross IV, V, I, II, Achird II, I, III, V; the New Orions' planets are
missing; their technologies begin with miniaturizations where the original
begins Hard Beam, Autofire Hard Beam.

**What the original does** (traced first, see `diplomacy.md`, "The order of
the lists"):

* the pane (`0x430850`) shows the four lists of `0x5bcd40` as they are:
  nothing sorted, nothing left out for not being seen;
* planets (`0x5b9630`) come from the empire's own list (slot 181,
  `0x6763b0`): its sectors, their systems, their planets, as it gained them.
  The port has that order in `Empire::holdings`;
* technologies (`0x5b9cb0`) come from `0x55bfe0`, which walks the map of
  technologies by id, the last letter counting most.

## Tasks

1. Print both lists from the real save, and hold them against QA's names.
2. Failing tests, invented fixtures: planets in the order held, one gained
   since the last turn at the end; technologies by id; the pane lists planets
   the player has not seen.
3. `exchange::planets` walks the holdings, `exchange::technologies` the ids;
   the pane drops its filter. The computer empires draw from these same
   lists, so their draws change with them, as they should.
4. Side check: whether `EmphasisModifiers` and `MissedByModifier` are read one
   row off, as `SpyNames.txt` is (`spies.md`).
5. Print the lists again, run the checks, update the docs, the plan's rows and
   `handoff.md`, open the pull request.
