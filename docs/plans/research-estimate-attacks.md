# Plan: research points expected next turn, and the "Attacks" line (row 7.14)

Evidence: QA on build 5684954, KLACKON turn 200, beside the original.

| Gap | Original | Port |
|---|---|---|
| Technology screen, research points expected next turn | 7,931 | 7,893 to 7,925 |
| Planet screen, MILITARY INFO, a picked ground force | no "Attacks" line, QA says | "Attacks: 10" |

## Steps

| Step | What | Done when |
|---|---|---|
| A | Look at the original's own pictures of MILITARY INFO | the line is there or not, by planet and row |
| B | Print every part of the port's estimate on the save, as imported and as the client opens it, beside the save's own fields | the parts that differ are named |
| C | Read `0x6774c0`, `0x6775c0` and what they call against `research_estimate` | every difference listed with its address |
| D | A failing test on the real save, then the one fix the evidence supports | the port reads 7,931, or the rest is explained |
| E | fmt, clippy, tests; the original-save tests on the PC | pass |
| F | `ui-layouts.md`, the plan row, `docs/handoffs/research-estimate/handoff.md`; one PR, merged once Windows and Linux pass | merged |

The original's bugs are kept (`docs/original-bugs.md`).

## Found so far (2026-12-24)

* **Attacks: no gap.** QA withdrew it: both games show "Attacks: 10" under
  Initiative on Achird I, as `qaB_58` did. Nothing changed.
* **Research, freshly loaded, nothing clicked:** 7,931 against 7,925, so 6
  short. This turn's 6,439 and the additional research, 3,942 AU, are equal in
  both games, which rules out the lead in `planet-ratings.md`. The lower
  figures came after clicks on a research share, and from older builds.
* **Cause: two governors set other spending shares when the save opens.** The
  estimate itself is right.
  1. Achird VI, 14 too low: `governor_pick` (`ai.rs`) chooses an area (a Mine)
     that has no place on the planet and queues nothing. The original
     (`0x665b60`) offers only areas it can place.
  2. Bleoberis I, 8 too high: where no planet has a government seat,
     `main_planet` (`ai.rs`) takes the first by orbit; the original
     (`0x6d9d60`) takes the first one the empire gained. So the port queues a
     System University the original does not.
* In a scratch copy with both corrected the save opens at 7,931. Planets of
  KLACKON's 43 with all six shares as the next save has them, turns 196 to
  199: 36, 37, 37, 35 before; 42, 42, 40, 41 after.
* One planet (star 10, orbit 4) still hangs on a random draw: 18 of 24 seeds
  give 7,931, the others 7,940.

## Outcome (2026-12-24)

Both causes fixed; the save opens at 7,931. The main planet needed no order of
gaining on a save: it is the planet the system's tax goes to, which the save
names. The order counts only when that planet is lost.

Exact figures of `autosave_compare` (one turn, no orders, `compare_one_turn`,
`planet_money` and `planet_unrest`), on main with the old rules and the new:

| Saves | Old | New |
|---|---|---|
| Turns 196 to 200 | 7,517 | 7,733 |
| Long game, turns 30 to 33 and 98 to 100, average of 7 dice | 4,906 | 4,940 |

A single run of the long game moves by up to 80 with the dice, so some of its
figures fall in one run and rise in another. What is left is in the
[handoff](../handoffs/research-estimate/handoff.md).
