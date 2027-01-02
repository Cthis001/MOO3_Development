# Handoff: keys, notes, lists and the clock in 1.3 (row 10.45), 2027-01-02

## What this thread did

[Plan](../../plans/keys-notes-lists-1.3.md), with a table of what each bug does now and one of our texts (one: "View Foreign Office"). The client
only: no protocol number, no `PastRules` entry, no new kept save. A game of the original's keeps all of them (79, 87, 120, 121, 135, 143, 158,
176, 183, 197, 206, and the entries on `m`, Escape, `c`, `h`, `s`, `f`, Enter, Ctrl+S and HISTORY).

* `Hud::newer` says that the game in play is 1.3's, for what has no game at hand. `Hud::take_edition` sets it from `GameState::edition` before
  each drawing and key, and passes it to the notes, HISTORY and the two battle phases. New code with a `GameState` should ask that.
* **Escape** closes the topmost thing (`Hud::close_topmost`, then `close_top` as before).
* **The hot key list** is the original's layout with its lines moved (`hotkeys::corrected`). Only its words and places change.

## Choices made

* The flags' bar on CHOOSE RACE has the same fault and goes by the version picked on the main menu.
* Escape still asks to end the game with the star box, a fleet's panel or GAME MENU open, and does nothing under a Master's Note on top.
* `m` shows nothing where none of the screen's notes has come yet, so none is used up early.
* An observer may still open PROPOSE NEW BILL and read it; only the button that sends it is grey.

## Checked

Unit tests in both versions, which run without the original's files. **Not seen on a screen**: the cloud has no original files, so pictures
and clicks on the real layouts are for QA, above all steps 1, 5, 7 and 9.

## QA, in a new 1.3 game and the same in an Original game

"Original" says what an Original game must still do.

1. `?`: 1.3 lists F6 View Foreign Office, F7 Planets, F8 Shipyards, F9 Victory; the nine lines stand evenly, none on another or on SPACE, and the
   rest is where it was. Press each: it opens what it says. Original: F6 Planets, F7 Shipyards, F8 Victory, no F9. (135)
2. With several planets, `c`, then `>` and `<`: 1.3 goes to the last and the first. So it does on a planet opened from PLANETS (in that list's
   order) and on the star system screen. Original: one on and one back, but to the ends from `c`. `.` and `,` go one on in both. (135)
3. Open a drop-down list on PERSONNEL (circles), PLANETS, FOREIGN OFFICE and the planet screen, Escape: 1.3 closes the list, a second Escape the
   screen. Original: both at once. (143)
4. Ctrl+O, Ctrl+S, `?`, then Escape again and again: 1.3 closes them one by one from the top. On SAVE GAME pick a save, SAVE, Escape: only the question
   goes. GAME MENU, RACE PICKS, Escape: back to the game. LOAD GAME over a Master's Note, Escape: the note is back. Original: dead with Save over
   Load and over a note, both go at the question, Race Picks stays. Ctrl+S twice opens one panel in 1.3.
5. GAME MENU, EXIT (the question is up), press `h`, `s`, `f`, Enter and `c`, then CANCEL: 1.3's map has not moved and `c` works. Original: the
   map has moved and `c` is dead.
6. Master's Notes on, a new game. On a screen with two notes, `m`: 1.3 shows the one not seen yet; the later ones still open by themselves on
   their turns. SHIP DESIGN's first note says NEXT and leads to the second; Original says CLOSE. (87)
7. GAME OPTIONS, alarm at 12 AM and the PC's clock at 23:59: 1.3 rings at midnight and says 12:00 AM. At 12 PM it rings at noon. Original: 12 AM
   rings at noon, 12 PM never. (79)
8. FOREIGN OFFICE, ORION SENATE as an observer (not a member): 1.3 has SECOND THIS BILL, CAST VOTE, the three votes and PROPOSE THIS BILL grey. As
   a member they work, in both. (120)
9. VICTORY, HISTORY after turn 110: 1.3's graph ends on this turn, a click at its right edge picks it, and the bar's left arrow goes back a
   little, evenly. Original: the last click gives the turn before, the first arrow jumps. End the game (GAME MENU does not; win or lose), HISTORY:
   1.3 opens on the last turn with your empire, numbers on both axes, both bars work, and Escape closes only the box. Two empires level in
   power and both at war with you: 1.3 names both under Worst Enemies. (121)
10. PERSONNEL, ESPIONAGE with no spy in training: 1.3 has DELETE SELECTED grey at once; fill the line, and RECRUIT is grey at once, also after
    another department and back. (158, 176)
11. With three spies or more, one abroad: click a spy's name in SITREP, then LIST OF SPIES: 1.3 picks that spy and scrolls to them. So for
    a new spy's line. (197)
12. Encyclopedia, TABLE OF CONTENTS, scroll to the end, SUBJECT INDEX and back: 1.3 never shows an empty list. (183)
13. A turn with two planets to bombard, and one with two ground battles: pick Control Combat on both, COMMIT the first, DONE: 1.3 still shows
    the second as picked and opens it. Original: back on AI Control. (206)
14. CHOOSE RACE with 1.3 picked on the main menu: the flags' arrows step evenly to the last flag. With Original they do not reach it.

## Left, as leads

* Nothing new. What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).
