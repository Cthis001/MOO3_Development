# Handoff: QA report v16 screen fixes (7.14), 2026-12-21

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 7.14). The previous
handoff (functions checked against the port, 8.9 to 8.12): `git show 244c554:handoff.md`.

## What this thread did

Four items from the 100-turn visual comparison (QA report v16). One PR.
No player build was made (cthis: hold the rebuild).

- **Shipyards SHIP DESIGN opens on CURRENT DESIGNS.** The exe's flag
  `0x90b084` starts at 1 (data word), so `0x517320` opens the design
  panel's CURRENT DESIGNS tab: `Tab10006` laid into `Dest0006`, its list
  (`0x517cd0`, `CurrentDesignEntry` lines in `SR000000`) with a design
  picked, its parts in `SDBucket`. The port now does the same
  (`main_screen::current_design_view`, `Hud::current_designs_tab`): the
  armour first, then "01 Life Support" lines, size/class/mission, cost and
  speeds in TOP LEVEL DETAILS, capacity. A click on a list line picks it;
  the NEW DESIGN tab still works. To list parts the sim's
  `fleet::Design` keeps the design it came from (`data`, not hashed;
  `None` in tests' made-up designs).
- **Planets LOCATION map.** Stars are the main map's opening size times
  0.65 (`0x4cc5e9` scales the whole map display by 0.65), no longer
  shrunk again by the fit; measured against cthis's `Planets_location.png`
  (red stars about 10 px at 800x600 in both). Lanes at least 1.5 wide.
- **Victory STATUS.** The ANTARAN X'S box is `b5v_1pb-l`; the port did not
  know the `-l`/`-r` picture suffixes (a quarter turn), so drew nothing
  there. Now handled generally (also the Senate's `b5iii_1pb-l`/`-r`
  boxes and `pic_scrollbar_1pb-r`). The X's descriptions are left off,
  the table's first column says ACTIVITY and a phase line shows only with
  an expedition in it, as the original's screenshots.
- **Foreign matrix.** Checked only (the QA item was retracted): legend and
  links both come from `relation_colour(relation_level(..))`; at turn 100
  the three links are blue, Non-Aggression Pact in the legend.

## How it was checked

- Before/after client screenshots of the turn-100 autosave
  (`MOO3_RE/longrun/AutoSave_00100.gam`) in `C:\Users\c_thi\MOO3_RE\qa16`
  (`before_*`, `after_*`; `after_ShipDesign_pick3` matches cthis's
  original `Shipyard_ShipDesign_CurrentDesign.png` for StrDesCar054 line
  for line). Originals: `MOO3_RE/audit1/Project Screenshots`.
- Tests: `current_designs_show_the_picked_design_and_its_parts` (new) and
  more asserts in `the_victory_tabs_show_status_history_and_expeditions`
  (both need the install). `driver.sh check` with `MOO3_INSTALL_DIR`.
- Decompiles: `MOO3_RE/out/qa16_sd.c` (`0x51cff0`, `0x517cd0`,
  `0x516b40`, `0x517320`, `0x5185f0`), `qa16_words.txt`, `qa16_xrefs.txt`.

## What is left (from v16)

- SELECTED ITEM INFORMATION for the picked part (the original picks the
  bucket's first line and fills it); bucket lines are not clickable in
  CURRENT DESIGNS yet.
- The design tabs' dark shape stays under NEW DESIGN (only the words swap
  colour); MARK OBSOLETE and the three ALL boxes do nothing.
- LOCATION: the original's faint background dots and the picked star's
  name; star glows look a little duller than the original's.
- Which design the original picks first: `0x517320` calls `0x5099a0` with
  the list's count minus one, `0x517cd0` lights the first entry; the port
  picks the first current design (matches cthis's screenshot).
