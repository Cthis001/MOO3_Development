# Handoff: LOAD GAME's list and the Planets pick over a turn (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md). What the root
[`handoff.md`](../../../handoff.md) and the handoffs it names list under "Left" still stands.

## What this thread did

[Plan](../../plans/load-list-and-planet-pick.md). Three things QA saw on build a08ec654. Client only: no turn rule,
order, protocol or save change.

* **LOAD GAME's arrows are right.** How far a press goes hangs on how many saves are listed, in both games: with 29
  the original moves 29.59 pixels, with 61 it moves 62.65. QA's original listed 29 and its port 61. The figures are
  in the test `lists_show_on_the_pixel_the_original_s_do`.
* **LOAD GAME's panel** stood a pixel too low, all of it: it is on half a pixel, which the original cuts and the port
  rounded (`cut_to_pixels`).
* **GAME MENU's list** closes on the press since PR 747, which is newer than QA's build. Nothing to do.
* **The Planets list's picked planet** is let go as a turn ends, and the ship buttons go grey with it. It still lasts
  from one screen to another within a turn.

## Left

* The question about deleting a save was not set beside the original's.
* QA is still comparing SAVE GAME's list and race traits.

## Traps

* Compare two games' lists only with as many rows in both.
* `MOO3_RE/listsel`: `saves.py N` puts N saves in the original copy's folder (hard links; `saves.py 0` takes them
  away), `o2.py` presses LOAD GAME's arrow with 29 and 61, `t1.py` and `t2.py` read the Planets pick over a turn.
  Close the Master's note first, or the clicks go nowhere.
