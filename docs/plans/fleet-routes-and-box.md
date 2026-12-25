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

Done 2026-12-24.

* **Why the route differed.** An empire may pass any star where it still has a
  system object, and that object lists its regions on planets nobody owns.
  KLACKON people lived on Keoan VIII when another empire settled the planet.
  The original then takes only the new owner's own regions off a list, so
  KLACKON stay listed at Keoan and pass it, though at war with its holder. The
  port did not read that list from the save, nor keep it in play. The fault was
  in what `passes()` knew, so computer empires' routes change too.
* **Route now.** Drakka, Keoan, Tania, Achird, Tegmine in 9 turns; Drakka,
  Tarsin, Que, Jobe in 7. Both as QA saw in the original.
* **Second try.** The port's last fallbacks are replaced by the original's
  flags 0: known lanes past anyone, off the lanes at 20 times the cost.
* **Save comparison.** 70 turns of the long run: gross production exact for 191
  of 654 empire turns (192 before), region unrest for 289 (288). Every other
  count is the same. Turns 196 to 200: no change.
* **Other games change.** Computer empires settle and send ships differently
  once somebody has been settled over. Two seeded tests of the military
  adviser (`tests/systems.rs`) had enemy outpost ships at one of its stars by
  turn 20 and now send them home first (`send_home`).
* **Fleet box.** Traced and ported; `ui-layouts.md`, "Ship pictures and the
  fleet panel", has the rules and what still differs. The port's pictures of
  Drakka's box agree with QA's notes on the lines, colours, details, buttons,
  scroll bars and place.
