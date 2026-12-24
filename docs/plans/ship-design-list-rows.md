# Ship Design: row heights of the two lists (row 7.14)

QA on build 2a92012, KLACKON turn-200 save, Ship Design > CURRENT DESIGNS: the
original shows five designs (StrCruLR409, SysCruLR410, StrBcrLR411,
SysBcrLR412, OrbBcrLR413) and the top of a sixth; the port shows four. The
parts list's rows are a little further apart in the port too.

Cause (read in the code): both lists are drawn by the shared `table` in
`main.rs`, with rows 18 apart (`main_screen::LINE`) starting 4 down
(`main_screen::TOP`). The original stacks a layout of its own for each row:
`CurrentDesignEntry` for the designs, and the parts list's own.

## Steps

1. From the original's layouts, read the size of `CurrentDesignEntry` and of
   the parts list's row, their words' font, size, place and colour, the lists'
   boxes, and how each list scrolls (`0x517cd0`, `0x516b40`).
2. Measure the row step in QA's picture of the original; it must agree.
3. Draw both lists from their row layouts at that step, and use the same step
   for the picked line's tile and for finding the row under a click.
   `main_screen::LINE` stays as it is: other screens use it.
4. A test for each list: a click at each row's middle picks that row.
5. Screenshots before and after on the turn-200 save, set beside the
   original: five designs and the cut sixth; every parts row at its height.
6. `ui-layouts.md`, the plan's row 7.14, the handoff in
   `docs/handoffs/ship-design-list-rows/`; checks; PR; merge once Windows and
   Linux pass.

Not in this plan: the list's missing thumb, unless step 3 brings it for free,
and the leftovers of `8.7-ship-design-panels.md`.
