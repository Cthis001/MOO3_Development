# Handoff: in-game screens from QA v14 (7.13), 2026-12-19

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md) (row 7.13). Older handoffs:
`git show 1d52d92:handoff.md` (save import 7.5, Shipyards FLEETS 7.10,
Star System screen 7.12), `git show 4daaa90:handoff.md` (7.11, QA v10),
`git show aeb72f9:handoff.md` (7.10), `git show fbb33bd:handoff.md`.

## What this thread did

QA report v14 tested main c1a8499 with a turn-100 save
(`MOO3_RE/longrun/AutoSave_00100.gam`; the player is HUMAN, home Urna).
The thread checked each item on current main with screenshots
(`C:\Users\c_thi\MOO3_RE\qa14`), wrote the plan `docs/plans/qa14-screens.md`
and opened one PR per item that was still open:

| PR | Item | What changed |
|---|---|---|
| 436 | Galaxy map | Star names by the original's rule (`0x565380`): a star is named once the player explored it or met an empire holding a planet there, white when unheld, in the holder's colour, the player's when shared, grey with several others. Only the player's own planned routes are drawn. The map, its stars and lanes stay inside the 800 by 600 frame (they were drawn into the black side bars). |
| 437 | SitRep | A loaded original save shows its turn's news from `SITREPSV`, with the links' names (`<H>#Kind#Name<H>`) as plain words. |
| 438 | Turn end | After a turn with no battle of the player's, the combat scheduler's `waiting` panel says "Resolving Remaining Space Combats" (`SCHWAIT0`) for 0.8 seconds. |
| 439 | Victory HISTORY | The sim keeps a power graph snapshot each turn (`Events::history`, not hashed) and reads a save's from `POWERGSV`. The tab draws the graph (`0x45f4c0`): lines per empire, axes, grid, Y scale, turn arrows with Shift and Ctrl, Graph By, and the turn data box. |
| 440 | Technology | Selected Item Overview shows the first research item until another is picked, as the original's list fill presses it (`0x459463`). |
| 441 | Planets LOCATION | The map draws the lanes and off-road links the player knows. |

All six are assigned to cthis and wait for cthis's yes to merge. Merge
only on green CI. PR 437's macOS job was cancelled at the 15-minute
limit and has been re-run.

## Notes for the next thread

- Each PR is branched from main 1d52d92 on its own; they touch some of
  the same files (`main.rs`, `main_screen.rs`, `ui-layouts.md`), so after
  the first merges the rest may need `git merge origin/main` and a
  conflict fix.
- `moo3-data`'s `every_section_reads_exactly` fails on this PC with
  `MOO3_INSTALL_DIR` set, on main too: the install's own
  `SaveGameFiles\AutoSaveHistory\AutoSave_00001.gam` was overwritten on
  2026-12-17 by a new game in the original. Row 7.4 already lists it.
- Ghidra string addresses: the strings file `MOO3_RE/out/strings.txt`
  gives file offsets; in `.data` the address is the offset plus 0x401c00
  (`txtLabel` at offset 0x4fc626 is 0x8fe226).
- `crates/moo3-client/examples/gam_dump.rs` gained `--sitrep` (PR 437) and
  `--power` (PR 439) to print a save's SITREPSV and POWERGSV.

## What is next

Left from QA v14 (listed in row 7.13): the turn-1 map's extra lanes from
Unuk and missing task force icons; the Resolving panel's sound and its
bombardment and ground versions; the HISTORY graph's click-to-pick turn,
scroll bars and drop-down; the overview's "Project status" lines; star
names on the LOCATION map. Then section 5's order: 7.8 (a playable
game), 4.12, 7.4.
