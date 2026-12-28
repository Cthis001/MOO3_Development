# Plan: small screen gaps from the section 9 QA (row 7.14)

Evidence: QA copy B, build 40ec0b2, KLACKON turn 200 save, no turn played,
original beside port (sections 117 to 122 of its report).

## Gaps

| # | Gap | Original | Port | Where in the port |
|---|---|---|---|---|
| 1 | Most people on a planet nobody owns that has people, VIEW BY Geodic | Alpha Ceti III 16, Alzirr I 53, Alzirr II 39, Griflet III 64, Alahain-B II 6 | 12, 26, 29, 68, 6 | `migration::room` |
| 1b | Alahain-B II by Cybernetik, Harvesters, Insectoid | 23, 10, 18 | 6, 6, 6 | same |
| 2 | FORCES tab, system ship picked | SCRAP SELECTED SYSTEM SHIP | DISBAND SELECTED TASK FORCE | `system_screen::force_buttons`, `SYSDSBND` |
| 3 | Right click on a build order entry | nothing | scraps it | planet screen; notes say `0x575a80` scraps |
| 4 | Planet picked as a system opens: Tania, Drakka (in both the one with the blue mark) | Tania IV, Drakka V | Tania I, Drakka III | `SystemView::open`, `0x491f80` |
| 5a | Planets list when VIEW BY changes | keeps its place | jumps to the top | `main.rs`, `planet_view` |
| 5b | The marked row's colour | (41,81,99) | (22,41,50), and it tints the bar | `main_screen.rs`; software drawing, may be a false alarm |
| 5c | AVAILABLE ITEMS, click on a group | marks the group | marks its first entry | planet screen |
| 5d | Escape on the star map | "Do you want to end the current game?" | "Do you want to exit the game?" | `question.rs` |
| 6 | Names and orbits of planets nobody owns, star system screen | white | grey | `main.rs`, `orbit_spots` |
| 7 | The planet screen's next button (section 138) | the own planets by name: Achird, Bleoberis, Drakka | Achird, Tarsin, Que, Jobe | `main_screen::step_planet` |

Not here: the spending slider's figures and its 4% against 5% (119, 119c), and
fleet routes and the fleet box (122, 123) have threads of their own. The top
bar's money is known since round 1.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Read the original for each gap: `0x4cbc60` and planet slot `0x2ac`; the button's words by the picked force; `0x575a80` and who installs it, on which button; `0x491f80` and what fills the presence's `+0x1c`; the VIEW BY callback; the row's mark; a group's click; Escape's question and what CONFIRM then does | rule and address written for each, or "not a gap" with the reason |
| B | Gap 1 on the turn-200 save: every figure above, and the fifteen planets that already agree | a test with the install holds them |
| C | A failing test, then the fix, for each gap | tests pass |
| D | fmt, clippy, client and sim tests; port pictures of each screen on the save | pictures agree with the QA's |
| E | `ui-layouts.md` (correct the right click note), `project-plan.md` row 7.14, handoff | in the same PR |
| F | Merge on green Windows and Linux | merged |

Guesses to test in A, not facts: gap 1's inhabited regions may count for the
species asked for, not for those who live there (1b points that way). Gap 4's
`+0x1c` may be the planet gained first, or the last in some list, not the
lowest orbit. In gap 3 the traced handler may hang on another button or event
than the right one.

## Outcome (2026-12-24)

All are real gaps, and all are fixed. The rules are in `ui-layouts.md` and
`population.md`.

| # | The original's rule | In the port |
|---|---|---|
| 1, 1b | Region slot 15 (`0x6bc420`) gives a lived-in region its remembered limit, if it has one, else works it out for the species asked for. A game just loaded remembers none | `migration::room` goes by the species asked for until a turn is played on a loaded original save. All eight figures match |
| 2 | `0x589b60`: `SYSDSBND` or, marked, `SYSREBND` for a task force; `SYSSHSCR` or `SYSSHUSC` for a system ship | `disband_words` |
| 3 | `0x575a80` is on the right button (`0x5767b4`), but acts only with Shift down (`0x6e4b80`) | the same; a plain right click does not even pick |
| 4 | The presence's `+0x1c` is the system's main planet: the first gained (`0x6d9d60`), until a system seat is finished on another (`0x6d9d30`) or it is lost (`0x6d9d00`). Without a seat it is the first gained | `system::collects`, which the sim had: Drakka V, Tania IV |
| 5a | `0x4c8760`: the thumb hands its line back (`0x704de0`); then the picked line is brought just into view (`0x705260`) | `Lines::kept`, for both sorts, VIEW BY and the filters |
| 5b | `PlanSelBig` at full strength, under the line | drawn first, not halved. Not a false alarm |
| 5c | A group's line and its numbers are toggles of their own (`0x575d60`, `0x5756d0`) | `economics::GROUP` |
| 5d | `0x452160` calls `0x44e400`; CONFIRM (`0x44e340`) ends the game to the main menu, Enter presses it (`0x44e390`), a second Escape cancels | the same; GAME MENU's Quit Game still asks to exit |
| 6 | Colour 6 is white (`0x769680`), for no holder (`0x492190`). The port did not take them for contested, it had its own grey | `orbit_colour` |
| 7 | `0x572210`: the Planets list as it stands (`0x4c7c30`), or the empire's own list when the screen's key opened it | `Hud::next_planet` |

Not proven, or left:

* Gap 1: that a played turn makes lived-in regions remember their own people's
  limit is read from the program, not seen in the running original. The fifteen
  planets that already agreed are not listed anywhere this thread could find, so
  no test holds them by name.
* Gap 1 on the player's own planets was not looked into: their regions keep
  their own people's limit in the port, just loaded or not.
* Gap 5a: a sorted list whose picked planet a filter hides keeps the pick in
  the port; the original drops it (`0x4c881b`). Done 2026-12-28 (`planets-filter-scrap-details.md`).
* Gap 7: with the star system screen open alone, the original's `.` and `,`
  pick the next planet there. The port's do nothing.
