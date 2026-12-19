# Handoff: save import (7.5), Shipyards FLEETS (7.10) and the Star System screen (7.12), 2026-12-19

This file holds only the last threads' notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Three threads ran side by
side and each kept its notes here. Older handoffs:
`git show 2d9cd28:handoff.md` (PR 433's first pass on QA v13),
`git show 4daaa90:handoff.md` (7.11), `git show aeb72f9:handoff.md` (7.10),
`git show fbb33bd:handoff.md` and `git show bdad1b5:handoff.md`.

## Save import thread (7.5, PR 433)

### What it did

QA's own saves for report v13 (`AutoSave_00001.gam`, turn 1, and
`AutoSave_00002.gam`, turn 2) were copied to cthis's PC, in
`MOO3_Development\Saves\qa_saves_v13`. That folder is now in
`.git/info/exclude`: the repo is public and the original's files must
never go in it. Tests do not read it. Copies of the port's screenshots
are in `MOO3_RE/qa13`.

The saves are from the LAN game (header version 2): two people, slot 1
(the Windows host, home Ungal, 6 planets) and slot 2 (the Linux PC,
home Herlen, Herlen I to VIII). QA's original ran on the Linux PC, so it
showed slot 2. The port's `--load` takes the first person (slot 1),
which is why QA saw "Ungal" in the port. QA's "Harian" is Herlen.

Per item of QA v13:

1. **Home system.** Matches. Both people's capitals load as saved
   (Ungal IV for slot 1, Herlen V for slot 2). The port shows slot 1.
   QA needs to compare the same person in both games.
2. **Top bar.** Fixed for food. QA's "research 25 against 24" is the
   food figure. The original rounds each planet's figure and sums them,
   and shows `made / needed` for food and minerals, red when short
   (`0x450220`). The port cut off the fraction (24.8 became 24). It now
   shows `25 / 6` and `18 / 12`, and industry 48. Still differs: the
   estimate is +38 against the original's +36. One turn on, the port's
   treasury is 179 against 177. Not traced yet: it is the adviser's
   spending plan, part of 7.4's economy gaps.
3. **Task forces.** Matches with main. The turn-2 save holds three task
   forces for slot 2 (Colony Task Force and two Scout Task Forces), the
   same three the port forms on load. The original's fourth row,
   "Harian", is the home system's three system ships. They are not a
   task force in the save. Main's FLEETS tab (PR 435) shows them as a
   system line named after the system.
4. **Turn-2 bill.** Import fixed; the bill itself still differs. The
   port loaded no senate bills. The reader also had the two lists
   swapped: the save holds the bills (`+0x18`) and then the laws
   (`+0x24`). Each item names its bill by id at `+0x10` (`SenLaw21`,
   written back to front). `original::senate_bills` now loads both
   lists. The turn-2 save loads with "Ban on Biological Weapons"
   waiting for a second, as the original's report said. When the port
   plays turn 1 itself, its random draw puts forward Senate Mining
   Subsidies instead; that is the port's own random number stream.

The test `saved_bills_and_laws_load` (needs `MOO3_INSTALL_DIR`) checks
every install save's bills and laws. The install's
`SaveGameFiles/LanGame/AutoSave_00002.gam` has the same bill. `gam_dump`
gained `--stars`, `--header`, a holdings line, each capital's food,
minerals and industry with their fractions, and the senate's bills.

### What is next

* PR 433 waits for cthis's OK to merge, once CI is green.
* Letting the person choose which person of a multi-person save to
  play is not done: the port takes the first. The original's LAN load
  gives each machine its own seat. It would make QA's side-by-side
  checks line up.
* The top bar's research (`12 (51)`, `RPCOUNTF`), political points and
  unrest are still not ported (`ui-layouts.md`).
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

## Star System screen thread (7.12)

### What it did

QA report v11: a double click on the home star in the original opens its
SYSTEM screen; the port had only the small side panel. I built the screen
(plan row 7.12), one PR:

* **Opening.** A second click on the same star within 450 ms opens it
  (`App::last_star_click`, `DOUBLE_CLICK`); `--click X,Y,double` does it in
  a screenshot run. Escape closes it after any screen opened over it. The
  side panel, the map's stars and the selection marker are hidden while
  it shows.
* **View.** The ring pictures are quarter circles round their top-left
  corner, so the star sits in the map's corner and ring `n` has radius
  51 + 95n, as `0x492190` has it. Planets lie on one line at 0.58 radians
  (the original uses the camera's angle), drawn as the planets screen's
  globes, with names and the `target_sys` marker.
* **Panels.** SURVEY (planet or star panel, and ECONOMICS OF for the
  player's own planet) and FORCES (task force lists, details, buttons,
  PLANET FORCES), all from `SystemLevel.dat` layouts placed from the
  map's corner (2,22). Everything the screen shows is worked out in
  `crates/moo3-client/src/system_screen.rs`; `main.rs` draws it
  (`Hud::system_backdrop` under the main frame, `Hud::system_pictures`
  over it) and takes its clicks (`Hud::system_click`).
* **RE.** Write-up in `docs/reverse-engineering/ui-layouts.md`, "Star
  system screen (QA v11)". New Ghidra script `tools/re/ghidra/Words.java`
  dumps pointer tables. Decompiled functions are in
  `MOO3_RE/out/qa11_*.c`; this thread's screenshots in `MOO3_RE/qa12`.
  No original bugs found.

### What is next

* Row 7.12's "Left" list. The most useful: a capture of the original's
  system screen (the QA PC's `v11_orig_system_*.png` were not on this PC)
  to set the planets' angle and check the panels side by side.
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

### Notes

* Screenshots: `moo3-client --load "<save>" --click 640,400,double
  --screenshot f.bmp --mute --no-movies` opens Unuk's system on
  `MOO3_RE/observed/saves/HUMAN  Turn 0001.gam` (1280 by 800 window).
  FORCES is at 836,706, the first forces entry at 960,185.
* `orders::tests::real_game()` (with `MOO3_INSTALL_DIR`) gives a game with
  settled homeworlds; `GameState::with_empires` alone has no planets.

## Shipyards FLEETS thread (PR 435)

### What it did

QA (on build c1a8499) found the shipyards' FLEETS tab short of the
original's. Main had since gained the rows with icons (PR 423). I traced
the rest in Ghidra and made the tab work as the original's does. The
plan is in `docs/plans/fleets-screen.md`, and the write-up is in
`docs/reverse-engineering/ui-layouts.md`, "FLEETS list, sorting and task
force buttons".

* **Lines** (`0x513f70`). Reserves (ready reserve ships), Delay Box
  (reserve ships still waiting), a System line per star with system ships
  or orbitals, then each task force. Each has its own icon and middle
  part. The port used to have a reserve line per star.
* **Sort By** (`0x513a10`, `FLESO`). A real drop-down that opens a list.
  Reserves and Delay Box always come first. The ship list has its own
  drop-down (`SHISO`). Cost is now what the ships cost a turn, to a
  tenth.
* **Show boxes.** All three start ticked. Each keeps its own kind of
  line: Reserves keeps the reserve lines, Active Task Forces the task
  forces, and System the system lines. Before, System meant "only the
  picked line's star".
* **DISBAND / SCRAP TASK FORCE.** Both buttons show, and each turns into
  its Cancel ... Order once pressed. The row shows DISBAND or SCRAP over
  its location. New sim orders: `Command::ScrapTaskForce` (order 77,
  tag 93) and `Command::KeepTaskForce` (order 79 with 0, tag 92). At the
  turn, a scrapped task force's ships and troops are paid back into the
  treasury at `ScrapVal` (`force_cuts::scrap_task_force`), then it is
  gone. `TaskForce::scrapping` is hashed only when set, so golden hashes
  do not move.
* Tests: `force_cuts` (scrap refund), `systems.rs`
  `scrapping_a_task_force_pays_for_its_ships`, and two client tests (the
  list, marks and buttons on a real game; sort order).

### What is next

* **Row count on a loaded save** depends on the save import fix that
  another thread owns. QA report 13 shows the original's four task forces
  as one Reserves row in the port, so the import is folding them. This
  thread did not touch import, apart from reading the scrap flag
  (`+0x0a`) into the new field.
* Not done on the tab: the out-of-supply status, size names in the ship
  list (it shows the hull number), and the ship list's own SCRAP /
  OBSOLETE marks (`FleetList_ButtonsShips` for the reserve: Scrap Ship,
  Scrap Design, Scrap Obsolete; the empire's mark array `+0x2ac`).
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

### Notes

* To screenshot FLEETS: `MOO3_INSTALL_DIR` set, then
  `moo3-client --play --galaxy D --click 974,770 --click 944,114
  --click 400,257 --screenshot f.bmp --mute --no-movies`. The shipyards
  open 29 pixels higher than the `--open` place, so click the bottom tab
  first. Without `--galaxy` the game has no fleets.
* No capture of the original's FLEETS tab is on this PC; the QA
  captures (`v12_orig_fleets_row.png`) are on the Linux PC.
* Decompiled functions from this thread: `MOO3_RE/out/fl13*.c`.
