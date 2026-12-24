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

## Result (2026-12-24)

Checked on the same save, freshly loaded, opened from the Planets tab. Every
figure QA gave for the original is now the port's. The traces are in
`docs/reverse-engineering/ui-layouts.md`, "What the planet screen's figures
are"; the original's own mistakes are rows 147 to 151 of
`docs/original-bugs.md`.

The section 9 work (PR 508) had already closed step 2 (Subsistence,
`0x6aed90`), the imported bank and Orbitals 2 (step 5a).

| Step | Cause | Now shown |
|---|---|---|
| 1 | `0x493c50` draws the star and the row only over the star system view; anything else opens over the darkened map (`0x5714e0`). Both pictures were right | Map, no star, no row |
| 2 | Closed by PR 508 | Subsistence |
| 3 | Short amounts from 10,000 (sums) and 100,000 AU (parts). Tax Income is worked out as things stand (`0x69d930`), not last turn's; a loaded game counts its government areas twice (row 147); the areas' multipliers round before the base (`0x66bdce`); the colony factor is the saved one (colony `+0x1f8`). EXPENSES has research money and the first clean-up | Tax 11672, income 11.7k, expenses 6870 (2681 + 1155 + 3034 + 0), banks 103.6k and 108.4k |
| 4 | `0x57d7f5` reads planet `+0x48`, the idle share of people times all the taxes on them, not the 19% tax rate beside it; 18.37% comes out as 19% (row 149). Causes were not worked out on loading (`0x6997f0`) | 19%, 43%, 0.0 across 8 regions, HighTax; 0.409, 0.161, 0.247 |
| 5a | `0x57c750` reads ` StpPow`, which the generator lacks (row 150) | 100% / 0, Orbitals 2 |
| 5b | First force picked (`0x579cb0`); its figures add the sector leader's ability (`0x59e7d0`). More... is hidden for a force (`0x734960`), and there is no Move button in either game | 67, 10, 235, 80, 90, 15 and the squad's picture |
| 5c | A line counts as high as its point size (`0x72d700`); the port set bottom lines 4 pixels high, on every screen | Second lines under the first |
| 5d | The level is the one it was formed with (`+0x1f`) | Trained |
| 6 | `0x4cd6c0`, `0x4cbfa0`, each order its own test | Greyed with nothing picked |
| 7 | Food and minerals rounded, industry and test tubes cut down; research points as things stand (`0x69b510`) | 57/52, 287/113, 828, 1583, 127, 234 |

Also corrected: the net population change was drawn smaller than the
original's.

Back... after the hot key returns to the map (`0x452f70`). The star system
screen's economics and orbitals come from the same functions.

Left, not part of this row's QA: a force the port forms itself keeps no type or
level of its own, so its most common unit's show.

Tests: the nine save-gated tests that fail (on the install's turn 196 to 198
autosaves) fail on main (f0c4a698) with the same values; PR 531 has since put them
right. All others pass.
