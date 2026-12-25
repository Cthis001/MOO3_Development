# Plan: the Planets tab's Economic details and the planet screen's Space tab (rows 7.14, 9.24)

Evidence: QA of the port (5684954) beside the original, KLACKON turn 200, no
orders. Every rule is traced in the exe before it is changed; a failing test
comes before each fix; the original's bugs are kept.

## Gaps

| # | Where | Original | Port |
|---|---|---|---|
| 1 | Planets list, details Economic | a tick box before "Econ AI", ticked on Achird I to IV | no box |
| 2 | The same, shares | Mil 4, 1, 4, 2%; Research 0, 0, 0, 0% | Mil 5, 2, 4, 2%; Research 0, 1, 0, 0% |
| 3 | The same, tax rate | 18% (the planet screen says 19%) | 19% |
| 4 | Planets list, minerals | white (287, 86, 905, 175) | green |
| 5 | Planets list, food | 57 and 33 green, 3 and 2 yellow | 3 and 2 red |
| 6 | MILITARY INFO, SPACE | first entry picked on opening: its row lit, name, picket 0, escort 0, core 1, destination None, picture, Disband Selected active | nothing picked |
| 7 | MILITARY INFO heading | just over the panel | about 22 lines higher, partly under the top bar |

## What is known and what to trace

* 2: `planet_line` (`main_screen.rs`) adds a half before dividing. The larger
  panel's note in `ui-layouts.md` already says shares are cut. Confirm in the
  Economic branch of the details column (`0x4cbc60` and its callees).
* 3: the rate may be cut (18.x) or a rate held as a float just under 0.19 and
  cut. Print the save's own rate before choosing; keep the original's result
  and list it in `original-bugs.md` if it is a rounding fault.
* 1: which rect holds the box, what it shows (the viceroy switch, as
  `BuildAIR`?), whether a click on it gives order 72, and whether it is drawn
  for other empires' planets.
* 4, 5: the middle column, `0x4c9e70`: which figures are compared, how they
  are rounded, and what each colour means.
* 6: `0x57b860` (fill) and `0x57a6f0` (details), against `0x579cb0`, where the
  ground list picks its first force. Note what is picked when only orbitals or
  system ships are there, and what Disband Selected does for those.
* 7: `HEAD_AT` in `planet_screen/military.rs`. Find where the original seats
  the heading; (2, 22), the map's corner, is probably left out. Check the
  other panels' headings the same way.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Trace 1 to 7 in the exe | each has an address and a rule |
| B | Failing tests: shares, rate, colours, box, first pick, heading | they fail for the right reason |
| C | Fixes in `main_screen.rs` and `planet_screen/military.rs` | tests pass |
| D | Pictures of the turn-200 save beside QA's | every value in the table matches |
| E | fmt, clippy, client tests with the install | green |
| F | `ui-layouts.md`, `original-bugs.md`, `project-plan.md` rows, `handoff.md`, this file's outcome | pushed |

## Outcome (2026-12-24)

| # | Rule | Address |
|---|---|---|
| 1 | `PEconAIR` is ticked by the planet's viceroy byte (`+0x178`), as `BuildAIR`; a click gives order 72. Only the viewer's own planets show Economic | `0x4cb270`, `0x4cb1e0`, `0x6af2d0`, `0x6a1a40`, `0x4cbc60` |
| 2 | The category's whole AU as thousandths of the budget, / 10, cut | `0x4cb0a0`, `0x69b3b0`, `0x69b2c0` |
| 3 | Rate x 1000 rounded, / 10, cut (original-bugs row 166) | `0x4cb270`, `0x69da90`, `0x6f3b50` |
| 4, 5 | Balance + needs against what was made: less is green, more yellow, the same white, or red with a balance below 0 | `0x4c9e70`, `0x6a2320` to `0x6a2680`, `0x6f4530` |
| 6 | The first task force of the star's list is pressed as the list is filled; orbitals and system ships never are, and leave Disband Selected grey | `0x57b860`, `0x57a6f0` |
| 7 | The larger panel's foot stays on the small one's, and its bar is 22 above its top | `0x728c60` |

7 was also a pixel out on PLANET CLASSIFICATIONS (201, not 202), as the
original's own picture shows; DEMOGRAPHIC INFO and ENVIRONMENT were right.
