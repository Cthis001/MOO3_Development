# Handoff: the Star System screen, QA v11 (7.12, 2026-12-18)

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in one place,
[`docs/project-plan.md`](docs/project-plan.md). Older handoffs:
`git show 4daaa90:handoff.md` (7.11), `git show aeb72f9:handoff.md` (7.10),
`git show fbb33bd:handoff.md` and `git show bdad1b5:handoff.md`.

## What this thread did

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

## What is next

* Row 7.12's "Left" list. The most useful: a capture of the original's
  system screen (the QA PC's `v11_orig_system_*.png` were not on this PC)
  to set the planets' angle and check the panels side by side.
* Plan "Next up" is unchanged: 7.8 (a playable game) first.

## Notes for the next thread

* Screenshots: `moo3-client --load "<save>" --click 640,400,double
  --screenshot f.bmp --mute --no-movies` opens Unuk's system on
  `MOO3_RE/observed/saves/HUMAN  Turn 0001.gam` (1280 by 800 window).
  FORCES is at 836,706, the first forces entry at 960,185.
* `orders::tests::real_game()` (with `MOO3_INSTALL_DIR`) gives a game with
  settled homeworlds; `GameState::with_empires` alone has no planets.
