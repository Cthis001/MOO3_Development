# Plan of execution: the planet screen beside the original's, QA gaps (row 9.24)

Goal: the planet screen opened from the Planets tab (KLACKON game, turn 200,
Achird I) shows what the original's shows. Evidence: QA of 2026-12-24 on main
345925b, pictures of both games side by side. Not in scope: the star system
screen (row 9.26, its own thread), the Sub-Light Drives link, small planet
surfaces.

Rules: every figure is traced in the exe before it is changed; a failing test
comes before each fix; the original's bugs are kept and listed in
`docs/original-bugs.md`.

1. **Backdrop** (`0x493c50`, `0x572b30`). The original's pictures disagree:
   cthis's audit has the star and the system's planets along the top, this QA
   has the faded galaxy map and neither. Expected cause: which screen opened
   it (Back, previous and next already go by that). Trace the test and what
   dims the map. From the Planets tab: the map, dimmed, no star, no row (and
   no clicks where the row was). Opened any other way: whatever the trace says.
2. **Average Fertility** (Subsistence, port Hard Scrabble; body slot `0x68`,
   race pair slot `0x2a8`). One function serves SURVEY too. Find whether the
   levels, the race's shift or the rounding is off.
3. **ECONOMICS**. Which lines go through the short writer (`0x6eb140`) and
   which through plain `%d AU`: INCOME, STARTING BANK and ENDING BANK are short
   (11.7k), Tax Income and EXPENSES (6870) are not. Trace each line's format;
   do the larger panel too. Then Tax Income 11672 against 11838 and EXPENSES
   6870 against 6193: right on a freshly loaded save, or explain the cause.
4. **DEMOGRAPHIC INFO**. Unemployment 19% (port 0%), employment 43% (port 42%)
   and `HighTax` (port nothing). Trace the panel's sources; check whether the
   save import leaves out the idle share and the unrest causes, or whether the
   screen should work them out. 19% is also the tax rate shown: check that the
   original does not print the wrong field.
5. **MILITARY INFO** (`0x57c750`, `0x579cb0`, `0x57a6f0`).
   a. Orbitals 2 (port 5) and shield 100% / 0 (port 58% / 2500).
   b. The first formation picked on opening, with its combat values and
      picture; Move only where the original has it, Disband Selected working.
   c. Row text: second line under the first, not over it.
   d. The corps' level: Trained (port Experienced, the most common).
6. **Planets list**. When Send Colony Ship, Send Outpost Ship and Set
   Migration are greyed, each by its own test.
7. **Production figures** (Food 57/56, Minerals 287/286, Production Points
   1583/1560, Research 234/227): compare on a freshly loaded save. If the save
   holds the figure, import it; a difference that comes from playing a turn
   belongs to the economy rows and is only noted.
8. **Check**. The port's pictures beside the original's for every panel; fmt,
   clippy, all tests, the save-gated tests against main's; `ui-layouts.md`,
   the plan row, this file's Result, `handoff.md`; one PR.

One commit a step. Anything left is named in the plan row.
