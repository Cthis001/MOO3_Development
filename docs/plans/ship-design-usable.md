# SHIP DESIGN usable from the client (row 8.7)

Goal: name, build, mark and unmark ship designs in Shipyards with the mouse
and keyboard alone, and see each result at once, as the original does.

## What is wrong now (seen in the client, KLACKON turn 200 and a new game)

1. Obsolete designs are listed without "(obs)", and MARK OBSOLETE shows
   nothing until the turn ends, so it seems dead; so does a second press.
2. NAME takes no typing. The letters act as hot keys and can close the screen.
3. CONFIRM DESIGN leaves a blank panel, with no word that it worked. The
   design is in no list until the turn ends.
4. CONFIRM DESIGN is grey on an overfull hull. The original leaves it lit and
   says THIS DESIGN IS INVALID.

Cause of 1 and 3: the original does a design order at once on the local game
and logs it for the turn (`0x6faf70`). The port only queues it.

## Steps (tests first in each)

1. **Session shows this turn's design orders.** `Session::view()` gives the
   screens the state with the queued AddDesign, SetDesignObsolete and
   DeleteDesign orders done. The true state, its hash, the record and the
   orders sent over the network stay as they are. `queue` keeps one mark per
   design and drops it when it is what the state has already.
2. **CLEAR QUEUED and Shift + MARK OBSOLETE** (also controls audit, fault 5)
   take the ships off the planets' queues on the screen at once, by the same
   rule as the sim's and in the order given: ships queued earlier this turn go
   too, ships queued again afterwards stay.
3. **CURRENT DESIGNS**: "(obs)" after the name in the list only; NONE when
   it is empty; the picked line stays where it was after a mark.
4. **NAME**: a text field of 20 characters with the original's keys. It keeps
   what was typed through size, class, mission and part changes; AUTO-BUILD
   and opening the tab replace it. No letter is a hot key while it has the
   focus.
5. **CONFIRM DESIGN**: the typed name goes in the order; THIS DESIGN IS
   INVALID when it may not be built or has no name; the DESIGN CONFIRMED
   strip and the emptied panel after it.
6. **DISCARD CHANGES?** when parts were changed and the player leaves.
7. **Check in the client** against the original: a loaded save and a new game,
   by clicks and typing, over END TURN and after saving and loading.
8. Docs: `ui-layouts.md`, `original-bugs.md`, row 8.7, `handoff.md`.

No order changes its form, so the network protocol number stays.
