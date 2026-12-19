# Plan: in-game screens from QA report v14 (plan row 7.13)

QA v14 tested main c1a8499 on the turn-100 save (`MOO3_RE/longrun/AutoSave_00100.gam`).
Each item was first checked on main db1ef2c+ (PRs 428-435) with
screenshots in `MOO3_RE/qa14`.

## Already fixed on main (no work)

* Technology INFORMATION pane (PR 430).
* Foreign Office in-box portraits and the Foreign Matrix portraits and lines (PR 420).
* Planets LOCATION bright stars at the original's scale (PRs 419, 431).
* Shipyards FLEETS: the ships pane fills on selection, DISBAND / SCRAP
  TASK FORCE (PR 435).
* Encyclopedia Welcome pane (PR 429); Orion Senate chamber picture
  (PR 426); Game Menu New Game and Race Picks (PR 424); the System
  screen (PR 434, leftovers stay on row 7.12).
* Multi-Player IP: the port fills it from its own `lastIPAddress`.
* Income +38 against +36 is row 7.4's.

## To do, in order, one PR each

1. **Galaxy map.** Trace which stars the original names and in what
   colour, and the lanes' colour; draw them so. Keep the map inside the
   main frame (the port draws stars and lanes in the side bars).
2. **SitRep at load.** The original shows the loaded turn's news. Trace
   where the save keeps the sitrep items and import them, or rebuild them.
3. **Turn end.** The "Resolving Remaining Space Combats" screen between
   turns: trace its layout and when it shows, and show it.
4. **Victory HISTORY graph.** Trace what the save keeps per empire and
   turn, keep that history in the port (import and each turn), and draw
   the graph, its Y scale and Show Grid.
5. **Technology SELECTED ITEM OVERVIEW.** Trace what fills it (picture,
   text, weapon stats) and fill it.
6. **Planets LOCATION lanes.** Draw the lanes on the location map.

Each: trace in Ghidra (output in `MOO3_RE/out/qa14_*.c`), port, test,
screenshot, write-up in `docs/reverse-engineering/ui-layouts.md`. Any
original bug kept goes in `docs/original-bugs.md`. The last PR adds plan
row 7.13 and replaces `handoff.md`.
