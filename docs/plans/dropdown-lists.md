# Plan: drop-down lists open like the original (row 7.14)

Evidence: copy B QA of port 345925b against the original, KLACKON turn 200:
`VERIFICATION_B-20261224T061514.md` and `-T062600.md`, `qaB_11_design_lists.png`,
`qaB_12_ground_lists.png`, `qaB_15_original_plan_entries.png` (project files).
Base: PR 508 (section 9). It already opens the Foreign Matrix lists, the
Technology MATRIX's VIEW BY and the spy mission circle; check them, do not redo them.

## What the original does

- A click on the box opens the list under it (above at the foot of the screen).
- Each line is the box's own light blue with a thin dark edge and the box's
  plain dark type. No line is lit for the entry the box shows.
- At most ten lines show. A longer list has a scroll bar down its right side,
  under the arrow button, and the lines are narrower by its width.
- A click on a line picks it; a click elsewhere closes the list.

## Steps

| Step | What | Done when |
|---|---|---|
| A | `dropdown.rs`: the look above, ten lines, scroll bar (arrow-less thumb, drag, click, wheel). Check `0x6fed60`, `0x725820`, `0x6fdc30`, `0x775d30` for the line count, colours and rollover look | unit tests; screenshot beside `qaB_12_ground_lists.png` |
| B | One open-list state in the HUD for boxes that still step: NEW DESIGN Ship Size, Class, Mission; CURRENT DESIGNS filters; POLICIES Government Type; DEVELOPMENT PLANS classification, policy, slot; planets screen PRIMARY, SECONDARY, VIEW BY, DETAILS. Then every other box a search finds (new game, chat, victory graph) | no `DDMENUTX` box steps; a test for each screen |
| C | Fleets, planet, ground force, task force, victory, diplomacy, matrix lists use the same drawing and scrolling | screenshots |
| D | Development Policy entries in the original's order, starting on Recreation (`0x42d579`) | test on the install's rules |
| E | Compare with the original on the KLACKON turn 200 save; `driver.sh check` | pictures kept in project files, all tests pass |
| F | `ui-layouts.md`, row 7.14 of `project-plan.md`, `handoff.md`; PR; merge on green Windows and Linux | merged |

## Left out (other rows)

The design wiped by a new size, class or mission; mission names; the item
panels; reserves list's extra Militia line.
