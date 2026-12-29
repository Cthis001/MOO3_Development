# Clicks after leaving full screen (row 7.15)

QA, 2026-12-28, build 6c954e47 under Wine on a 1600x900 screen: from the default 1280x800 window, Alt+Enter to full
screen and back leaves every click on the map screens dead. Hover and keys still work. The same from a window resized to
800x600 or 1024x768 first works.

## Steps

1. Repeat it on Windows, with every window event written down.
2. If it does not happen there, get the same record under Wine from QA: the failing case, a resized window that is not
   4:3, and a window resized and put back. That tells the window's shape from "never resized".
3. Name the cause from the record, then fix that and nothing else, with a test that fails without the fix where possible.
4. Check in a running window here; QA checks under Wine.

## Found so far

* **Not on Windows**, with mouse messages posted to the window: after the round trip the Technology tab and GAME MENU
  open, each press and release arrives with the pointer in the right place, and the system's hit test calls the tab, the
  map and GAME MENU the window's inside. Real mouse input was not tried.
* **Under Wine no mouse event reaches the game after going back**, neither moves nor presses (QA's records of three runs,
  Wine 9.0, Xfwm4). It happens from 1280x800, from 1200x700, and from a window resized and put back, so "never resized"
  is not it. Nothing in the game's handling of clicks can be at fault.
* **Cause**: a press in a window that fills the only screen makes Wine hold the pointer (`clip_fullscreen_window` in Wine
  9.0's `win32u/input.c`, called from `send_hardware_message`). From then on X hands mouse events to an unseen window of
  Wine's own, as large as the screen. Nothing ends that when the window shrinks: Wine's log has "clipping to
  (0,0)-(1600,900)" at the press and no letting go after it, and the pointer is over that window, not the game's.

| QA's run | Press in full screen | Clicks after |
|---|---|---|
| D, 1280x800 | yes | dead |
| E, 1280x800 | no | work |
| F, G: `ClipCursor` with nothing, after or before going back | yes | work |
| H, 1024x768 | yes | dead |

The earlier runs from 800x600 and 1024x768 that worked had no press in full screen.

## Change

`App::full_screen_key` calls `moo3_press_time::free_pointer` (`ClipCursor` with no limits) once the window has left full
screen. The game never holds the pointer itself, so nothing of its own is lost.

## Checked

* On Windows, with the window at two places: it comes back where it was, the pointer does not move, and the Technology tab
  and GAME MENU open in full screen and after. Windows lets a held pointer go by itself when the window changes, without
  the fix too, so this shows only that the fix does no harm.
* No test in the repo can fail without the fix: the fault is Wine's. QA checks it on the next build.
