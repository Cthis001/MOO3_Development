# Plan: a loaded save's colonies (row 7.14, QA items 344 to 346)

The long game's turn 100 save, loaded in both games, showed three differences on the colonies of the
Human player: the unrest factors, a Space Port that was "already built" in the port, and Deanton IV's
production and expenses (345 and 1066 in the original, 198 and 495 in the port).

## Steps

1. See if the differences are still there on main, from the state a load gives.
2. Trace each to its cause in the original before changing anything.
3. Tests first: the factors of the three planets, a leader's share, a queued spaceport's line, the
   factors' names.
4. All tests with the install, notes, plan row, handoff, one pull request.

## Outcome

* **344, unrest factors: a fault.** Loading fills the original's modifier lists without weighing
  piracy, which the next turn does; the port weighed it at once. The port also left out leaders and
  events as causes and showed the bare tags. Deanton IV now has HighTax, Human, Leader Effect, and
  Psi Leonis V and VII Human, Leader Effect.
* **345, the Space Port: a fault of the list only.** Psi Leonis VII has spaceports and one more
  queued, with 2 turns to go in both games. The port hid it because it names a region; the original
  lists it with the planet's improvements.
* **346, Deanton IV: chance.** The viceroy plans as a loaded turn opens, by dice. Over 40 seeds the
  port picked a mine, a factory, research and others. With a research area it gives 345 production
  and 1066 expenses, and 8 and 13 turns for the Mobilization Center and the Commodities Market: all
  four of the original's figures. With Soil Enrichment it gives the 198, 495, 4 and 8 QA saw.

No turn rule changed, so the network protocol stays as it is.
