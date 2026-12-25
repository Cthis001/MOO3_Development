# Plan: a new colony without migrants, and how often migrants come (QA 144)

QA copy B, KLACKON turn 200, a colony ship to Drakka I, six runs in each game
with different first orders. People on turn 202 and on turn 205:

| | Turn 202 | Turn 205 |
|---|---|---|
| Original | 1067 | 1134 in all six |
| Port (6ca425a) | 1068 | 1773, 1288, 1090, 1090, 1807, 1090 |

Pass 1 ([`new-colony-growth.md`](new-colony-growth.md)) found 1068, 1090, 1112,
1135 for a colony nobody comes to, and called the migrants luck. The 1090 on
turn 205 contradicts the first; none in 8 runs of the original speaks against
the second.

1. **Reproduce.** The six runs' orders in `tests/new_colony.rs`, each turn's
   growth, spill, arrivals and departures of Drakka I by region, food and limit,
   until 1090 on turn 205 comes out. Does the game with a window do anything
   the test does not?
2. **Growth.** Find the turn and the term that stops it, set it against the
   original's (`0x6bccc0`, `0x6b68d0`), a failing test, the fix.
3. **Migrants.** Open the original's own saves of turns 202 to 204 with the
   colony in the port and play one turn with many dice: how often do people
   come? Print the pull of every candidate planet beside the cut at a fifth of
   the best. Read again what decides it (`0x6b7b50`, `0x6b7fb0`, `0x6b7610`,
   `0x6b85b0`), and the 43090 against 43420 most people of the landing turn.
4. **Measure again**: the six runs, 32 dice, `arrivals_on_small_planets`, and
   the original-save tests.
5. Write-up, handoff, PR, merge on green Windows and Linux.

## Outcome (2026-12-25)

* **The colony did not stop growing: it sent people away.** Run 6 stood at
  1068, 1046, 1068, 1090. A new colony has no jobs, and each migration mark
  adds 50 to its push, so it tries to send nearly every turn.
* **Cause: the order of the systems.** The original goes through an empire's
  systems in the order it gained them, so old systems fill the marked planets
  and the new colony's people find them full. The port went by star number.
  Fixed (`migration::walk_order`); network protocol 23, since an older build
  falls out of step.
* **Measured**: nobody leaves Drakka I in 132 games with other dice (before:
  in 31 of 32 with QA's run 6 orders). The usual game is 1068, 1090, 1112, 1135.
* **Arrivals** are still possible, in 30 of the 132. No other difference was
  found in the nine functions read again.
* `original.rs` passes on all five save sets; `autosave_compare` is unchanged.
* Not explained: the landing turn's 43090 against 43420 most people, and the
  1 person less in the original.
