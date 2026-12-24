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
| 4 | Planet picked as Tania opens | Tania IV | Tania I | `SystemView::open`, `0x491f80` |
| 5a | Planets list when VIEW BY changes | keeps its place | jumps to the top | `main.rs`, `planet_view` |
| 5b | The marked row's colour | (41,81,99) | (22,41,50), and it tints the bar | `main_screen.rs`; software drawing, may be a false alarm |
| 5c | AVAILABLE ITEMS, click on a group | marks the group | marks its first entry | planet screen |
| 5d | Escape on the star map | "Do you want to end the current game?" | "Do you want to exit the game?" | `question.rs` |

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
