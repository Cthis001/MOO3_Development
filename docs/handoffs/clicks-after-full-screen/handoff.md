# Handoff: clicks after leaving full screen (row 7.15), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and findings](../../plans/clicks-after-full-screen.md). Client only: no rule, protocol or save change.

* **Under Wine, clicks and moves were dead after Alt+Enter to full screen and back if the mouse was clicked in full
  screen.** Wine holds the pointer after a click in a window as large as the screen and did not let go, so its own
  unseen window took the mouse. The window's size had nothing to do with it. Windows itself has no such fault.
* **The client now asks for the pointer to be let go on the way back** (`moo3_press_time::free_pointer`, `ClipCursor`
  with no limits). QA tried the same call in a test build under Wine 9.0: clicks and hover worked.

## Left

* **For QA, on the next build under Wine:** from the default 1280x800 window, Alt+Enter, click a tab, Alt+Enter back;
  then hover and click other tabs, GAME MENU and a star. Again from 1024x768, twice in a row without a restart, and once
  on the main menu.
* No test in the repo fails without the fix: the fault is in Wine, and the tests run on Windows, Linux and macOS.

## Traps

* "Hover works" after a fault can be the last tab still lit: move to another one.
* A tab clicked in full screen is what sets the fault off; a round trip without a click proves nothing.
* `WINEDEBUG=+cursor,+event` shows Wine taking hold (`clipping to`) and letting go (`no longer clipping`).
* `MOO3_RE/fullkey`: `fixcheck.py` for `live.py` does the round trip with the window at two places. Windows lets a held
  pointer go by itself when the window changes, so there it passes without the fix too.
