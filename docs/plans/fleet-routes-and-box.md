# Fleet routes and the star map's fleet box (rows 9.63 and 7.14)

From QA on the turn-200 KLACKON save, original against port:

* 14 Short Flot at Drakka, pointer on Tegmine: the original goes by Keoan,
  Tania and Achird in 9 turns, the port by Tarsin, Que and Bleoberis
  in 10.
* The fleet box differs in its rows, details, picked lines, buttons and place.

## Steps

1. Print what the save holds along both ways: planets, holders, treaties,
   explored stars and each leg's cost.
2. Read the route tree (`0x6d3520` and what it calls) and the map's own calls
   (`0x44d290`) in the program. Name the root cause before changing anything.
3. A failing test for the route, then the fix. The save comparison before and
   after, since computer empires use the same tree.
4. Trace the box: how it opens, its row template, its details, its buttons and
   how lines are picked.
5. A failing test for each rule a test can hold, then the fix.
6. Pictures of the port: Drakka's box before and after CLEAR AI ORDERS, and
   with the pointer on Tegmine.
7. `ai.md`, `ui-layouts.md`, the plan rows, `original-bugs.md` if one is kept,
   and the handoffs.

## Outcome

(Filled in at the end.)
