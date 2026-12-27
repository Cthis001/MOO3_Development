# Plan: five small differences QA copy B found (row 7.14, 2026-12-26)

1. Read in the original what each does:
   * 316, the fleet list closes once a star is clicked: the map calls `0x44cfc0`
     after every click of the left button with the ship picture under the pointer,
     none for a star, and none takes `MainUI_Fleets_Panel` away.
   * 317, PROPOSE NEW BILL's bar in an election: `0x43b610` disables it, so
     `but_vacdnup_1pb`'s fourth frame shows, with a greyed button's words.
   * 318, 319, CHOOSE PLAYER RACE (`0x424948`): the species whose cards show and the
     race picked are kept apart; the line hangs from the species shown alone.
   * 320, DELETE SELECTED: checked by `0x4451c0`, too early as the screen opens, as
     RECRUIT THIS SPY TYPE is.
2. Do the same in the port, with tests.
3. Pictures of the race screen and the fleet list before and after.
4. `ui-layouts.md`, the plan's row, merge on green Windows and Linux.
