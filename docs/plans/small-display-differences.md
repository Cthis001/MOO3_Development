# Small display differences found by QA (row 7.14, QA 338 to 343 and 347)

2026-12-27. QA set the two games side by side and listed small differences in
what is drawn. Each one is checked in the original (running, and in its code)
before the port is changed. Drawing only: no turn rule and no protocol change.
The star map is left alone (PR 711).

## Plan

1. For each item, find what the original does: 338 History graph, 339 frames of
   portraits and emblems, 340 the gap in FOREIGN OFFICE, 341 the order inside a
   level of the Technology matrix, 342 lines in PLANETARY INFRASTRUCTURE, 343
   the wording of a declaration of war, 347 the row lit in the Planets list, and
   the name SAVE GAME offers.
2. Change the port where it differs, with a test that fails first.
3. The two things PR 708 left: words cut to a whole pixel across, and the dark
   copy behind the words of the bottom tabs and the top bar.
4. Picture the same screens in both games at 800 by 600 and the port at 1280 by
   800, and compare.
5. Write-up in `ui-layouts.md`, the plan's row, the handoff; checks; PR; merge
   once Windows and Linux pass.
