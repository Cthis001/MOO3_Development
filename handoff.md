# Handoff: the main menu matches the original (7.9, 2026-12-18)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show fbb33bd:handoff.md` (to 2026-12-18) and `git show bdad1b5:handoff.md`.

## What this thread did

Fixed the main menu bugs from the QA reports (v1, and items 8 and 10 of
v2), each traced in `moo3.exe`; plan row 7.9. The traces are in
`docs/reverse-engineering/ui-layouts.md` ("Main menu", "Choose player
race", "Credits", "Multi-player setup").

* **Race picture** (`menu.rs`): `lastRacePlayed` (new in `options.rs`,
  -1 by default) picks `mmenu_<race>_off`, out of range the Antaran; lit
  (`_on`) only while QUICK GAME is under the pointer. The client writes the
  number when a game starts, loads or is joined (`App::played`).
* **Lighting**: button words dim blue (84, 115, 162) at rest, white under
  the pointer, the bullet `MnuBlltR` blue/white. `View` gained `colours`
  (text colour by rect) and pictures can be keyed `parent/name`;
  `screen::lit_name()` gives the lit button.
* **Version**: `v1.2.5` over the layout's `v1.00`.
* **QUICK GAME**: `new_game::Choices` gained `quick` (race, name, flag,
  colour, picks), written to `NewGame.ini` by START GAME; QUICK GAME starts
  it at once, or opens CHOOSE PLAYER RACE when there is none (as the
  original with no `quickgame.dat`). Works in `--screenshot --click` too.
* **Credits** (`credits.rs` `lay_out`, drawn by `credit_lines` in
  `main.rs`): title left, names right one per line, dots between, `/p`
  breaks titles; the picture at its own size centred (`View::placed`).
* **Escape**: QA v3 says the original goes back to the menu from all six
  front screens. Checked by hand on the port's window that it already does
  (the QA tool's keys never reached it); no change.
* **MULTI-PLAYER SETUP** (`setup.rs`): opens on LAN with no top-right
  panel (`panel` is now an `Option`); IP Address or a picked game shows
  SELECTED GAME INFO. The address boxes fill from `lastIPAddress` and BACK
  and REQUEST JOIN keep it. GameSpy logo stays off (cthis's choice). Row
  4.12 notes the address part is done.

Screenshots before and after are in `MOO3_RE/mmqa` (not in
the repo). A hand-test script for key presses on the running client is
`hand.ps1` in that thread's scratchpad (not kept); it used user32
`SetCursorPos`/`keybd_event`.

## Next

1. **7.8:** play from the main menu, list what stops play, fix one PR each.
2. **4.12:** the LAN bugs in the row (the address memory is done).
3. **7.4:** make the compare, battle and landing probes assert counts as
   floors; fix or relax `every_section_reads_exactly` for new turn-1 saves.

## Open leads from this thread

* Which game state runs the front-end menus and how its Escape (state
  field `+4` = 4 in `tGameStateTitleScreen_v2` and the like) is handled:
  not traced.
* SEND MESSAGE on MULTI-PLAYER SETUP: `0x4f19e0` calls its slot `0x8c`
  (maybe greyed at the start); not traced.
* The CREDITS and MAIN MENU buttons on the credits screen have the same
  bullets; whether they light like the menu's was not checked.
* QA's screenshots of the original's credits were not to hand: the line
  spacing (entry height from the texts' own heights) is from the code only.

## Older open technical leads (carried)

* Bombardment after a punishment strike is about 1.6 times the port's: read
  `0x475bd0`'s callers `0x4869b4`, `0x4b6cef` (7.4, 7.7).
* 5.10 classes, 46 of 533 misses: the original's per-star list of empires
  present (`tStar +0x130`) holds more than planet owners.
* The ruler may be rolled with the wrong ability table (`leaders.md`).
* Nebula light scale and blend mode `0x84` not traced; galaxy dust not drawn.
* Measuring: compare with `MOO3_COMPARE_DIR` at `MOO3_RE/longrun` or
  `MOO3_RE/savegames_backup`.

## Standing rules and lessons

* Never write the owner's name in the repo, commits or PRs; use "cthis". PR
  bodies leave out the "Requested by" line.
* Keep cthis's main checkout on `main`; work in a worktree.
* CI's Clippy is newer than the local one; keep loops clippy-clean anyway.
