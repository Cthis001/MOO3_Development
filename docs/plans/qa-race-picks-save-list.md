# Plan: Race Picks, the save list's turn, the chosen race's name (QA copy B, 2026-12-24)

Evidence: QA copy B, round 5, against main 345925b (`qaB_20_choose_race.png`,
`qaB_22_game_menu_and_race_picks.png`, `qaB_22_saved.png` in the project files).

1. Check each gap against the section 9 work (PR 508), which QA did not have.
2. Race Picks from GAME MENU: only shows the picks, greyed, with CLOSE.
3. The save list: a game that began from one of the original's saves counts its turns
   from that save's turn. Failing test first, then the fix in `saves::list`.
4. CHOOSE PLAYER RACE: the chosen race's name shows on its card.
5. Look at all three with the real install, next to QA's captures of the original.
6. Tests, PR on top of 508 once it is merged, merge on green (Windows, Linux), handoff.
7. Added by QA later the same day: the list does not scroll, so saves past the ninth
   cannot be loaded. Bar, thumb and wheel as the original's; the picked save stays in view.

Not here: lists that open (another thread), the other gaps of QA's sections 22 and 24.
