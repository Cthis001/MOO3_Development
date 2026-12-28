# Handoff: the Planets list's filters and SCRAP ITEM's details (row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/planets-filter-scrap-details.md). Client only: no turn rule, order, protocol or save change.

* **No Enemy Presence** drops every system where any other empire has a planet, an outpost, people or a waiting task
  force (`settling::others_at`), at war or not. It dropped only stars with a task force of an empire at war.
* **Within Borders** also keeps a star where the empire has only an outpost or people, or that its systems enclose
  (`settling::within_borders`). QA had not seen this one: the count was 45, the original's 46.
* **A picked planet that a filter hides is let go**, and its order buttons go grey. The list then keeps its place;
  it goes to the top only for a picked planet that stands first in the new list, or past a short list.
* **SELECTED ITEM DETAILS** stay after SCRAP ITEM, the button greyed with its words, until the next pick. The same
  holds for a building once it is ordered and offered no more (read in the code only).

## Left

* The older build list outside the planet screen (`main_screen::build_queue_content`) was not touched.
* What was left before stands: GAME MENU's list, and a planet with task forces picked in a battle
  ([the last handoff](../tab-bar-launch-colours/handoff.md)).

## Traps

* QA's "the original goes back to the top" was true for the planet picked there, not in general: seven picks were
  measured in the running original, and the test `a_filter_lets_a_hidden_planet_go` holds their places.
* `MOO3_RE/planetfilter` has the scripts that read the Planets list out of the original's memory: its planets, the
  picked line, the first line and the filters (`lib.py`, `e1.py` to `e4.py`).
