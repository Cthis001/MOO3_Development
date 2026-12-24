# Plan: the Planets tab's drop-down lists (row 7.14, leftover)

Evidence: QA of build a49804a against the original, KLACKON turn 200. The
original's four boxes (PRIMARY, SECONDARY, VIEW BY, DETAILS) open upward and
hold more than the port's.

## What the original does (traced)

**Opening** (`0x6feb60`). A box has a flag (`+0xbc`, cleared at
`0x6fe153` when it is made). Up is where the list's foot is on the box's top edge.

* Flag off: up only when the list would reach the screen's foot
  (`box bottom + list >= 600`) and fits above (`list < box top`).
* Flag on: up when it fits above, or when it would reach the foot.
* A list with a scroll bar counts as ten lines and 2 pixels.

Four places in the whole exe set the flag: `0x4cd1e0`, `0x4cd230`,
`0x4cd280` and `0x4cd2d0`, for the Planets screen's four boxes. No layout
field sets it, so no other box opens up by choice.

**Lists** (`0x4cd420`, `0x4cd4f0`, `0x4cd5d0`), all words from the strings:
PRIMARY and SECONDARY 17 lines (the table at `0x904580`), VIEW BY Dominant
and the 19 species (`SPECS`), DETAILS five.

**Sorts** (`0x4cd940`, chained by `0x4cd8e0`): PRIMARY, then SECONDARY, then
the system's name, system and orbit.

**VIEW BY** (`0x4c8400`) keeps a species, or -1 for Dominant. Its readers are
`0x4c8f70` (habitability arrow), `0x4c9e70` (gravity's colour, the fertility
word), `0x4cbc60` (most population), `0x4cd940` (the Terraform Zone and
Fertility sorts) and `0x4ce2c0` (the Similar Environment filter).

## Steps

| Step | What | Done when |
|---|---|---|
| A | `dropdown.rs`: the flag and the exact rule for every box; the Planets boxes set it (`open_list.rs`) | unit tests of both flags and the edges |
| B | `main_screen.rs`: the three lists from the strings, with plain fallbacks | list test on the install: 17, 17, 20, 5 |
| C | Every sort as `0x4cd940` compares it | a test for each sort |
| D | VIEW BY: arrow, gravity colour, fertility, two sorts, Similar Environment | a test on the install's rules |
| E | fmt, clippy, client tests with the install; screenshots on the KLACKON save | pictures in `MOO3_RE/planets_dropdowns` |
| F | `ui-layouts.md`, `original-bugs.md`, row 7.14, `handoff.md`; push the branch | pushed |

## Left out

The most population's use of VIEW BY: PR 514 is changing that figure
(`GameState::planet_room`), and it needs `moo3-sim`.

## Outcome (2026-12-24)

Steps A to F done. The client's tests pass with the install (389 in the
library, 21 in the program), clippy and fmt are clean. On the turn-200
KLACKON save all four lists open with their foot on the box's top edge and
start with the lines QA read off the original. Sorting by Size and by
Fertility and viewing by Etherean were also tried in the client and change
the list. Not compared with the original on screen: the order of each sort,
and the lines past the tenth.

Seen and left: the colours of the fertility and minerals words (`0x4c9e20`,
`0x4c9dd0`), industry and research cut off rather than rounded, and the
1 pixel a list with a scroll bar sits off.
