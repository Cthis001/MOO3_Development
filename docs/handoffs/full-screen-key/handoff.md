# Handoff: Alt+Enter for full screen (row 7.15), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/full-screen-key.md). cthis asked for a key; the original has none, so this is an addition. Client only.

* **Alt+Enter switches to full screen and back**, on every screen. `App::window_event` asks `full_screen.rs` before anything
  else, so no Enter is seen beside it, also while the key is held after Alt is let go.
* The client had no full screen before, only a window made as large as the screen. It is now a window without a frame
  over the monitor it is on (`Fullscreen::Borderless`), and the window comes back in its old place.

## Left

* Full screen is not remembered: `Settings.ini` has no entry for it and the game starts in a window.
* Pressed in a running window on the main menu, the map, SAVE GAME with a name typed, and in a paused battle; not in a
  movie, while a game loads or while a turn is played, and not under Wine.

## Traps

* `MOO3_RE/fullkey`: `live.py` with `common.py` presses Alt+Enter for one client window only, without the PC's keyboard. Run
  one window at a time: two take the focus from each other and a press gets lost.
* A Master's note takes the first click on a loaded game; turn the notes off in the settings file of a script.
