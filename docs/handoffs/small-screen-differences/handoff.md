# Handoff: small screen differences QA found (row 7.14), 2027-01-01

## What this thread did

[Plan](../../plans/small-screen-differences.md), with what the original does for each of QA's eleven findings. Screens and
saves only: no network protocol, no rule of play, no new save version.

* **A save under the open Technology screen keeps the research shares moved on it.** They were ordered only as the screen
  closed. `save_of` now adds what the open screen would order (`Hud::orders_on_closing`); the screen and the game stay as
  they are. It is the one screen that waits for its closing; all others order at the click or as a slider is let go.
* **The star panel stands where the original's does.** Its own middle goes on the star, not its ring's (2 higher), and its
  words are no longer moved by hand.
* **"Project status" shows on a save just loaded**, from the save's own list (`main_screen::SavedEvents`).
* The other eight are the original's own and stay. "Owned Planets" ticked at a fresh start was not seen in the original on Windows:
  four saves (turns 3, 15, 30, 80), each right after the program started, showed it empty. QA saw it ticked under Wine; why is open.

## Left, as leads

* The end of a won game (Escape over HISTORY, the winning turn's autosave) was read in the code only, not played in the original.
* What [the thread on the Planets list's ticks](../planets-filter-empty-lists/handoff.md) and those before it list under
  "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **A nudge measured on a picture goes stale.** The star panel's were measured before the text's own drop (`SRTEXT` field 11)
  was applied, and pushed the words too low once it was. Look for the layout's number first.
* An original save keeps each technology's events from the oldest on; the screen reads from the newest.
* The original's window drawn by script can answer "DirectX surface unavailable" for good; start the program again.
