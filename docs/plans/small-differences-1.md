# Plan: small differences outside space battles, part 1 (row 7.14)

From entry 1 of the handoff of 2026-12-26, one PR.

| Difference | The original | Done when |
|---|---|---|
| Escape on a planet's screen opened from the Planets list goes to the map | Back to the list: Escape presses the screen's Back (`0x452160`), as the department has closed (`0x5714e0`). QA saw it | test, window |
| ENVIRONMENT's "View Specific to" lists 8 species | 20 | nothing to do: PR 648 did it |
| AGENT INSERTION and AGENTS IN THE FIELD: emblems too small, counts 23 pixels too far left, no sixth row | The 32 pixel flag `pflagNN_cr`; the count keeps to the right edge (`AUTOPOS`) | picture against the original's; the sixth row was there already |
| Exchange Items: ADD SELECTED on the other side stays lit after an item is moved | Making a side's list afresh greys both buttons (`0x430850`); a click on an item lights its side's (`0x430010`) | test |
| QA 321: SURVEY of another empire's planet just after loading shows 52488 at most, not 66020 | No region's limit is remembered in a save, so all go by the species asked about until a turn is played (original bug 36) | test on the turn 200 save |

No turn rule changes: `crowding_for`'s new answer is only for what the screens show. So the
protocol stays.
